use crate::dsp::biquad::Biquad;

/// Dialog Enhancer: boosts vocal presence (1.2 kHz - 3.5 kHz) on Mid channel.
#[derive(Debug, Clone)]
pub struct DialogEnhancer {
    enabled: bool,
    mid_filter: Biquad,
    amount: f32,
    target_amount: f32,
    smoothing: f32,
}

impl DialogEnhancer {
    pub fn new(fs: f32, enabled: bool, amount: f32) -> Self {
        let gain_db = (amount / 10.0).clamp(0.0, 1.0) * 3.5;
        Self {
            enabled: enabled && gain_db > 0.05,
            mid_filter: Biquad::peaking(fs, 2200.0, 0.9, gain_db),
            amount: 1.0,
            target_amount: 1.0,
            smoothing: 1.0 - (-1.0 / (fs * 0.02)).exp(),
        }
    }

    /// 0 disables this effect, 1 uses the profile, 2 doubles its contribution.
    /// It does not force on an effect disabled in the XML profile.
    pub fn set_amount(&mut self, amount: f32) {
        self.target_amount = if amount.is_finite() {
            amount.clamp(0.0, 2.0)
        } else {
            1.0
        };
    }

    #[inline]
    pub fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        if !self.enabled {
            return (l, r);
        }
        let mid = 0.5 * (l + r);
        let side = 0.5 * (l - r);
        self.amount += self.smoothing * (self.target_amount - self.amount);
        let filtered = self.mid_filter.process(mid);
        let mid_eq = mid + self.amount * (filtered - mid);
        (mid_eq + side, mid_eq - side)
    }
}

/// Speaker Surround Virtualizer: band-limited Mid/Side widening with all-pass Side
/// decorrelation. Strictly preserves mono/center vocals and bass (zero comb filtering
/// when L == R).
#[derive(Debug, Clone)]
pub struct SurroundVirtualizer {
    enabled: bool,
    width_gain: f32,
    side_hp: Biquad,
    side_ap: Biquad,
    decorr_mix: f32,
    amount: f32,
    target_amount: f32,
    smoothing: f32,
}

impl SurroundVirtualizer {
    pub fn new(fs: f32, enabled: bool, boost_db: f32) -> Self {
        let boost_norm = (boost_db / 6.0).clamp(0.0, 1.2);
        let width_gain = 0.35 * boost_norm;
        let decorr_mix = 0.25 * boost_norm;

        Self {
            enabled: enabled && boost_norm > 0.01,
            width_gain,
            // Only widen Side content above 250 Hz so bass stays tight and centered.
            side_hp: Biquad::highpass_q(fs, 250.0, std::f32::consts::FRAC_1_SQRT_2),
            // Unity-magnitude all-pass decorrelation on Side only (zero impact on center/mono).
            side_ap: Biquad::allpass_q(fs, 1400.0, 0.707),
            decorr_mix,
            amount: 1.0,
            target_amount: 1.0,
            smoothing: 1.0 - (-1.0 / (fs * 0.02)).exp(),
        }
    }

    /// Live strength multiplier, smoothed over 20 ms to avoid zipper noise.
    pub fn set_amount(&mut self, amount: f32) {
        self.target_amount = if amount.is_finite() {
            amount.clamp(0.0, 2.0)
        } else {
            1.0
        };
    }

    #[inline]
    pub fn process_stereo(&mut self, l: f32, r: f32) -> (f32, f32) {
        if !self.enabled {
            return (l, r);
        }

        let mid = 0.5 * (l + r);
        let side = 0.5 * (l - r);
        self.amount += self.smoothing * (self.target_amount - self.amount);

        let side_hi = self.side_hp.process(side);
        let side_ap = self.side_ap.process(side_hi);
        let side_decorr = side_hi + (self.decorr_mix * self.amount).min(0.45) * (side_ap - side_hi);
        let out_side = side + self.width_gain * self.amount * side_decorr;

        (mid + out_side, mid - out_side)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn live_strength_zero_is_dry_and_disabled_profiles_stay_disabled() {
        let mut dialog = DialogEnhancer::new(48000.0, true, 5.0);
        let mut surround = SurroundVirtualizer::new(48000.0, true, 6.0);
        dialog.set_amount(0.0);
        surround.set_amount(0.0);
        let mut de = 0.0_f32;
        let mut se = 0.0_f32;
        for n in 0..24000 {
            let x = 0.1 * (n as f32 * 0.3).sin();
            let (l, r) = dialog.process_stereo(x, x * 0.7);
            let (sl, sr) = surround.process_stereo(x, x * 0.7);
            if n > 12000 {
                de = de.max((l - x).abs()).max((r - x * 0.7).abs());
                se = se.max((sl - x).abs()).max((sr - x * 0.7).abs());
            }
        }
        assert!(de < 1e-5 && se < 1e-5, "de={de} se={se}");
        let mut disabled = SurroundVirtualizer::new(48000.0, false, 6.0);
        disabled.set_amount(2.0);
        assert_eq!(disabled.process_stereo(0.1, 0.2), (0.1, 0.2));
    }
    #[test]
    fn increasing_strength_changes_output() {
        let mut soft = SurroundVirtualizer::new(48000.0, true, 6.0);
        let mut strong = soft.clone();
        soft.set_amount(0.0);
        strong.set_amount(2.0);
        let mut error = 0.0;
        for n in 0..12000 {
            let x = 0.1 * (n as f32 * 0.1).sin();
            let a = soft.process_stereo(x, -0.3 * x);
            let b = strong.process_stereo(x, -0.3 * x);
            if n > 6000 {
                error += (a.0 - b.0).abs() + (a.1 - b.1).abs();
            }
        }
        assert!(error > 1.0);
    }
    #[test]
    fn surround_preserves_mono_center_without_comb_filtering() {
        let mut surround = SurroundVirtualizer::new(48000.0, true, 6.0);
        surround.set_amount(2.0);
        for freq in [120.0_f32, 500.0, 1111.0, 2222.0, 5000.0] {
            let mut max_err = 0.0_f32;
            for n in 0..4800 {
                let x = 0.2 * (2.0 * std::f32::consts::PI * freq * n as f32 / 48000.0).sin();
                let (l, r) = surround.process_stereo(x, x);
                max_err = max_err.max((l - x).abs()).max((r - x).abs());
            }
            assert!(max_err < 1e-6, "mono comb error at {freq} Hz: {max_err}");
        }
    }
}
