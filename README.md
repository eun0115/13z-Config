# Waves MaxxAudio 4 on Linux – Dell Inspiron 13z 5323

A Linux implementation of the Waves MaxxAudio 4 speaker profiles found in the Dell Inspiron 13z 5323. The project uses the original `5B_MA4.mps` profile and reverse-engineered Cirrus Logic CS4213 codec settings (`1028:055B`) to bring back the laptop's original audio processing.

It uses an ALSA HDA patch to configure the codec during boot and a PipeWire filter-chain to handle audio processing in userspace. The setup works across Linux distributions that use ALSA and PipeWire.

## Features

- **Cirrus Logic CS4213 initialization:** Applies the HDA `InitVerbs` extracted from Dell's `CSLFDx64.sys`, including settings for NID `0x01` and vendor widget NID `0x09`.
- **PipeWire DSP:** Uses an 11-node filter-chain with built-in biquad filters. No external LADSPA or LV2 plugins are needed.
- **Audio profiles:** Switch between `MaxxSense`, `Music`, `Movies`, `Voice`, `Gaming`, and `Off` without restarting PipeWire.
- **Profile indicator:** Displays a small floating OSD for 1.5 seconds through `dell5323-osd`.
- **Preamp control:** Adjust the output preamp using `dell5323-audio-mode preamp [dB]`. Values are limited to `-12.0` through `+6.0 dB`.
- **Persistent service:** Runs as a PipeWire client with `core.daemon = false` and follows `pipewire.service` through systemd.

## Installation

```bash
sudo bash install.sh
```

The installer sets up the CS4213 firmware, PipeWire DSP configuration, audio mode command, and OSD.

## Uninstallation

```bash
sudo bash uninstall.sh
```

The uninstaller uses the installation manifest to remove the installed files and restore the previous configuration.
