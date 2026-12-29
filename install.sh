#!/usr/bin/env bash
# Standalone cross-distro installer for Dell Inspiron 13z 5323 Cirrus CS4213 + MaxxAudio 4 DSP
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=scripts/lib-dell5323-installer.sh
source "$ROOT_DIR/scripts/lib-dell5323-installer.sh"

FW_DIR="$(dell5323_detect_firmware_dir)"
FW_SRC="$ROOT_DIR/configs/dell-5323-cs4213.fw"
MODPROBE_SRC="$ROOT_DIR/configs/dell-5323-cs4213.conf"
PW_MAIN_SRC="$ROOT_DIR/configs/pipewire/dell5323-maxxaudio.conf"
SVC_SRC="$ROOT_DIR/configs/dell5323-maxxaudio.service"
BIN_SRC="$ROOT_DIR/src/dell5323-audio-mode"
OSD_BIN_SRC="$ROOT_DIR/src/dell5323-osd.py"
OSD_SVC_SRC="$ROOT_DIR/configs/dell5323-osd.service"
APP_DIR="$ROOT_DIR/app"
APP_BIN_SRC="$APP_DIR/target/release/dell5323-maxxaudio-app"
APP_DESKTOP_SRC="$ROOT_DIR/configs/dell5323-maxxaudio.desktop"
APP_ICON_SRC="$ROOT_DIR/assets/dell5323-maxxaudio.svg"

FW_DST="$FW_DIR/dell-5323-cs4213.fw"
MODPROBE_DST="/etc/modprobe.d/dell-5323-cs4213.conf"
PW_MAIN_DST="/usr/share/dell5323-maxxaudio/pipewire/dell5323-maxxaudio.conf"
SVC_DST="/etc/systemd/user/dell5323-maxxaudio.service"
BIN_DST="/usr/local/bin/dell5323-audio-mode"
OSD_BIN_DST="/usr/local/bin/dell5323-osd"
OSD_SVC_DST="/etc/systemd/user/dell5323-osd.service"
APP_BIN_DST="/usr/local/bin/dell5323-maxxaudio-app"
APP_DESKTOP_DST="/usr/share/applications/dell5323-maxxaudio.desktop"
APP_ICON_DST="/usr/share/icons/hicolor/scalable/apps/dell5323-maxxaudio.svg"

dell5323_require_root
dell5323_check_platform
dell5323_check_hardware
dell5323_check_deps "install,pipewire,pw-cli,pw-dump,python3" "wpctl,pactl,flock,notify-send,gdbus"
dell5323_manifest init

TARGET_USER="$(dell5323_detect_target_user)"

build_rust_app() {
    local cargo_cmd=""
    if [ -n "$TARGET_USER" ]; then
        local user_home
        user_home="$(getent passwd "$TARGET_USER" | cut -d: -f6 || true)"
        if [ -n "$user_home" ] && [ -x "$user_home/.cargo/bin/cargo" ]; then
            cargo_cmd="$user_home/.cargo/bin/cargo"
        elif command -v cargo >/dev/null 2>&1; then
            cargo_cmd="$(command -v cargo)"
        fi
        if [ -n "$cargo_cmd" ]; then
            echo "[INFO] Building native Rust Waves MaxxAudio 4 popup app (as $TARGET_USER)..."
            dell5323_run_as_user "$TARGET_USER" env \
                PATH="${user_home:+$user_home/.cargo/bin:}$PATH" \
                "$cargo_cmd" build --release --manifest-path "$APP_DIR/Cargo.toml"
            return $?
        fi
    elif command -v cargo >/dev/null 2>&1; then
        echo "[INFO] Building native Rust Waves MaxxAudio 4 popup app..."
        cargo build --release --manifest-path "$APP_DIR/Cargo.toml"
        return $?
    fi
    return 1
}

if grep -rEl '^[[:space:]]*options[[:space:]]+snd[-_]hda[-_]intel' /etc/modprobe.d/ 2>/dev/null | grep -vqF "$MODPROBE_DST"; then
    echo "[WARN] Another file in /etc/modprobe.d/ already defines snd-hda-intel options:" >&2
    grep -rnE '^[[:space:]]*options[[:space:]]+snd[-_]hda[-_]intel' /etc/modprobe.d/ 2>/dev/null | grep -vF "$MODPROBE_DST" >&2 || true
    echo "       Verify options do not conflict with patch=dell-5323-cs4213.fw." >&2
