# Hardware Compatibility & Device Support

OpenDolby is experimental software. Local OEM tuning XMLs are **only applied automatically to verified, available built-in laptop speakers**—never to arbitrary sound cards, headphones, Bluetooth devices, or HDMI/DisplayPort outputs.

## Verified Hardware

| Brand / Model | Audio Codec / Subsystem | Distro | Status | Notes |
| --- | --- | --- | --- | --- |
| ASUS Zenbook UX3404VC | Realtek ALC294 (`0x10431693`) | Fedora (PipeWire) | Verified | Verified main DSP path, optional A/B level matching, single-instance background daemon, and output restoration |

## Support Boundaries

- **Other models**: The parser reads standard DAX3 OEM tuning XMLs (see [finding-tuning-xml.md](finding-tuning-xml.md)), but each laptop model requires its own matching OEM XML and on-hardware verification.
- **Non-speaker outputs**: Headphones, USB DACs, Bluetooth audio, HDMI/DP outputs, and virtual sinks are excluded from automatic speaker tuning.
- **Platforms**: Linux + PipeWire only. macOS and Windows are not supported.

## Community Inspiration & Scope

- Device discovery and per-device binding concepts were inspired by `speaker-tuning-to-easyeffects` and EasyEffects.
- OpenDolby does **not** copy any GPL code and does **not** inherit upstream hardware compatibility claims.

## Feedback & Testing Checklist

When reporting test results on another Linux laptop or distro, please include redacted details (do **not** upload raw OEM files or full system dumps containing serial numbers):

- **Model**: e.g., `ASUS Zenbook UX3404VC`
- **Distro**: e.g., `Fedora 41` / `Ubuntu 24.04`
- **PipeWire version**: output of `pipewire --version`
- **Device type**: Built-in speaker / Headphones / USB / Bluetooth / HDMI
- **Redacted device node**: node name and description from `pactl` or `wpctl`
- **XML origin**: local extraction path or driver source description (without attaching the file)
