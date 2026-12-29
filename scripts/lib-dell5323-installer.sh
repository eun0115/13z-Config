#!/usr/bin/env bash
# lib-dell5323-installer.sh
# Shared preflight, hardware guard, desktop-environment detection, idempotent
# backup/manifest, and exact cross-DE rollback helpers for all
# Dell Inspiron 13z 5323 Linux Driver installers & uninstallers.

DELL5323_LIB_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DELL5323_MANIFEST_HELPER="$DELL5323_LIB_DIR/manifest_helper.py"
export DELL5323_STATE_DIR="${DELL5323_STATE_DIR:-/var/lib/dell5323-drivers}"

dell5323_require_root() {
    if [ "$(id -u)" -ne 0 ]; then
        echo "ERROR: Please run with sudo: sudo bash $0" >&2
        exit 1
    fi
}

dell5323_check_platform() {
    if [ ! -d /run/systemd/system ]; then
        echo "ERROR: systemd is required (not detected at /run/systemd/system)." >&2
        echo "       Unsupported init system; aborting without making changes." >&2
        exit 1
    fi
    if ! command -v python3 >/dev/null 2>&1; then
        echo "ERROR: python3 is required for installation manifest and button tools." >&2
        exit 1
    fi
}

dell5323_check_hardware() {
    local sys_vendor prod_name
    sys_vendor="$(cat /sys/class/dmi/id/sys_vendor 2>/dev/null || echo unknown)"
    prod_name="$(cat /sys/class/dmi/id/product_name 2>/dev/null || echo unknown)"
    echo "Detected hardware: ${sys_vendor} / ${prod_name}"
    if [[ "$prod_name" != *"5323"* && "${FORCE_INSTALL:-0}" != "1" ]]; then
        echo "ERROR: Hardware guard triggered — this installer targets Dell Inspiron 13z 5323 only." >&2
        echo "       Set FORCE_INSTALL=1 only if intentionally testing on another machine." >&2
        exit 1
    fi
}

dell5323_check_deps() {
    local req_csv="$1"
    local opt_csv="${2:-}"
    local missing=()
    local cmd

    IFS=',' read -ra req_arr <<< "$req_csv"
    for cmd in "${req_arr[@]}"; do
        [ -z "$cmd" ] && continue
        if ! command -v "$cmd" >/dev/null 2>&1; then
            missing+=("$cmd")
        fi
    done
    if [ "${#missing[@]}" -gt 0 ]; then
        echo "ERROR: Missing required command(s): ${missing[*]}" >&2
        exit 1
    fi

    if [ -n "$opt_csv" ]; then
        IFS=',' read -ra opt_arr <<< "$opt_csv"
        for cmd in "${opt_arr[@]}"; do
            [ -z "$cmd" ] && continue
            if ! command -v "$cmd" >/dev/null 2>&1; then
                echo "[INFO] Optional tool not found: $cmd (fallback will be used)"
            fi
        done
    fi
}

dell5323_manifest() {
    python3 "$DELL5323_MANIFEST_HELPER" "$@"
}

dell5323_install_file() {
    local comp="$1" mode="$2" src="$3" dst="$4"
    dell5323_manifest record-file "$comp" "$dst" 0
    install -D -m "$mode" "$src" "$dst"
}

dell5323_install_managed_block() {
    local comp="$1" dst="$2" begin_marker="$3" end_marker="$4" src="$5"
    dell5323_manifest record-file "$comp" "$dst" 1
    mkdir -p "$(dirname "$dst")"
    if [ -f "$dst" ]; then
        awk -v b="$begin_marker" -v e="$end_marker" '
            $0 == b { skip=1; next }
            $0 == e { skip=0; next }
            !skip { print }
        ' "$dst" > "${dst}.dell5323.tmp"
        mv "${dst}.dell5323.tmp" "$dst"
    else
        : > "$dst"
    fi
    {
        printf '%s\n' "$begin_marker"
        cat "$src"
        printf '%s\n' "$end_marker"
    } >> "$dst"
    chmod 0644 "$dst"
}

