use crate::dsp::biquad::Biquad;
use crate::tuning::MbBandGroup;

#[inline]
pub fn db_to_lin(db: f32) -> f32 {
    10.0_f32.powf(db / 20.0)
}

#[inline]
pub fn lin_to_db(lin: f32) -> f32 {
    20.0 * lin.max(1e-7).log10()
}

/// 4th-order Linkwitz-Riley crossover pair (2 cascaded Butterworth 2nd-order filters per side).
#[derive(Debug, Clone)]
struct Lr4Crossover {
    lp: [Biquad; 2],
    hp: [Biquad; 2],
}

impl Lr4Crossover {
    fn new(fs: f32, freq: f32) -> Self {
        let q = std::f32::consts::FRAC_1_SQRT_2;
        Self {
            lp: [
                Biquad::lowpass_q(fs, freq, q),
                Biquad::lowpass_q(fs, freq, q),
            ],
            hp: [
                Biquad::highpass_q(fs, freq, q),
                Biquad::highpass_q(fs, freq, q),
            ],
        }
    }

    #[inline]
    fn split(&mut self, x: f32) -> (f32, f32) {
        let l0 = self.lp[0].process(x);
        let low = self.lp[1].process(l0);
        let h0 = self.hp[0].process(x);
        let high = self.hp[1].process(h0);
        (low, high)
    }
}

#[derive(Debug, Clone)]
struct BandCompressor {
    threshold_db: f32,
    /// Compression slope `1 - 1/ratio` (0.0 means 1:1 bypass).
    slope: f32,
    makeup_lin: f32,
    attack_coeff: f32,
    release_coeff: f32,
    env_db: f32,
}

impl BandCompressor {
    const KNEE_DB: f32 = 4.0;

    fn new(fs: f32, group: &MbBandGroup) -> Self {
        // DAX3 XML ratio_raw is Q15 fixed-point inverse ratio (32767/32768 = 1:1 bypass).
        let inv_ratio = (group.ratio_raw as f32 / 32768.0).clamp(0.05, 1.0);
        let slope = if inv_ratio >= 0.999 {
            0.0
        } else {
            1.0 - inv_ratio
        };
        let attack_s = (group.attack_ms.max(1.0)) * 0.001;
        let release_s = (group.release_ms.max(5.0)) * 0.001;
        Self {
            threshold_db: group.threshold_db,
            slope,
            makeup_lin: db_to_lin(group.makeup_db),
            attack_coeff: (-1.0 / (fs * attack_s)).exp(),
            release_coeff: (-1.0 / (fs * release_s)).exp(),
            env_db: -96.0,
        }
    }

    fn is_noop(&self) -> bool {
        self.slope <= 1e-4 && (self.makeup_lin - 1.0).abs() <= 1e-4
    }

    #[inline]
    fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        if self.slope <= 1e-4 {
            return (l * self.makeup_lin, r * self.makeup_lin);
        }

        let peak_db = lin_to_db(l.abs().max(r.abs()));
        let coeff = if peak_db > self.env_db {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_db = coeff * self.env_db + (1.0 - coeff) * peak_db;

        let over = self.env_db - self.threshold_db;
        let half_knee = Self::KNEE_DB * 0.5;
        let gain_db = if over <= -half_knee {
            0.0
        } else if over < half_knee {
            let x = over + half_knee;
            -self.slope * (x * x) / (2.0 * Self::KNEE_DB)
        } else {
            -(over * self.slope)
        };
        let g = db_to_lin(gain_db) * self.makeup_lin;
        (l * g, r * g)
    }
}

/// Phase-aligned 4-band stereo multiband compressor matching tuning-vlldp <mb-compressor-tuning>.
/// Lower bands pass through 2nd-order Butterworth all-pass filters at each higher crossover
/// frequency so all bands sum with flat unity magnitude and aligned phase when uncompressed.
#[derive(Debug, Clone)]
pub struct MultibandCompressor {
    enabled: bool,
    xover_l: Vec<Lr4Crossover>,
    xover_r: Vec<Lr4Crossover>,
    /// All-pass phase alignment stages for band `i` matching crossovers `i+1..n`.
    align_l: Vec<Vec<Biquad>>,
    align_r: Vec<Vec<Biquad>>,
    bands: Vec<BandCompressor>,
}

