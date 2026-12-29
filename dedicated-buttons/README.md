# Project C — Three Dedicated Physical Buttons (Dell Inspiron 13z 5323)

## Confirmed 1-to-1 Hardware Mapping (Linux / Secure Boot Safe)

| Physical Button | Confirmed Linux Hardware Event | Native Linux Restoration |
| :--- | :--- | :--- |
| **Button 1 (Leftmost — Settings)** | Upstream `Quickstart Button 1` (`PNP0C32:00`, `KEY_UNKNOWN=240`) + `dell_wmi` `0xe0f0` | Opens native GTK 3 / GTK 4 (Cairo) / Zenity / KDialog **Instant Launch Settings GUI** (`dell5323-button-config`) to remap Button 3 |
| **Button 2 (Middle — MaxxAudio)** | `dell_wmi` `0x0000 / 0xe02a` (press) + `0xe02b` (release) | Live-cycles **MaxxAudio 4 PipeWire DSP** modes (`dell5323-audio-mode cycle`) + floating icon OSD |
| **Button 3 (Rightmost — Instant Launch)** | PS/2 `atkbd serio0` scancode **`0x60`** *(make-only, no hardware release scancode!)* | Mapped to **`!KEY_PROG3`** (`force_release` + `XF86Launch3`) via `udev` `hwdb` → bound automatically for your desktop environment → runs configured action (default: **Toggle Mic Mute**) + bottom-center floating icon OSD (`dell5323-osd`) |

## Cross-Desktop Environment Support

`scripts/install.sh` auto-detects the active (or installed) Linux desktop environment and registers Button 3 natively with manifest-backed rollback:

| Desktop Environment | Button 3 Shortcut Backend | Key Binding |
| :--- | :--- | :--- |
| **GNOME / Ubuntu / Pop!_OS / Budgie** | `org.gnome.settings-daemon.plugins.media-keys` (`gsettings`) | `Launch3` |
| **Cinnamon (Linux Mint, Fedora, Arch)** | `org.cinnamon.desktop.keybindings` (`gsettings`) | `['XF86Launch3']` |
| **MATE (Ubuntu MATE, Mint MATE)** | `org.mate.control-center.keybinding` (`gsettings` / `dconf`) | `XF86Launch3` |
| **KDE Plasma 5 & 6 (Kubuntu, Fedora KDE, Arch)** | `~/.local/share/applications/dell5323-button3.desktop` + `kglobalshortcutsrc` (`kwriteconfig6`/`5`) | `Launch (5)` *(Qt mapping for `XF86Launch3`)* |
| **XFCE (Xubuntu, Mint XFCE, Debian XFCE)** | `xfce4-keyboard-shortcuts` (`xfconf-query`) | `/commands/custom/XF86Launch3` |
| **LXQt (Lubuntu, Fedora/Arch LXQt)** | `~/.config/lxqt/globalkeyshortcuts.conf` | `XF86Launch3` |
| **Other WMs (i3, Sway, Hyprland, Openbox)** | Prints one-line binding hint (`XF86Launch3` → `/usr/local/bin/dell5323-run-button3`) | `XF86Launch3` |

Both `dell5323-buttons.service` and `dell5323-osd.service` use `WantedBy=default.target` (not GNOME/KDE-only `graphical-session.target`) so Buttons 1, 2, and the floating OSD start reliably across Cinnamon, MATE, XFCE, LXQt, KDE Plasma, and GNOME.

## Zero-DKMS, Secure-Boot-Safe Architecture

- **`configs/90-dell5323-buttons.hwdb`** — Maps `atkbd` scancode `0x60` → **`!prog3`**, enabling kernel `force_release` (`96` in `/sys/devices/platform/i8042/serio0/force_release`) so the missing hardware break scancode never causes stuck-key auto-repeat storms.
- **`configs/99-dell5323-buttons-input.rules`** — Grants `uaccess` strictly to `Quickstart Button 1/2` and `Dell WMI hotkeys` (never exposes `AT Translated Set 2 keyboard`).
- **`src/dell5323-buttons-daemon.py`** — Resilient user daemon matching devices by ACPI/WMI sysfs identity + name, reconciling missing devices after suspend/resume, auto-restarting the `journalctl -k` Button 2 watcher on exit, inheriting X11/Wayland/D-Bus env cleanly across DEs, and launching custom actions safely via `shlex.split` (`shell=False`).
- **`src/dell5323-button-config.py`** — Instant Launch remapper UI (prefers GTK 3 first, falls back to GTK 4 with `GSK_RENDERER=cairo` to avoid Ivy Bridge HD 4000 GPU hangs, then `zenity`, then `kdialog`).
- **`src/dell5323-run-button3`** — Pure-bash cross-DE hot-path runner with 200 ms `flock -n` cooldown guard, DE-aware `open-settings`/`open-calculator`/`open-terminal` presets, and safe `shlex` custom-command execution.
- **`src/dell5323-osd.py`** — Resident GTK 3 floating Icon OSD popup (1.5 s auto-hide) using X11/XWayland override-redirect `Gtk.WindowType.POPUP` so docks/panels/taskbars never show a flashing icon; falls back cleanly to 1.5 s `CloseNotification` on pure Wayland without XWayland.
- **`patches/0001-platform-x86-dell-wmi-inspiron-5323-keys.patch`** — Upstream-ready kernel patch for `drivers/platform/x86/dell/dell-wmi-base.c` (once upstreamed/applied, eliminates `systemd-journal` group membership completely).

## Security Note (`systemd-journal`)

On stock Secure-Boot kernels without the `dell-wmi-base.c` patch, `install.sh` adds `$SUDO_USER` to `systemd-journal` so `dell5323-buttons-daemon` can watch `dell_wmi` `0xe02a` events without root privileges. Membership is recorded in `/var/lib/dell5323-drivers/manifest.json` and automatically reverted by `uninstall.sh` if added by our installer.

## Usage

```bash
sudo bash scripts/install.sh                          # Auto-detects active/installed DE
DELL5323_DE=cinnamon sudo bash scripts/install.sh     # Optional explicit DE override (gnome|cinnamon|mate|kde|xfce|lxqt)
sudo bash scripts/uninstall.sh                        # Exact manifest-driven rollback
```