dell5323_user_bus_available() {
    local user="$1"
    [ -n "$user" ] || return 1
    local uid
    uid="$(id -u "$user" 2>/dev/null || true)"
    [ -n "$uid" ] && [ -S "/run/user/$uid/bus" ]
}

dell5323_run_as_user() {
    local user="$1"
    shift
    local uid
    uid="$(id -u "$user")"
    sudo -u "$user" \
        XDG_RUNTIME_DIR="/run/user/$uid" \
        DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$uid/bus" \
        "$@"
}

dell5323_user_home() {
    local user="$1"
    getent passwd "$user" 2>/dev/null | cut -d: -f6
}

# Detect the active desktop environment for <user> (or installed DE fallback).
# Prints one of: gnome, cinnamon, mate, kde, xfce, lxqt, generic.
# Respects optional DELL5323_DE override (e.g. DELL5323_DE=kde).
dell5323_detect_de() {
    local user="${1:-}"
    local override="${DELL5323_DE:-}"
    if [ -n "$override" ]; then
        case "${override,,}" in
            gnome|ubuntu|pop|budgie) echo "gnome"; return 0 ;;
            cinnamon|x-cinnamon)     echo "cinnamon"; return 0 ;;
            mate)                    echo "mate"; return 0 ;;
            kde|plasma)              echo "kde"; return 0 ;;
            xfce|xfce4)              echo "xfce"; return 0 ;;
            lxqt)                    echo "lxqt"; return 0 ;;
            generic|none)            echo "generic"; return 0 ;;
        esac
    fi

    local raw=""
    if [ -n "$user" ] && dell5323_user_bus_available "$user"; then
        raw="$(dell5323_run_as_user "$user" systemctl --user show-environment 2>/dev/null | grep -E '^(XDG_CURRENT_DESKTOP|DESKTOP_SESSION)=' | cut -d= -f2- | tr '\n' ':' || true)"
    fi
    raw="${raw}:${XDG_CURRENT_DESKTOP:-}:${DESKTOP_SESSION:-}"
    local lower="${raw,,}"

    # Match Cinnamon, MATE, KDE, XFCE, LXQt BEFORE GNOME because Cinnamon/MATE
    # often carry GNOME compatibility schemas or GTK dependencies.
    case "$lower" in
        *cinnamon*)           echo "cinnamon"; return 0 ;;
        *mate*)               echo "mate"; return 0 ;;
        *kde*|*plasma*)       echo "kde"; return 0 ;;
        *xfce*)               echo "xfce"; return 0 ;;
        *lxqt*)               echo "lxqt"; return 0 ;;
        *gnome*|*budgie*|*ubuntu*|*pop*) echo "gnome"; return 0 ;;
    esac

    # Fallback when run from TTY/SSH without XDG_CURRENT_DESKTOP: probe installed DEs
    if command -v cinnamon-session >/dev/null 2>&1 || command -v cinnamon >/dev/null 2>&1; then
        echo "cinnamon"; return 0
    fi
    if command -v mate-session >/dev/null 2>&1; then
        echo "mate"; return 0
    fi
    if command -v plasmashell >/dev/null 2>&1 || command -v kwriteconfig6 >/dev/null 2>&1 || command -v kwriteconfig5 >/dev/null 2>&1; then
        echo "kde"; return 0
    fi
    if command -v xfce4-session >/dev/null 2>&1 || command -v xfconf-query >/dev/null 2>&1; then
        echo "xfce"; return 0
    fi
    if command -v lxqt-session >/dev/null 2>&1; then
        echo "lxqt"; return 0
    fi
    if command -v gnome-shell >/dev/null 2>&1; then
        echo "gnome"; return 0
    fi
    echo "generic"
}

