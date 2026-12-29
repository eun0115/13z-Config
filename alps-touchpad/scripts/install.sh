#!/usr/bin/env bash
# Safe, idempotent installer for Dell Inspiron 13z 5323 Alps Touchpad (ACPI\DLL055B)
# Adapts desktop defaults automatically across GNOME, Cinnamon, MATE, KDE Plasma, XFCE, and LXQt.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJ_DIR="$(dirname "$SCRIPT_DIR")"
REPO_ROOT="$(dirname "$PROJ_DIR")"
# shellcheck source=../../scripts/lib-dell5323-installer.sh
source "$REPO_ROOT/scripts/lib-dell5323-installer.sh"

QUIRK_SRC="$PROJ_DIR/configs/local-overrides.quirks"
XORG_SRC="$PROJ_DIR/configs/99-dell5323-touchpad.conf"
QUIRK_DST="/etc/libinput/local-overrides.quirks"
XORG_DST="/etc/X11/xorg.conf.d/99-dell5323-touchpad.conf"
MARKER_BEGIN="# >>> DELL-5323-ALPS-BEGIN >>>"
MARKER_END="# <<< DELL-5323-ALPS-END <<<"

dell5323_require_root
dell5323_check_platform
dell5323_check_hardware
dell5323_check_deps "awk,install,python3" "libinput"
dell5323_manifest init

# 1. Install DMI-scoped libinput local-overrides.quirks (idempotent managed block, manifest-backed)
dell5323_install_managed_block "touchpad" "$QUIRK_DST" "$MARKER_BEGIN" "$MARKER_END" "$QUIRK_SRC"
echo "[OK] Installed DMI-scoped libinput quirks -> $QUIRK_DST"

# 2. Install Xorg libinput config (active on Cinnamon, MATE, XFCE, KDE/GNOME X11; ignored on Wayland)
dell5323_install_file "touchpad" 0644 "$XORG_SRC" "$XORG_DST"
echo "[OK] Installed Xorg touchpad config -> $XORG_DST"

# 3. Apply desktop-environment touchpad defaults (saving originals in manifest for exact rollback)
DETECTED_DE="generic"
if [ -n "${SUDO_USER:-}" ]; then
    DETECTED_DE="$(dell5323_detect_de "$SUDO_USER")"
    echo "Detected desktop environment: ${DETECTED_DE}"

    if dell5323_user_bus_available "$SUDO_USER" && command -v gsettings >/dev/null 2>&1; then
        case "$DETECTED_DE" in
            gnome)
                echo "[INFO] Applying GNOME touchpad defaults for $SUDO_USER (saving originals in manifest)..."
                dell5323_set_gsetting "touchpad" "$SUDO_USER" org.gnome.desktop.peripherals.touchpad tap-to-click true
                dell5323_set_gsetting "touchpad" "$SUDO_USER" org.gnome.desktop.peripherals.touchpad tap-and-drag true
                dell5323_set_gsetting "touchpad" "$SUDO_USER" org.gnome.desktop.peripherals.touchpad two-finger-scrolling-enabled true
                dell5323_set_gsetting "touchpad" "$SUDO_USER" org.gnome.desktop.peripherals.touchpad disable-while-typing true
                dell5323_set_gsetting "touchpad" "$SUDO_USER" org.gnome.desktop.peripherals.touchpad click-method "'areas'"
                dell5323_set_gsetting "touchpad" "$SUDO_USER" org.gnome.desktop.peripherals.touchpad speed 0.35
                ;;
            cinnamon)
                TP_SCHEMA="org.cinnamon.desktop.peripherals.touchpad"
                if ! dell5323_gsetting_schema_exists "$SUDO_USER" "$TP_SCHEMA"; then
                    TP_SCHEMA="org.gnome.desktop.peripherals.touchpad"
                fi
                echo "[INFO] Applying Cinnamon touchpad defaults ($TP_SCHEMA) for $SUDO_USER..."
                dell5323_set_gsetting "touchpad" "$SUDO_USER" "$TP_SCHEMA" tap-to-click true
                dell5323_set_gsetting "touchpad" "$SUDO_USER" "$TP_SCHEMA" two-finger-scrolling-enabled true
                dell5323_set_gsetting "touchpad" "$SUDO_USER" "$TP_SCHEMA" disable-while-typing true
                dell5323_set_gsetting "touchpad" "$SUDO_USER" "$TP_SCHEMA" click-method "'areas'"
                dell5323_set_gsetting "touchpad" "$SUDO_USER" "$TP_SCHEMA" speed 0.35
                ;;
            mate)
                echo "[INFO] Applying MATE touchpad defaults for $SUDO_USER..."
                dell5323_set_gsetting "touchpad" "$SUDO_USER" org.mate.peripherals-touchpad tap-to-click true
                dell5323_set_gsetting "touchpad" "$SUDO_USER" org.mate.peripherals-touchpad vertical-two-finger-scrolling true
                dell5323_set_gsetting "touchpad" "$SUDO_USER" org.mate.peripherals-touchpad horizontal-two-finger-scrolling true
                dell5323_set_gsetting "touchpad" "$SUDO_USER" org.mate.peripherals-touchpad disable-while-typing true
                dell5323_set_gsetting "touchpad" "$SUDO_USER" org.mate.peripherals-touchpad touchpad-enabled true
                ;;
            *)
                echo "[INFO] ${DETECTED_DE} uses libinput quirks ($QUIRK_DST) and Xorg config ($XORG_DST) directly."
                ;;
        esac
    fi
fi

dell5323_manifest mark-component "touchpad" "$(date -Is)"

echo ""
echo "Project A installation complete (Desktop: ${DETECTED_DE}). Log out and back in for libinput quirks to take full effect."
echo "  - Verify   : sudo bash $SCRIPT_DIR/probe-alps.sh"
echo "  - Rollback : sudo bash $SCRIPT_DIR/uninstall.sh"
