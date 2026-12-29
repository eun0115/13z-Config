#!/usr/bin/env bash
# Interactive diagnostic logger for Dell Inspiron 13z 5323 Button 2 (MaxxAudio)
# + WhatsQuickSet + Waves MaxxAudio 4 Rust popup app.
# Run as your normal desktop user (NOT sudo):
#   bash scripts/debug-button2.sh
set -uo pipefail

OUT="button2-debug-$(date +%Y%m%d-%H%M%S).txt"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

if [ "$(id -u)" -eq 0 ]; then
    echo "[WARN] Please run this script as your normal desktop user (without sudo) so" >&2
    echo "       systemd --user, PipeWire, and your Wayland/X11 session can be inspected." >&2
fi

section() {
    printf '\n================================================================\n'
    printf '=== %s ===\n' "$1"
    printf '================================================================\n'
}

{
    echo "Dell Inspiron 13z 5323 — Button 2 (MaxxAudio) Diagnostic Log"
    echo "Date   : $(date -Is)"
    echo "Kernel : $(uname -a)"
    echo "User   : $(id)"

    section "1. Session & systemd --user Environment"
    grep -E '^(PRETTY_NAME|VERSION_ID|ID)=' /etc/os-release 2>/dev/null || true
    echo "XDG_SESSION_TYPE=${XDG_SESSION_TYPE:-<unset>}"
    echo "XDG_CURRENT_DESKTOP=${XDG_CURRENT_DESKTOP:-<unset>}"
    echo "DISPLAY=${DISPLAY:-<unset>}"
    echo "WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-<unset>}"
    echo "XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-<unset>}"
    echo "DBUS_SESSION_BUS_ADDRESS=${DBUS_SESSION_BUS_ADDRESS:-<unset>}"
    echo "PATH=${PATH:-<unset>}"
    echo "--- systemctl --user show-environment (filtered) ---"
    systemctl --user show-environment 2>&1 \
        | grep -E '^(DISPLAY|WAYLAND_DISPLAY|DBUS_SESSION_BUS_ADDRESS|XDG_RUNTIME_DIR|XDG_SESSION_TYPE|XDG_CURRENT_DESKTOP|PATH)=' \
        || echo "(could not query systemctl --user show-environment)"

    section "2. QuickSet Configs & Installed Binaries"
    for cfg in /etc/dell5323-buttons.conf "${XDG_CONFIG_HOME:-$HOME/.config}/dell5323-buttons.conf"; do
        echo "--- $cfg ---"
        if [ -e "$cfg" ]; then
            ls -la "$cfg"
            cat "$cfg" 2>&1 || true
        else
            echo "(missing)"
        fi
    done

    echo "--- /usr/local/bin/dell5323-* ---"
    ls -la /usr/local/bin/dell5323-* 2>&1 || true

    echo "--- dell5323-maxxaudio-app version & linked libs ---"
    if [ -x /usr/local/bin/dell5323-maxxaudio-app ]; then
        /usr/local/bin/dell5323-maxxaudio-app --version 2>&1 || true
        echo "Missing shared libraries (if any):"
        ldd /usr/local/bin/dell5323-maxxaudio-app 2>&1 | grep -i "not found" || echo "  (none)"
    else
        echo "/usr/local/bin/dell5323-maxxaudio-app NOT FOUND or not executable"
    fi

    section "3. Systemd User Services & Recent Logs"
    for svc in dell5323-buttons.service dell5323-maxxaudio.service dell5323-osd.service; do
        echo "--- $svc ---"
        systemctl --user --no-pager -l status "$svc" 2>&1 || true
        echo "--- recent journal ($svc) ---"
        journalctl --user --no-pager -u "$svc" -n 30 2>&1 || true
    done

    section "4. Kernel WMI / Input Devices & Journal Permissions"
    echo "--- Loaded Dell/WMI/Quickstart modules ---"
    lsmod 2>&1 | grep -iE 'dell|wmi|quickstart|atkbd' || true
    echo "--- Matching input devices ---"
    for d in /sys/class/input/event*/device; do
        [ -d "$d" ] || continue
        ev="$(basename "$(dirname "$d")")"
        name="$(cat "$d/name" 2>/dev/null || true)"
        phys="$(cat "$d/phys" 2>/dev/null || true)"
        real="$(readlink -f "$d" 2>/dev/null || true)"
        if [[ "$name" == *Quickstart* || "$name" == *Dell* || "$name" == *WMI* || "$real" == *PNP0C32* || "$real" == *9DBB5994* ]]; then
            echo "/dev/input/$ev : name='$name' phys='$phys' sysfs='$real'"
            ls -la "/dev/input/$ev" 2>&1 || true
            getfacl -p "/dev/input/$ev" 2>/dev/null | grep -E '^(user:|group:)' || true
        fi
    done
    echo "--- Can current user read kernel journal (journalctl -k)? ---"
    if journalctl -k -n 5 --no-pager >"$TMP_DIR/kmsg_check.txt" 2>&1; then
        echo "YES (exit 0). Last 5 kernel lines:"
        cat "$TMP_DIR/kmsg_check.txt"
        echo "--- Previous dell_wmi / 0xe02a lines this boot ---"
        journalctl -k -b --no-pager 2>&1 | grep -iE 'dell_wmi|0xe02a|0xe02b|quickstart' | tail -n 20 || echo "  (none found this boot)"
    else
        echo "NO (failed to read kernel journal):"
        cat "$TMP_DIR/kmsg_check.txt"
    fi

    section "5. PipeWire & dell5323-audio-mode State"
    if command -v dell5323-audio-mode >/dev/null 2>&1; then
        dell5323-audio-mode status 2>&1 || true
    else
        echo "dell5323-audio-mode not in PATH"
    fi
    echo "--- Saved state files ---"
    ls -la "${XDG_CONFIG_HOME:-$HOME/.config}/dell5323-maxxaudio/" 2>&1 || true
    for sf in current_mode preamp_db; do
        f="${XDG_CONFIG_HOME:-$HOME/.config}/dell5323-maxxaudio/$sf"
        [ -r "$f" ] && echo "$sf = $(cat "$f")"
    done
    if [ -n "${XDG_RUNTIME_DIR:-}" ] && [ -r "$XDG_RUNTIME_DIR/dell5323-maxxaudio.ctrl_id" ]; then
        cid="$(cat "$XDG_RUNTIME_DIR/dell5323-maxxaudio.ctrl_id")"
        echo "Cached ctrl_id = $cid"
        timeout 2 pw-cli info "$cid" 2>&1 | head -n 20 || true
    fi
    if command -v wpctl >/dev/null 2>&1; then
        echo "--- wpctl status (Audio section) ---"
        wpctl status 2>&1 | sed -n '/^Audio/,/^Video/p' || true
    fi
} > "$OUT"