fi

# 1. Install CS4213 HDA codec early-patch firmware + modprobe config (manifest-backed)
dell5323_install_file "audio" 0644 "$FW_SRC" "$FW_DST"
dell5323_install_file "audio" 0644 "$MODPROBE_SRC" "$MODPROBE_DST"
echo "[OK] Installed CS4213 HDA early-patch firmware -> $FW_DST"
echo "[OK] Installed modprobe config -> $MODPROBE_DST"

# 2. Install persistent PipeWire client filter-chain + service + CLI + floating OSD
dell5323_install_file "audio" 0644 "$PW_MAIN_SRC" "$PW_MAIN_DST"
dell5323_install_file "audio" 0644 "$SVC_SRC" "$SVC_DST"
dell5323_install_file "audio" 0755 "$BIN_SRC" "$BIN_DST"
dell5323_install_file "audio" 0755 "$OSD_BIN_SRC" "$OSD_BIN_DST"
dell5323_install_file "audio" 0644 "$OSD_SVC_SRC" "$OSD_SVC_DST"
echo "[OK] Installed persistent PipeWire MaxxAudio 4 filter-chain -> $PW_MAIN_DST"
echo "[OK] Installed live mode switcher CLI -> $BIN_DST"

# 3. Build & install native Rust GTK 3 popup app + desktop launcher + icon
APP_INSTALLED=0
if [ -x "$APP_BIN_SRC" ] || build_rust_app; then
    dell5323_install_file "audio" 0755 "$APP_BIN_SRC" "$APP_BIN_DST"
    dell5323_install_file "audio" 0644 "$APP_DESKTOP_SRC" "$APP_DESKTOP_DST"
    dell5323_install_file "audio" 0644 "$APP_ICON_SRC" "$APP_ICON_DST"
    APP_INSTALLED=1
    echo "[OK] Installed native Rust Waves MaxxAudio 4 app -> $APP_BIN_DST"
    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database -q /usr/share/applications 2>/dev/null || true
    fi
    if command -v gtk-update-icon-cache >/dev/null 2>&1; then
        gtk-update-icon-cache -q -t -f /usr/share/icons/hicolor 2>/dev/null || true
    fi
else
    echo "[WARN] Could not build the Rust popup app (missing cargo/rustc or libgtk-3-dev)." >&2
    echo "       Install Rust + GTK 3 dev headers and re-run install.sh:" >&2
    dell5323_print_rust_pkg_hint
fi

# 4. Enable & restart persistent MaxxAudio filter-chain + floating OSD & bind QuickSet Button 2
if [ -n "$TARGET_USER" ]; then
    if [ "$APP_INSTALLED" -eq 1 ]; then
        dell5323_run_as_user "$TARGET_USER" "$APP_BIN_DST" --bind-quickset || true
    fi

    if dell5323_user_bus_available "$TARGET_USER"; then
        dell5323_enable_user_service "audio" "$TARGET_USER" "dell5323-maxxaudio.service"
        dell5323_enable_user_service "audio" "$TARGET_USER" "dell5323-osd.service"

        CUR_MODE="$(dell5323_run_as_user "$TARGET_USER" "$BIN_DST" get 2>/dev/null | awk '{print $1}' || echo maxxsense)"
        dell5323_run_as_user "$TARGET_USER" "$BIN_DST" set "${CUR_MODE:-maxxsense}" || true
    fi
fi

dell5323_manifest mark-component "audio" "$(date -Is)"

echo ""
echo "Dell Inspiron 13z 5323 MaxxAudio 4 + CS4213 installation complete!"
echo "  - First-time install : reboot once so snd-hda-intel loads $FW_DST."
echo "  - QuickSet Button 2  : Press the MaxxAudio button (WhatsQuickSet) to toggle the minimal profile popup"
echo "  - Desktop app (GUI)  : Launch 'Waves MaxxAudio 4' from your app menu or run: dell5323-maxxaudio-app"
echo "  - Switch modes live  : dell5323-audio-mode set {maxxsense|music|movies|voice|gaming|off}  (or 'cycle')"
echo "  - Tune DSP preamp    : dell5323-audio-mode preamp [dB]  (e.g. -2.0 to +3.0)"
echo "  - Inspect live state : dell5323-audio-mode status"
echo "  - Rollback           : sudo bash $ROOT_DIR/uninstall.sh"
