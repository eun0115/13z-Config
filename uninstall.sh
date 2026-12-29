#!/usr/bin/env bash
# Standalone manifest-driven rollback for Dell Inspiron 13z 5323 CS4213 + MaxxAudio 4 DSP
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib-dell5323-installer.sh
source "$ROOT_DIR/scripts/lib-dell5323-installer.sh"

dell5323_require_root
TARGET_USER="$(dell5323_detect_target_user)"

if [ -n "$TARGET_USER" ] && [ -x /usr/local/bin/dell5323-maxxaudio-app ]; then
    dell5323_run_as_user "$TARGET_USER" /usr/local/bin/dell5323-maxxaudio-app --unbind-quickset 2>/dev/null || true
fi

if [ -n "$TARGET_USER" ] && dell5323_user_bus_available "$TARGET_USER"; then
    if command -v pactl >/dev/null 2>&1; then
        dell5323_run_as_user "$TARGET_USER" pactl set-default-sink alsa_output.pci-0000_00_1b.0.analog-stereo 2>/dev/null || true
    fi
fi

if [ -f "$DELL5323_STATE_DIR/manifest.json" ]; then
    dell5323_rollback_component "audio"
fi

if [ -n "$TARGET_USER" ] && dell5323_user_bus_available "$TARGET_USER"; then
    dell5323_run_as_user "$TARGET_USER" systemctl --user disable --now dell5323-maxxaudio.service 2>/dev/null || true
    dell5323_run_as_user "$TARGET_USER" systemctl --user disable --now dell5323-osd.service 2>/dev/null || true
    dell5323_run_as_user "$TARGET_USER" systemctl --user daemon-reload 2>/dev/null || true
fi

rm -f /usr/lib/firmware/dell-5323-cs4213.fw /lib/firmware/dell-5323-cs4213.fw
rm -f /etc/modprobe.d/dell-5323-cs4213.conf
rm -f /etc/systemd/user/dell5323-maxxaudio.service
rm -f /etc/systemd/user/dell5323-osd.service
rm -f /usr/local/bin/dell5323-audio-mode
rm -f /usr/local/bin/dell5323-osd
rm -f /usr/local/bin/dell5323-maxxaudio-app
rm -f /usr/share/applications/dell5323-maxxaudio.desktop
rm -f /usr/share/icons/hicolor/scalable/apps/dell5323-maxxaudio.svg
rm -rf /usr/share/dell5323-maxxaudio

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q /usr/share/applications 2>/dev/null || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor 2>/dev/null || true
fi

echo "[OK] Rollback complete."
echo "Note: User preferences in ~/.config/dell5323-maxxaudio/ were preserved."
echo "      Reboot to restore stock snd-hda-intel codec initialization."
