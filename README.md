# Dell Inspiron 13z 5323 — Cirrus Logic CS4213 + Waves MaxxAudio 4 (`5B_MA4`) Linux DSP

Standalone cross-distro Linux restoration for the **Dell Inspiron 13z 5323** Cirrus Logic CS4213 codec (`1028:055B`) and Waves MaxxAudio 4 (`5B_MA4.mps`) speaker profiles using ALSA HDA early-patching and a persistent PipeWire client `filter-chain` with live zero-interruption mode switching.

## Features
- **CS4213 HDA `InitVerbs` early-patch** (`configs/dell-5323-cs4213.fw`) extracted from `CSLFDx64.sys` (`NID 0x01` & vendor widget `NID 0x09`).
- **Persistent 11-node PipeWire client `filter-chain`** (`core.daemon = false`, `1024/48000` ≈ 21.33 ms buffer period, `BindsTo=pipewire.service`) using built-in biquads — zero external LADSPA/LV2 plugins required.
- **Zero-interruption live mode switching** (`MaxxSense`, `Music`, `Movies`, `Voice`, `Gaming`, `Off`) via `pw-cli set-param` + 1.5 s floating icon OSD (`dell5323-osd`).
- **Safe default gain staging & live preamp** (`dell5323-audio-mode preamp [dB]`, clamped `[-12.0, +6.0] dB`).

## Install & Rollback

```bash
sudo bash install.sh      # Install CS4213 firmware, PipeWire client DSP, CLI & floating OSD
sudo bash uninstall.sh    # Exact manifest-driven rollback
```

## Usage
```bash
dell5323-audio-mode cycle         # Cycle modes live without stopping playback
dell5323-audio-mode set music     # Switch directly to a preset
dell5323-audio-mode preamp +1.5   # Adjust DSP preamp live
dell5323-audio-mode status        # Show active mode, preamp, buffer & live PipeWire nodes
```

- **Physically validated:** Ubuntu 26.04.1 LTS (Kernel `7.0.0-56-generic`, PipeWire `1.6.2`, Secure Boot enabled).
- **Cross-distro ready:** Supports Debian/Ubuntu/Mint, Fedora/RHEL (SELinux `restorecon`), Arch/Manjaro/EndeavourOS, and openSUSE.