dell5323_gsetting_schema_exists() {
    local user="$1" schema="$2"
    dell5323_user_bus_available "$user" || return 1
    command -v gsettings >/dev/null 2>&1 || return 1
    dell5323_run_as_user "$user" gsettings list-schemas 2>/dev/null | grep -qxF "$schema"
}

dell5323_gsetting_has_key() {
    local user="$1" schema="$2" key="$3"
    dell5323_user_bus_available "$user" || return 1
    command -v gsettings >/dev/null 2>&1 || return 1
    dell5323_run_as_user "$user" gsettings list-keys "$schema" 2>/dev/null | grep -qxF "$key"
}

dell5323_set_gsetting() {
    local comp="$1" user="$2" schema="$3" key="$4" value="$5"
    if ! dell5323_gsetting_has_key "$user" "$schema" "$key"; then
        return 0
    fi
    local orig
    orig="$(dell5323_run_as_user "$user" gsettings get "$schema" "$key" 2>/dev/null || true)"
    if [ -n "$orig" ]; then
        dell5323_manifest record-gsetting "$comp" "$user" "$schema" "$key" "$orig"
    fi
    dell5323_run_as_user "$user" gsettings set "$schema" "$key" "$value" || true
}

# Register Button 3 (KEY_PROG3 / XF86Launch3) shortcut natively for the detected DE
# and record it in the manifest for exact rollback.
dell5323_register_button3_shortcut() {
    local comp="$1" user="$2" de="$3" name="$4" cmd="$5"

    case "$de" in
        gnome)
            if ! dell5323_gsetting_schema_exists "$user" "org.gnome.settings-daemon.plugins.media-keys"; then
                echo "[WARN] GNOME media-keys schema unavailable; skipping GNOME shortcut registration."
                return 0
            fi
            local slot="/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/dell5323-button3/"
            dell5323_manifest record-desktop-keybinding "$comp" "$user" "gnome" "$slot"
            dell5323_run_as_user "$user" python3 - "$slot" "$name" "$cmd" "Launch3" <<'PYEOF'
import ast, subprocess, sys
slot, name, cmd, binding = sys.argv[1:5]
BASE = "org.gnome.settings-daemon.plugins.media-keys"
SCHEMA = f"{BASE}.custom-keybinding:{slot}"

cur = subprocess.check_output(["gsettings", "get", BASE, "custom-keybindings"], text=True).strip()
if cur.startswith("@as "):
    cur = cur[4:].strip()
try:
    slots = list(ast.literal_eval(cur)) if cur else []
except Exception:
    slots = []

if slot not in slots:
    slots.append(slot)
    val = "[" + ", ".join(repr(s) for s in slots) + "]"
    subprocess.run(["gsettings", "set", BASE, "custom-keybindings", val], check=False)

subprocess.run(["gsettings", "set", SCHEMA, "name", name], check=False)
subprocess.run(["gsettings", "set", SCHEMA, "command", cmd], check=False)
subprocess.run(["gsettings", "set", SCHEMA, "binding", binding], check=False)
PYEOF
            echo "[OK] Registered GNOME shortcut (Launch3 -> $cmd)"
            ;;

        cinnamon)
            if ! dell5323_gsetting_schema_exists "$user" "org.cinnamon.desktop.keybindings"; then
                echo "[WARN] Cinnamon keybindings schema unavailable; skipping Cinnamon shortcut registration."
                return 0
            fi
            local slot_id="dell5323-button3"
            dell5323_manifest record-desktop-keybinding "$comp" "$user" "cinnamon" "$slot_id"
            dell5323_run_as_user "$user" python3 - "$slot_id" "$name" "$cmd" <<'PYEOF'
import ast, subprocess, sys
slot_id, name, cmd = sys.argv[1:4]
BASE = "org.cinnamon.desktop.keybindings"
SCHEMA = f"{BASE}.custom-keybinding:/org/cinnamon/desktop/keybindings/custom-keybindings/{slot_id}/"

cur = subprocess.check_output(["gsettings", "get", BASE, "custom-list"], text=True).strip()
if cur.startswith("@as "):
    cur = cur[4:].strip()
