#!/usr/bin/env bash
# Safe, idempotent zero-DKMS installer for Dell Inspiron 13z 5323's Three Dedicated Physical Buttons
# Works across GNOME, Cinnamon, MATE, KDE Plasma, XFCE, LXQt, and other systemd Linux distros (Secure Boot safe).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJ_DIR="$(dirname "$SCRIPT_DIR")"
REPO_ROOT="$(dirname "$PROJ_DIR")"
# shellcheck source=../../scripts/lib-dell5323-installer.sh
source "$REPO_ROOT/scripts/lib-dell5323-installer.sh"

dell5323_require_root
dell5323_check_platform
dell5323_check_hardware
dell5323_check_deps "install,python3,udevadm,journalctl" "wpctl,flock,notify-send,gdbus"
dell5323_manifest init

echo "=== 1. Installing udev hwdb keymap for Button 3 (atkbd 0x60 -> !KEY_PROG3 with force_release) ==="
dell5323_install_file "buttons" 0644 "$PROJ_DIR/configs/90-dell5323-buttons.hwdb" /etc/udev/hwdb.d/90-dell5323-buttons.hwdb
if command -v systemd-hwdb >/dev/null 2>&1; then
    systemd-hwdb update
else
    udevadm hwdb --update
fi

echo "=== 2. Installing scoped udev uaccess rule (Quickstart Button 1/2 + Dell WMI hotkeys) ==="
dell5323_install_file "buttons" 0644 "$PROJ_DIR/configs/99-dell5323-buttons-input.rules" /etc/udev/rules.d/99-dell5323-buttons-input.rules
udevadm control --reload-rules
udevadm trigger --subsystem-match=input --sysname-match="event*" || true
if [ -r /sys/devices/platform/i8042/serio0/force_release ]; then
    echo "[OK] atkbd force_release list: $(cat /sys/devices/platform/i8042/serio0/force_release)"
fi

echo "=== 3. Installing config, Button 1 GUI, Button 3 runner, Instant Launch OSD, daemon, and user units ==="
if [ ! -f /etc/dell5323-buttons.conf ]; then
    dell5323_install_file "buttons" 0644 "$PROJ_DIR/configs/dell5323-buttons.conf" /etc/dell5323-buttons.conf
else
    # Track existing file in manifest without overwriting local admin edits
    dell5323_manifest record-file "buttons" /etc/dell5323-buttons.conf 0
fi
dell5323_install_file "buttons" 0755 "$PROJ_DIR/src/dell5323-buttons-daemon.py" /usr/local/bin/dell5323-buttons-daemon
dell5323_install_file "buttons" 0755 "$PROJ_DIR/src/dell5323-button-config.py" /usr/local/bin/dell5323-button-config
dell5323_install_file "buttons" 0755 "$PROJ_DIR/src/dell5323-run-button3" /usr/local/bin/dell5323-run-button3
dell5323_install_file "buttons" 0755 "$PROJ_DIR/src/dell5323-osd.py" /usr/local/bin/dell5323-osd
dell5323_install_file "buttons" 0644 "$PROJ_DIR/configs/dell5323-buttons.service" /etc/systemd/user/dell5323-buttons.service
dell5323_install_file "buttons" 0644 "$PROJ_DIR/configs/dell5323-osd.service" /etc/systemd/user/dell5323-osd.service

# 4. Grant journal read access ONLY for stock kernels without patched dell-wmi 0xe02a
# (Recorded in manifest so uninstall cleanly reverts membership if added here)
DETECTED_DE="generic"
if [ -n "${SUDO_USER:-}" ]; then
    dell5323_add_user_group "buttons" "$SUDO_USER" "systemd-journal"
    DETECTED_DE="$(dell5323_detect_de "$SUDO_USER")"
    echo "Detected desktop environment: ${DETECTED_DE} (override with DELL5323_DE=<gnome|cinnamon|mate|kde|xfce|lxqt>)"

    if dell5323_user_bus_available "$SUDO_USER"; then
        echo "=== 4. Enabling systemd user daemons for $SUDO_USER ==="
        dell5323_enable_user_service "buttons" "$SUDO_USER" "dell5323-buttons.service"
        dell5323_enable_user_service "buttons" "$SUDO_USER" "dell5323-osd.service"
    else
        echo "[INFO] No active systemd user bus for $SUDO_USER (TTY/SSH install)."
        echo "       After graphical login, run: systemctl --user enable --now dell5323-buttons.service dell5323-osd.service"
    fi

    echo "=== 5. Registering ${DETECTED_DE^^} shortcut for Button 3 (XF86Launch3 -> dell5323-run-button3) ==="
    dell5323_register_button3_shortcut \
        "buttons" \
        "$SUDO_USER" \
        "$DETECTED_DE" \
        "Dell 5323 Button 3 (Instant Launch)" \
        "/usr/local/bin/dell5323-run-button3"
fi

dell5323_manifest mark-component "buttons" "$(date -Is)"

echo ""
echo "Project C installation complete (Desktop: ${DETECTED_DE} — ZERO kernel modules modified, Secure Boot safe)!"
echo "  - First-time install        : log out and back in once so systemd-journal membership & shortcuts apply."
echo "  - Button 1 (Settings)       : Opens Dell 5323 Instant Launch GUI (dell5323-button-config)"
echo "  - Button 2 (MaxxAudio)      : Cycles MaxxAudio 4 PipeWire DSP mode + floating icon OSD"
echo "  - Button 3 (Instant Launch) : Toggles Mic Mute by default + floating icon OSD (remap via Button 1)"
echo "  - Switch DE later           : re-run with DELL5323_DE=<gnome|cinnamon|mate|kde|xfce|lxqt>"
echo "  - Check daemon logs         : journalctl --user -u dell5323-buttons.service -f"
echo "  - Safe rollback             : sudo bash $SCRIPT_DIR/uninstall.sh"
