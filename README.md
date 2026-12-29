# Waves MaxxAudio 4 on Linux

A Linux implementation of the Waves MaxxAudio 4 speaker profiles found in the Dell Inspiron 13z 5323. The project uses the original `5B_MA4.mps` profile and reverse-engineered Cirrus Logic CS4213 codec settings (`1028:055B`) to bring back the laptop's original audio processing.

It uses an ALSA HDA patch to configure the codec during boot and a PipeWire filter-chain to handle audio processing in userspace. The setup works across Linux distributions that use ALSA and PipeWire.

## Features

- **Cirrus Logic CS4213 initialization:** Applies the HDA `InitVerbs` extracted from Dell's `CSLFDx64.sys`, including settings for NID `0x01` and vendor widget NID `0x09`.
- **PipeWire DSP:** Uses an 11-node filter-chain with built-in biquad filters. No external LADSPA or LV2 plugins are needed.
- **Minimal QuickSet popup app (Rust + GTK 3):** Fast native Rust binary (`Waves MaxxAudio 4` / `dell5323-maxxaudio-app`) with a compact 6-profile tile switcher (`MaxxSense`, `Music`, `Movies`, `Voice`, `Gaming`, `Off`).
- **Dell QuickSet integration:** Automatically binds the MaxxAudio button (Button 2 / `KEY_PROG2` in [WhatsQuickSet](https://github.com/eun0115/WhatsQuickSet)) to `dell5323-maxxaudio-app --toggle`, so pressing the hardware button pops up or dismisses the minimal profile switcher.
- **Audio profiles:** Switch between `MaxxSense`, `Music`, `Movies`, `Voice`, `Gaming`, and `Off` without restarting PipeWire.
- **Profile indicator:** Displays a small floating OSD for 1.5 seconds through `dell5323-osd`.
- **Preamp control:** Adjust the output preamp via `dell5323-audio-mode preamp [dB]`. Values are limited to `-12.0` through `+6.0 dB`.
- **Persistent service:** Runs as a PipeWire client with `core.daemon = false` and follows `pipewire.service` through systemd.

## Installation

```bash
sudo bash install.sh
```

The installer automatically installs any missing runtime and build dependencies (`pipewire`, `wireplumber`, `cargo`/`rustc`, `pkg-config`, and GTK 3 development headers across Debian/Ubuntu/Mint, Fedora/RHEL, Arch, and openSUSE), compiles the native Rust **Waves MaxxAudio 4** popup app, sets up the CS4213 firmware, PipeWire DSP configuration, CLI, floating OSD, and binds `KEY_PROG2` in `~/.config/dell5323-buttons.conf` for [WhatsQuickSet](https://github.com/eun0115/WhatsQuickSet).

## Minimal Popup App & Dell QuickSet Button

With [WhatsQuickSet](https://github.com/eun0115/WhatsQuickSet) installed, pressing the **MaxxAudio** QuickSet button (Button 2) toggles the minimal popup window open and closed (`dell5323-maxxaudio-app --toggle`).

You can also open it from your application menu (**Waves MaxxAudio 4**) or terminal:

```bash
dell5323-maxxaudio-app           # Open the minimal popup
dell5323-maxxaudio-app --toggle  # Toggle open/closed (bound to QuickSet Button 2)
```

If you want to bind/unbind QuickSet Button 2 without re-running `install.sh`:

```bash
dell5323-maxxaudio-app --bind-quickset
dell5323-maxxaudio-app --unbind-quickset
```

Keyboard shortcuts inside the popup: `1`–`6` pick profiles directly, `C` cycles next, and `Esc` closes the window.

## Uninstallation

```bash
sudo bash uninstall.sh
```

The uninstaller uses the installation manifest to remove the installed files and restore the previous configuration.