impl MultibandCompressor {
    pub fn new(fs: f32, enabled: bool, groups: &[MbBandGroup], band_freqs: &[f32]) -> Self {
        let disabled = || Self {
            enabled: false,
            xover_l: Vec::new(),
            xover_r: Vec::new(),
            align_l: Vec::new(),
            align_r: Vec::new(),
            bands: Vec::new(),
        };

        if !enabled || groups.len() < 2 || band_freqs.len() < 2 {
            return disabled();
        }

        let bands: Vec<BandCompressor> = groups.iter().map(|g| BandCompressor::new(fs, g)).collect();
        if bands.iter().all(BandCompressor::is_noop) {
            return disabled();
        }

        // XML upper_band_idx is 1-based (e.g., 3, 10, 15, 20 for 20 bands).
        // Compute geometric midpoint between band[idx - 1] and band[idx].
        let mut split_freqs = Vec::with_capacity(groups.len() - 1);
        for g in &groups[..groups.len() - 1] {
            if g.upper_band_idx == 0 || g.upper_band_idx >= band_freqs.len() {
                return disabled();
            }
            let f_lo = band_freqs[g.upper_band_idx - 1];
            let f_hi = band_freqs[g.upper_band_idx];
            let freq = (f_lo * f_hi).sqrt();
            if let Some(&prev) = split_freqs.last() {
                if freq <= prev * 1.05 {
                    return disabled();
                }
            }
            split_freqs.push(freq);
        }

        let q = std::f32::consts::FRAC_1_SQRT_2;
        let xover_l: Vec<_> = split_freqs.iter().map(|&f| Lr4Crossover::new(fs, f)).collect();
        let xover_r: Vec<_> = split_freqs.iter().map(|&f| Lr4Crossover::new(fs, f)).collect();

        // Band i (0..split_freqs.len()) exits crossover i on its LP branch and must match
        // the phase of higher crossovers i+1..split_freqs.len().
        let mut align_l = Vec::with_capacity(split_freqs.len());
        let mut align_r = Vec::with_capacity(split_freqs.len());
        for i in 0..split_freqs.len() {
            let stages: Vec<Biquad> = split_freqs[i + 1..]
                .iter()
                .map(|&f| Biquad::allpass_q(fs, f, q))
                .collect();
            align_l.push(stages.clone());
            align_r.push(stages);
        }

        Self {
            enabled: true,
            xover_l,
            xover_r,
            align_l,
            align_r,
            bands,
        }
    }

    #[inline]
    pub fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        if !self.enabled || self.bands.is_empty() {
            return (l, r);
        }

        let mut rem_l = l;
        let mut rem_r = r;
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;

        for i in 0..self.xover_l.len() {
            let (mut low_l, high_l) = self.xover_l[i].split(rem_l);
            let (mut low_r, high_r) = self.xover_r[i].split(rem_r);
            for ap in &mut self.align_l[i] {
                low_l = ap.process(low_l);
            }
            for ap in &mut self.align_r[i] {
                low_r = ap.process(low_r);
            }
            let (cl, cr) = self.bands[i].process_stereo(low_l, low_r);
            sum_l += cl;
            sum_r += cr;
            rem_l = high_l;
            rem_r = high_r;
        }

        let last = self.bands.len() - 1;
        let (cl, cr) = self.bands[last].process_stereo(rem_l, rem_r);
        (sum_l + cl, sum_r + cr)
    }
}

/// Dolby Volume Leveler (asymmetric RMS loudness leveling that gently lifts quiet
/// passages without crushing modern mastered music down to -20 dBFS).
#[derive(Debug, Clone)]
pub struct VolumeLeveler {
    enabled: bool,
    amount: f32,
    target_db: f32,
    rms_sq: f32,
    rms_coeff: f32,
    gain_smooth: f32,
    gain_coeff: f32,
}

impl VolumeLeveler {
    pub fn new(fs: f32, enabled: bool, amount: f32, target_db: f32) -> Self {
        // Offset XML broadcast reference (-20 dBFS) toward typical desktop playback (-14 dBFS)
        // so normal music is not attenuated while quiet speech/video is lifted smoothly.
        let effective_target_db = (target_db + 6.0).clamp(-20.0, -12.0);
        Self {
            enabled: enabled && amount > 0.0,
            amount: (amount / 10.0).clamp(0.0, 1.0),
            target_db: effective_target_db,
            rms_sq: 1e-4,
            rms_coeff: (-1.0 / (fs * 0.35)).exp(),
            gain_smooth: 1.0,
            gain_coeff: (-1.0 / (fs * 0.15)).exp(),
        }
    }

    #[inline]
    pub fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        if !self.enabled {
            return (l, r);
        }

        let energy = 0.5 * (l * l + r * r);
        self.rms_sq = self.rms_coeff * self.rms_sq + (1.0 - self.rms_coeff) * energy;
        let rms_db = 10.0 * self.rms_sq.max(1e-8).log10();

