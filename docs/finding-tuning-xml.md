# Finding and Configuring Your Local OEM Tuning XML

OpenDolby **does not bundle or redistribute** proprietary OEM tuning files for arbitrary machines. For accurate built-in speaker calibration, extract the tuning XML that strictly matches your laptop's hardware Subsystem ID from your own Windows partition or OEM driver package.

> [!CAUTION]
> **Never mix tuning files across laptop models**: speaker enclosure resonances, high-pass crossover frequencies (HPF), and gain curves vary drastically. Applying another model's XML can cause distortion or physical speaker damage.

---

## 1. Check Your Audio Controller's PCI Subsystem ID

Run the following command in a Linux terminal to inspect the subsystem vendor and device IDs:

```sh
lspci -nnvn | grep -A4 -i "audio\|multimedia"
```

Or read directly from sysfs:

```sh
for card in /sys/class/sound/card*; do
  if [ -f "$card/device/subsystem_vendor" ]; then
    printf "%s: vendor=%s device=%s\n" \
      "$(basename "$card")" \
      "$(cat "$card/device/subsystem_vendor")" \
      "$(cat "$card/device/subsystem_device")"
  fi
done
```

For example, `vendor=0x1043 device=0x1693` (ASUS `1043`, model subsystem `1693`) typically appears in filenames as `SUBSYS_10431693` or `PCI_SUBSYS_16931043`.

---

## 2. Search Your Windows Partition (Read-Only)

If your machine has a dual-boot Windows partition mounted read-only at `/mnt/windows`, search `DriverStore/FileRepository` by Subsystem ID:

```sh
find /mnt/windows/Windows/System32/DriverStore/FileRepository \
  -iname "*10431693*.xml" -o -iname "*16931043*.xml" 2>/dev/null
```

> Replace `10431693` / `16931043` with your own 4-hex-digit vendor and device IDs from step 1. Common locations include:
> - `DEV_0294_SUBSYS_10431693_PCI_SUBSYS_16931043.xml`
> - Inside `dax3_ext_*` or `dolbyaposwc_*` driver directories.

If you no longer have Windows installed, download the Windows audio/Dolby extension driver package (`.exe`, `.cab`, or `.zip`) for your **exact model** from the manufacturer's support page, extract it locally with `cabextract` or `7z`, and search by Subsystem ID.

---

## 3. Install and Verify the Tuning File

Copy your machine's XML to the default user config location:

```sh
mkdir -p "${XDG_CONFIG_HOME:-$HOME/.config}/opendolby"
cp /path/to/your_machine_tuning.xml "${XDG_CONFIG_HOME:-$HOME/.config}/opendolby/tuning.xml"
chmod 600 "${XDG_CONFIG_HOME:-$HOME/.config}/opendolby/tuning.xml"
```

Verify that the CLI parses it cleanly and finds the `internal_speaker` endpoint:

```sh
./target/release/dolby-rs inspect --profile dynamic
```

Once `XML version`, available profiles (`dynamic`, `movie`, `music`, `game`, `voice`, etc.), and `CP` / `VLLDP` parameters are printed, launch `dolby-gui` (or select the file under **Settings -> Tuning File**) and enable audio processing.