try:
    slots = list(ast.literal_eval(cur)) if cur else []
except Exception:
    slots = []

if slot_id not in slots:
    slots.append(slot_id)
    val = "[" + ", ".join(repr(s) for s in slots) + "]"
    subprocess.run(["gsettings", "set", BASE, "custom-list", val], check=False)

subprocess.run(["gsettings", "set", SCHEMA, "name", name], check=False)
subprocess.run(["gsettings", "set", SCHEMA, "command", cmd], check=False)
subprocess.run(["gsettings", "set", SCHEMA, "binding", "['XF86Launch3']"], check=False)
PYEOF
            echo "[OK] Registered Cinnamon shortcut (XF86Launch3 -> $cmd)"
            ;;

        mate)
            if ! dell5323_user_bus_available "$user"; then
                echo "[WARN] User D-Bus unavailable; skipping MATE shortcut registration."
                return 0
            fi
            local path="/org/mate/desktop/keybindings/dell5323-button3/"
            dell5323_manifest record-desktop-keybinding "$comp" "$user" "mate" "$path"
            if command -v gsettings >/dev/null 2>&1 && dell5323_run_as_user "$user" gsettings list-relocatable-schemas 2>/dev/null | grep -qxF "org.mate.control-center.keybinding"; then
                local schema="org.mate.control-center.keybinding:${path}"
                dell5323_run_as_user "$user" gsettings set "$schema" name "$name" || true
                dell5323_run_as_user "$user" gsettings set "$schema" action "$cmd" || true
                dell5323_run_as_user "$user" gsettings set "$schema" binding "XF86Launch3" || true
                echo "[OK] Registered MATE shortcut via gsettings (XF86Launch3 -> $cmd)"
            elif command -v dconf >/dev/null 2>&1; then
                dell5323_run_as_user "$user" dconf write "${path}name" "'$name'" || true
                dell5323_run_as_user "$user" dconf write "${path}action" "'$cmd'" || true
                dell5323_run_as_user "$user" dconf write "${path}binding" "'XF86Launch3'" || true
                echo "[OK] Registered MATE shortcut via dconf (XF86Launch3 -> $cmd)"
            else
                echo "[WARN] Neither MATE gsettings schema nor dconf available; bind XF86Launch3 -> $cmd in MATE Keyboard Shortcuts."
            fi
            ;;

        kde)
            local uhome
            uhome="$(dell5323_user_home "$user")"
            [ -n "$uhome" ] || return 0
            local desktop_id="dell5323-button3.desktop"
            local desktop_file="${uhome}/.local/share/applications/${desktop_id}"
            dell5323_manifest record-desktop-keybinding "$comp" "$user" "kde" "$desktop_id"

            # Create hidden .desktop entry owned by $user for KDE kglobalaccel service shortcut
            sudo -u "$user" mkdir -p "${uhome}/.local/share/applications" "${uhome}/.config"
            sudo -u "$user" python3 - "$desktop_file" "$name" "$cmd" <<'PYEOF'
import os, sys
path, name, cmd = sys.argv[1:4]
content = (
    "[Desktop Entry]\n"
    "Type=Application\n"
    f"Name={name}\n"
    f"Exec={cmd}\n"
    "Icon=preferences-system\n"
    "NoDisplay=true\n"
    "StartupNotify=false\n"
)
with open(path, "w", encoding="utf-8") as f:
    f.write(content)
os.chmod(path, 0o644)
PYEOF

            # Qt qxkbcommon maps XKB_KEY_XF86Launch3 -> Qt::Key_Launch5 ("Launch (5)")
            local kde_val="Launch (5),none,${name}"
            local kwrite=""
            if command -v kwriteconfig6 >/dev/null 2>&1; then
                kwrite="kwriteconfig6"
            elif command -v kwriteconfig5 >/dev/null 2>&1; then
                kwrite="kwriteconfig5"
            fi

            if [ -n "$kwrite" ]; then
                sudo -u "$user" "$kwrite" --file kglobalshortcutsrc --group "services" --group "$desktop_id" --key "_launch" "$kde_val" || true
            else
                sudo -u "$user" python3 - "${uhome}/.config/kglobalshortcutsrc" "$desktop_id" "$kde_val" <<'PYEOF'