        // Lift quiet signals (up to +6 dB) while capping downward attenuation at -2 dB.
        let desired_gain_db = if rms_db > -55.0 {
            ((self.target_db - rms_db) * self.amount * 0.55).clamp(-2.0, 6.0)
        } else {
            0.0
        };
        let desired_lin = db_to_lin(desired_gain_db);
        self.gain_smooth =
            self.gain_coeff * self.gain_smooth + (1.0 - self.gain_coeff) * desired_lin;

        (l * self.gain_smooth, r * self.gain_smooth)
    }
}

/// Fast-attack output peak limiter to protect small laptop speakers from clipping.
#[derive(Debug, Clone)]
pub struct SafetyLimiter {
    ceiling_lin: f32,
    env: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl SafetyLimiter {
    pub fn new(fs: f32, ceiling_db: f32) -> Self {
        Self {
            ceiling_lin: db_to_lin(ceiling_db),
            env: 0.0,
            attack_coeff: (-1.0 / (fs * 0.0005)).exp(),
            release_coeff: (-1.0 / (fs * 0.080)).exp(),
        }
    }

    #[inline]
    pub fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        let peak = l.abs().max(r.abs());
        let coeff = if peak > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env = coeff * self.env + (1.0 - coeff) * peak;

        let gain = if self.env > self.ceiling_lin {
            self.ceiling_lin / self.env
        } else {
            1.0
        };
        (
            (l * gain).clamp(-self.ceiling_lin, self.ceiling_lin),
            (r * gain).clamp(-self.ceiling_lin, self.ceiling_lin),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    const FREQS: [f32; 20] = [
        47., 141., 234., 328., 469., 656., 844., 1031., 1313., 1688., 2250., 3000., 3750., 4688.,
        5813., 7125., 9000., 11250., 13875., 19688.,
    ];

    #[test]
    fn phase_aligned_four_band_crossover_sums_flat_when_uncompressed() {
        let groups = vec![
            MbBandGroup {
                upper_band_idx: 3,
                threshold_db: 0.0,
                ratio_raw: 10921,
                attack_ms: 10.0,
                release_ms: 20.0,
                makeup_db: 0.0,
            },
            MbBandGroup {
                upper_band_idx: 10,
                threshold_db: 0.0,
                ratio_raw: 9358,
                attack_ms: 10.0,
                release_ms: 20.0,
                makeup_db: 0.0,
            },
            MbBandGroup {
                upper_band_idx: 15,
                threshold_db: 0.0,
                ratio_raw: 15417,
                attack_ms: 10.0,
                release_ms: 20.0,
                makeup_db: 0.0,
            },
            MbBandGroup {
                upper_band_idx: 20,
                threshold_db: 0.0,
                ratio_raw: 14563,
                attack_ms: 10.0,
                release_ms: 20.0,
                makeup_db: 0.0,
            },
        ];

        // Test frequencies right on and around the 3 crossover points (~277, ~1949, ~6436 Hz).
        for freq in [100.0_f32, 277.0, 500.0, 1949.0, 3500.0, 6436.0, 12000.0] {
            let mut mbc = MultibandCompressor::new(48000.0, true, &groups, &FREQS);
            let mut in_sq = 0.0_f64;
            let mut out_sq = 0.0_f64;
            for n in 0..9600 {
                // -30 dBFS signal stays well below 0 dBFS threshold (uncompressed).
                let x = 0.03 * (2.0 * PI * freq * n as f32 / 48000.0).sin();
                let (l, _) = mbc.process_stereo(x, x);
                if n >= 4800 {
                    in_sq += (x as f64).powi(2);
                    out_sq += (l as f64).powi(2);
                }
            }
            let err_db = 10.0 * (out_sq / in_sq).log10();
            assert!(
                err_db.abs() < 0.05,
                "4-band crossover magnitude error at {freq} Hz: {err_db:.4} dB"
            );
        }
    }

    #[test]
    fn degenerate_voice_mbc_groups_bypass_cleanly() {
        let groups = vec![
            MbBandGroup {
                upper_band_idx: 20,
                threshold_db: 0.0,
                ratio_raw: 32767,
                attack_ms: 10.0,
                release_ms: 20.0,
                makeup_db: 0.0,
            };
            4
        ];
        let mut mbc = MultibandCompressor::new(48000.0, true, &groups, &FREQS);
        assert_eq!(mbc.process_stereo(0.25, -0.4), (0.25, -0.4));
    }
}