echo ""
echo "========================================================================"
echo "LIVE CAPTURE: Press physical Button 2 (MaxxAudio) 2-3 times RIGHT NOW!"
echo "Capturing kernel WMI + QuickSet daemon events for 10 seconds..."
echo "========================================================================"

journalctl -k -n 0 -f -o short-precise >"$TMP_DIR/live_kernel.log" 2>&1 &
KPID=$!
journalctl --user -u dell5323-buttons.service -n 0 -f -o short-precise >"$TMP_DIR/live_daemon.log" 2>&1 &
DPID=$!

for sec in $(seq 10 -1 1); do
    printf '\r  Listening... %2d s remaining (press Button 2 now) ' "$sec"
    sleep 1
done
printf '\r  Capture complete!                                  \n'

kill "$KPID" "$DPID" 2>/dev/null || true
wait "$KPID" "$DPID" 2>/dev/null || true

{
    section "6. Live 10s Capture During Button 2 Presses"
    echo "--- Running dell5323-maxxaudio-app processes after press ---"
    pgrep -af dell5323 2>&1 || echo "(none)"

    echo "--- Live kernel journal (filtered for dell/wmi/key/input/atkbd/acpi) ---"
    if [ -s "$TMP_DIR/live_kernel.log" ]; then
        grep -iE 'dell|wmi|0xe02|quickstart|atkbd|input|key|acpi|error|denied' "$TMP_DIR/live_kernel.log" \
            || { echo "(no matching lines; raw tail:)"; tail -n 20 "$TMP_DIR/live_kernel.log"; }
    else
        echo "(0 bytes captured from kernel journal!)"
    fi

    echo "--- Live dell5323-buttons.service journal ---"
    if [ -s "$TMP_DIR/live_daemon.log" ]; then
        cat "$TMP_DIR/live_daemon.log"
    else
        echo "(0 bytes captured from dell5323-buttons.service!)"
    fi

    section "7. Direct Launch Test of dell5323-maxxaudio-app --toggle"
    if [ -x /usr/local/bin/dell5323-maxxaudio-app ]; then
        echo "Launching /usr/local/bin/dell5323-maxxaudio-app --toggle for 2s..."
        /usr/local/bin/dell5323-maxxaudio-app --toggle >"$TMP_DIR/app_out.log" 2>&1 &
        APID=$!
        sleep 2
        if kill -0 "$APID" 2>/dev/null; then
            echo "App stayed alive (PID=$APID); sending second --toggle to close..."
            /usr/local/bin/dell5323-maxxaudio-app --toggle >>"$TMP_DIR/app_out.log" 2>&1 || true
            sleep 0.6
            if kill -0 "$APID" 2>/dev/null; then
                echo "App still alive after second --toggle; killing test PID=$APID"
                kill "$APID" 2>/dev/null || true
            else
                echo "Second --toggle cleanly closed the app."
            fi
        else
            wait "$APID"
            echo "App exited early with code: $?"
        fi
        echo "--- App stdout/stderr ---"
        if [ -s "$TMP_DIR/app_out.log" ]; then
            cat "$TMP_DIR/app_out.log"
        else
            echo "(no output)"
        fi
    else
        echo "Skipping direct launch test: /usr/local/bin/dell5323-maxxaudio-app missing."
    fi

    section "8. Direct CLI Test: dell5323-audio-mode set music -> restore"
    if command -v dell5323-audio-mode >/dev/null 2>&1; then
        ORIG_MODE="$(dell5323-audio-mode get 2>/dev/null | awk '{print $1}' || echo maxxsense)"
        echo "Original mode: $ORIG_MODE"
        echo "Running: dell5323-audio-mode set music"
        DELL5323_QUIET=1 dell5323-audio-mode set music 2>&1; echo "exit=$?"
        echo "Running: dell5323-audio-mode set $ORIG_MODE"
        DELL5323_QUIET=1 dell5323-audio-mode set "$ORIG_MODE" 2>&1; echo "exit=$?"
    fi
} >> "$OUT"

echo ""
echo "Saved diagnostic log to: $OUT"
echo "Share the contents of $OUT so we can diagnose and fix Button 2."