import os, sys
rc_path, desktop_id, kde_val = sys.argv[1:4]
header = f"[services][{desktop_id}]"
lines = []
if os.path.isfile(rc_path):
    with open(rc_path, "r", encoding="utf-8", errors="ignore") as f:
        lines = f.read().splitlines()
out = []
in_sec = False
wrote = False
for line in lines:
    s = line.strip()
    if s.startswith("[") and s.endswith("]"):
        if in_sec and not wrote:
            out.append(f"_launch={kde_val}")
            wrote = True
        in_sec = (s == header)
        out.append(line)
        continue
    if in_sec and line.startswith("_launch="):
        out.append(f"_launch={kde_val}")
        wrote = True
        continue
    out.append(line)
if not wrote:
    if not in_sec:
        if out and out[-1] != "":
            out.append("")
        out.append(header)
    out.append(f"_launch={kde_val}")
with open(rc_path, "w", encoding="utf-8") as f:
    f.write("\n".join(out) + "\n")
PYEOF
            fi

            # Refresh KDE Plasma global shortcut cache if user session bus is active
            if dell5323_user_bus_available "$user"; then
                if command -v kbuildsycoca6 >/dev/null 2>&1; then
                    dell5323_run_as_user "$user" kbuildsycoca6 >/dev/null 2>&1 || true
                elif command -v kbuildsycoca5 >/dev/null 2>&1; then
                    dell5323_run_as_user "$user" kbuildsycoca5 >/dev/null 2>&1 || true
                fi
                dell5323_run_as_user "$user" systemctl --user restart plasma-kglobalaccel.service 2>/dev/null || true
            fi
            echo "[OK] Registered KDE Plasma shortcut (Launch (5) / XF86Launch3 -> $cmd)"
            ;;

        xfce)
            if ! dell5323_user_bus_available "$user" || ! command -v xfconf-query >/dev/null 2>&1; then
                echo "[WARN] xfconf-query or user bus unavailable; bind XF86Launch3 -> $cmd in XFCE Keyboard Settings."
                return 0
            fi
            local prop="/commands/custom/XF86Launch3"
            local orig=""
            orig="$(dell5323_run_as_user "$user" xfconf-query -c xfce4-keyboard-shortcuts -p "$prop" 2>/dev/null || true)"
            dell5323_manifest record-desktop-keybinding "$comp" "$user" "xfce" "$prop" "$orig"
            dell5323_run_as_user "$user" xfconf-query -c xfce4-keyboard-shortcuts -p "$prop" --create -t string -s "$cmd" || true
            echo "[OK] Registered XFCE shortcut (XF86Launch3 -> $cmd)"
            ;;

        lxqt)
            local uhome
            uhome="$(dell5323_user_home "$user")"
            [ -n "$uhome" ] || return 0
            local section="XF86Launch3.dell5323"
            local conf="${uhome}/.config/lxqt/globalkeyshortcuts.conf"
            dell5323_manifest record-desktop-keybinding "$comp" "$user" "lxqt" "$section"
            sudo -u "$user" mkdir -p "${uhome}/.config/lxqt"
            sudo -u "$user" python3 - "$conf" "$section" "$name" "$cmd" <<'PYEOF'
import os, sys
conf_path, section, name, cmd = sys.argv[1:5]
header = f"[{section}]"
lines = []
if os.path.isfile(conf_path):
    with open(conf_path, "r", encoding="utf-8", errors="ignore") as f:
        lines = f.read().splitlines()
out = []
skip = False
for line in lines:
    s = line.strip()
    if s.startswith("[") and s.endswith("]"):
        skip = (s == header)
    if not skip:
        out.append(line)
if out and out[-1] != "":
    out.append("")
out.extend([
    header,
    f"Comment={name}",
    "Enabled=true",
    f"Exec={cmd}",
])
with open(conf_path, "w", encoding="utf-8") as f:
    f.write("\n".join(out) + "\n")
PYEOF
            echo "[OK] Registered LXQt shortcut (XF86Launch3 -> $cmd; log out/in to reload lxqt-globalkeysd)"
            ;;

        *)
            echo "[INFO] Generic/custom WM detected (DE='$de'): bind key 'XF86Launch3' -> '$cmd' in your WM config."
            ;;
    esac
}

dell5323_remove_desktop_keybinding() {
    local user="$1" de="$2" target="$3" orig="${4:-}"

    case "$de" in
        gnome)
            if dell5323_user_bus_available "$user" && command -v gsettings >/dev/null 2>&1; then
                dell5323_run_as_user "$user" python3 - "$target" <<'PYINNER'
import ast, subprocess, sys
slot = sys.argv[1]
BASE = "org.gnome.settings-daemon.plugins.media-keys"
SCHEMA = f"{BASE}.custom-keybinding:{slot}"
try:
    cur = subprocess.check_output(["gsettings", "get", BASE, "custom-keybindings"], text=True, stderr=subprocess.DEVNULL).strip()
except Exception:
    sys.exit(0)
if cur.startswith("@as "):
    cur = cur[4:].strip()
try:
    slots = list(ast.literal_eval(cur)) if cur else []
except Exception:
    slots = []
if slot in slots:
    new_slots = [s for s in slots if s != slot]
    val = "@as []" if not new_slots else "[" + ", ".join(repr(s) for s in new_slots) + "]"
    subprocess.run(["gsettings", "set", BASE, "custom-keybindings", val], check=False)
subprocess.run(["gsettings", "reset-recursively", SCHEMA], check=False)
PYINNER
                echo "[OK] Removed GNOME custom keybinding: $target ($user)"
            fi
            ;;

        cinnamon)
            if dell5323_user_bus_available "$user" && command -v gsettings >/dev/null 2>&1; then
                dell5323_run_as_user "$user" python3 - "$target" <<'PYINNER'
import ast, subprocess, sys
slot_id = sys.argv[1]
BASE = "org.cinnamon.desktop.keybindings"
SCHEMA = f"{BASE}.custom-keybinding:/org/cinnamon/desktop/keybindings/custom-keybindings/{slot_id}/"
try:
    cur = subprocess.check_output(["gsettings", "get", BASE, "custom-list"], text=True, stderr=subprocess.DEVNULL).strip()
except Exception:
    sys.exit(0)
if cur.startswith("@as "):
    cur = cur[4:].strip()
try:
    slots = list(ast.literal_eval(cur)) if cur else []
except Exception:
    slots = []
if slot_id in slots:
    new_slots = [s for s in slots if s != slot_id]
    val = "@as []" if not new_slots else "[" + ", ".join(repr(s) for s in new_slots) + "]"
    subprocess.run(["gsettings", "set", BASE, "custom-list", val], check=False)
subprocess.run(["gsettings", "reset-recursively", SCHEMA], check=False)
PYINNER
                echo "[OK] Removed Cinnamon custom keybinding: $target ($user)"
            fi
            ;;

        mate)
            if dell5323_user_bus_available "$user"; then
                if command -v gsettings >/dev/null 2>&1 && dell5323_run_as_user "$user" gsettings list-relocatable-schemas 2>/dev/null | grep -qxF "org.mate.control-center.keybinding"; then
                    dell5323_run_as_user "$user" gsettings reset-recursively "org.mate.control-center.keybinding:${target}" 2>/dev/null || true
                fi
                if command -v dconf >/dev/null 2>&1; then
                    dell5323_run_as_user "$user" dconf reset -f "$target" 2>/dev/null || true
                fi
                echo "[OK] Removed MATE custom keybinding: $target ($user)"
            fi
            ;;

        kde)
            local uhome
            uhome="$(dell5323_user_home "$user")"
            if [ -n "$uhome" ]; then
                rm -f "${uhome}/.local/share/applications/${target}"
                if command -v kwriteconfig6 >/dev/null 2>&1; then
                    sudo -u "$user" kwriteconfig6 --file kglobalshortcutsrc --group "services" --group "$target" --key "_launch" --delete 2>/dev/null || true
                elif command -v kwriteconfig5 >/dev/null 2>&1; then
                    sudo -u "$user" kwriteconfig5 --file kglobalshortcutsrc --group "services" --group "$target" --key "_launch" --delete 2>/dev/null || true
                fi
                sudo -u "$user" python3 - "${uhome}/.config/kglobalshortcutsrc" "$target" <<'PYINNER'
import os, sys
rc_path, desktop_id = sys.argv[1:3]
if not os.path.isfile(rc_path):
    sys.exit(0)
header = f"[services][{desktop_id}]"
with open(rc_path, "r", encoding="utf-8", errors="ignore") as f:
    lines = f.read().splitlines()
out = []
skip = False
for line in lines:
    s = line.strip()
    if s.startswith("[") and s.endswith("]"):
        skip = (s == header)
    if not skip:
        out.append(line)
with open(rc_path, "w", encoding="utf-8") as f:
    f.write("\n".join(out) + ("\n" if out else ""))
PYINNER
                if dell5323_user_bus_available "$user"; then
                    dell5323_run_as_user "$user" systemctl --user restart plasma-kglobalaccel.service 2>/dev/null || true
                fi
                echo "[OK] Removed KDE Plasma custom keybinding: $target ($user)"
            fi
            ;;

        xfce)
            if dell5323_user_bus_available "$user" && command -v xfconf-query >/dev/null 2>&1; then
                if [ -n "$orig" ]; then
                    dell5323_run_as_user "$user" xfconf-query -c xfce4-keyboard-shortcuts -p "$target" --create -t string -s "$orig" 2>/dev/null || true
                    echo "[OK] Restored XFCE shortcut $target -> $orig ($user)"
                else
                    dell5323_run_as_user "$user" xfconf-query -c xfce4-keyboard-shortcuts -p "$target" --reset 2>/dev/null || true
                    echo "[OK] Removed XFCE custom keybinding: $target ($user)"
                fi
            fi
            ;;

        lxqt)
            local uhome
            uhome="$(dell5323_user_home "$user")"
            if [ -n "$uhome" ] && [ -f "${uhome}/.config/lxqt/globalkeyshortcuts.conf" ]; then
                sudo -u "$user" python3 - "${uhome}/.config/lxqt/globalkeyshortcuts.conf" "$target" <<'PYINNER'
import os, sys
conf_path, section = sys.argv[1:3]
header = f"[{section}]"
with open(conf_path, "r", encoding="utf-8", errors="ignore") as f:
    lines = f.read().splitlines()
out = []
skip = False
for line in lines:
    s = line.strip()
    if s.startswith("[") and s.endswith("]"):
        skip = (s == header)
    if not skip:
        out.append(line)
with open(conf_path, "w", encoding="utf-8") as f:
    f.write("\n".join(out) + ("\n" if out else ""))
PYINNER
                echo "[OK] Removed LXQt custom keybinding: $target ($user)"
            fi
            ;;
    esac
}

dell5323_add_user_group() {
    local comp="$1" user="$2" group="$3"
    if [ -z "$user" ] || ! getent group "$group" >/dev/null 2>&1; then
        return 0
    fi
    local was_member=0
    if id -nG "$user" 2>/dev/null | tr ' ' '\n' | grep -qx "$group"; then
        was_member=1
    fi
    dell5323_manifest record-group "$comp" "$user" "$group" "$was_member"
    if [ "$was_member" -eq 0 ]; then
        usermod -aG "$group" "$user"
        echo "[OK] Added $user to group '$group' (recorded in manifest for exact rollback)"
    fi
}

dell5323_enable_user_service() {
    local comp="$1" user="$2" unit="$3"
    if ! dell5323_user_bus_available "$user"; then
        return 0
    fi
    dell5323_manifest record-service "$comp" "$user" "$unit"
    dell5323_run_as_user "$user" systemctl --user daemon-reload || true
    dell5323_run_as_user "$user" systemctl --user reenable "$unit" 2>/dev/null || dell5323_run_as_user "$user" systemctl --user enable "$unit" || true
    dell5323_run_as_user "$user" systemctl --user restart "$unit" || true
}

dell5323_rollback_component() {
    local comp="$1"
    local plan_json
    plan_json="$(dell5323_manifest plan-rollback "$comp")"

    # 1. Disable & stop user services no longer needed by any remaining component
    python3 - "$plan_json" <<'PYEOF' | while IFS='|' read -r user unit; do
import json, sys
p = json.loads(sys.argv[1])
for s in p.get("services_to_disable", []):
    print(f"{s['user']}|{s['unit']}")
PYEOF
        [ -z "$user" ] && continue
        if dell5323_user_bus_available "$user"; then
            dell5323_run_as_user "$user" systemctl --user disable --now "$unit" 2>/dev/null || true
            echo "[OK] Disabled & stopped user service: $unit ($user)"
        fi
    done

    # 2a. Remove legacy GNOME custom keybindings (from earlier manifests)
    python3 - "$plan_json" <<'PYEOF' | while IFS='|' read -r user slot; do
import json, sys
p = json.loads(sys.argv[1])
for k in p.get("keybindings_to_remove", []):
    print(f"{k['user']}|{k['slot']}")
PYEOF
        [ -z "$user" ] && continue
        dell5323_remove_desktop_keybinding "$user" "gnome" "$slot"
    done

    # 2b. Remove cross-DE custom keybindings registered by this component
    python3 - "$plan_json" <<'PYEOF' | while IFS='|' read -r user de target orig; do
import json, sys
p = json.loads(sys.argv[1])
for k in p.get("desktop_keybindings_to_remove", []):
    print(f"{k['user']}|{k['de']}|{k['target']}|{k.get('orig_value', '')}")
PYEOF
        [ -z "$user" ] && continue
        dell5323_remove_desktop_keybinding "$user" "$de" "$target" "$orig"
    done

    # 3. Restore original gsettings values (GNOME, Cinnamon, MATE)
    python3 - "$plan_json" <<'PYEOF' | while IFS='|' read -r user schema key orig; do
import json, sys
p = json.loads(sys.argv[1])
for g in p.get("gsettings_to_restore", []):
    print(f"{g['user']}|{g['schema']}|{g['key']}|{g['orig_value']}")
PYEOF
        [ -z "$user" ] && continue
        if dell5323_gsetting_has_key "$user" "$schema" "$key"; then
            dell5323_run_as_user "$user" gsettings set "$schema" "$key" "$orig" 2>/dev/null || true
            echo "[OK] Restored gsetting $schema $key -> $orig ($user)"
        fi
    done

    # 4. Revert group memberships ONLY if user was NOT previously a member
    python3 - "$plan_json" <<'PYEOF' | while IFS='|' read -r user group; do
import json, sys
p = json.loads(sys.argv[1])
for g in p.get("groups_to_remove", []):
    print(f"{g['user']}|{g['group']}")
PYEOF
        [ -z "$user" ] && continue
        if command -v gpasswd >/dev/null 2>&1; then
            gpasswd -d "$user" "$group" >/dev/null 2>&1 || true
            echo "[OK] Removed $user from group '$group' (was added by installer)"
        fi
    done

    # 5. Restore original files or delete newly created files & update manifest
    dell5323_manifest restore-files "$comp"
}
