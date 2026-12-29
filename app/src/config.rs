use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

pub const APP_ID: &str = "io.github.eun0115.WhatsWavesMaxx";
pub const APP_TITLE: &str = "MaxxAudio 4";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

pub const PREAMP_MIN_DB: f64 = -12.0;
pub const PREAMP_MAX_DB: f64 = 6.0;
pub const SERVICE_NAME: &str = "dell5323-maxxaudio.service";
pub const QUICKSET_SYSTEM_CONFIG: &str = "/etc/dell5323-buttons.conf";
pub const QUICKSET_APP_ACTION: &str = "/usr/local/bin/dell5323-maxxaudio-app --toggle";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AudioProfile {
    pub key: &'static str,
    pub name: &'static str,
    pub shortcut: &'static str,
    pub is_bypass: bool,
}

pub const PROFILES: &[AudioProfile] = &[
    AudioProfile {
        key: "maxxsense",
        name: "MaxxSense",
        shortcut: "1",
        is_bypass: false,
    },
    AudioProfile {
        key: "music",
        name: "Music",
        shortcut: "2",
        is_bypass: false,
    },
    AudioProfile {
        key: "movies",
        name: "Movies",
        shortcut: "3",
        is_bypass: false,
    },
    AudioProfile {
        key: "voice",
        name: "Voice",
        shortcut: "4",
        is_bypass: false,
    },
    AudioProfile {
        key: "gaming",
        name: "Gaming",
        shortcut: "5",
        is_bypass: false,
    },
    AudioProfile {
        key: "off",
        name: "Off",
        shortcut: "6",
        is_bypass: true,
    },
];

pub fn profile_by_key(key: &str) -> Option<&'static AudioProfile> {
    PROFILES.iter().find(|p| p.key == key)
}

pub fn is_valid_mode(key: &str) -> bool {
    profile_by_key(key).is_some()
}

pub fn next_mode(current: &str) -> &'static str {
    let idx = PROFILES.iter().position(|p| p.key == current).unwrap_or(0);
    PROFILES[(idx + 1) % PROFILES.len()].key
}

pub fn clamp_preamp_db(value: f64) -> f64 {
    let clamped = value.clamp(PREAMP_MIN_DB, PREAMP_MAX_DB);
    (clamped * 100.0).round() / 100.0
}

pub fn format_db(val: f64) -> String {
    if val.abs() < 0.005 {
        "0.0 dB".to_string()
    } else {
        format!("{:+.1} dB", val)
    }
}

pub fn xdg_config_home() -> PathBuf {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg);
        }
    }
    if let Ok(home) = env::var("HOME") {
        if !home.trim().is_empty() {
            return PathBuf::from(home).join(".config");
        }
    }
    PathBuf::from(".config")
}

pub fn app_config_dir() -> PathBuf {
    xdg_config_home().join("dell5323-maxxaudio")
}

pub fn quickset_user_config() -> PathBuf {
    xdg_config_home().join("dell5323-buttons.conf")
}

pub fn read_saved_mode() -> String {
    let path = app_config_dir().join("current_mode");
    if let Ok(contents) = fs::read_to_string(path) {
        if let Some(first) = contents.lines().next() {
            let trimmed = first.trim().to_ascii_lowercase();
            if is_valid_mode(&trimmed) {
                return trimmed;
            }
        }
    }
    "maxxsense".to_string()
}

pub fn read_saved_preamp() -> f64 {
    let path = app_config_dir().join("preamp_db");
    if let Ok(contents) = fs::read_to_string(path) {
        if let Some(first) = contents.lines().next() {
            if let Ok(val) = first.trim().parse::<f64>() {
                return clamp_preamp_db(val);
            }
        }
    }
    0.0
}

pub fn state_mtime_signature() -> (u64, u64) {
    let dir = app_config_dir();
    let mtime = |p: PathBuf| -> u64 {
        fs::metadata(p)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() * 1_000_000_000 + u64::from(d.subsec_nanos()))
            .unwrap_or(0)
    };
    (mtime(dir.join("current_mode")), mtime(dir.join("preamp_db")))
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path)
        .map(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
        .unwrap_or(false)
}

pub fn find_in_path(binary: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(binary);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

pub fn find_cli_binary() -> Option<PathBuf> {
    if let Ok(env_bin) = env::var("DELL5323_AUDIO_MODE_BIN") {
        let p = PathBuf::from(env_bin);
        if is_executable(&p) {
            return Some(p);
        }
    }

    let std_path = PathBuf::from("/usr/local/bin/dell5323-audio-mode");
    if is_executable(&std_path) {
        return Some(std_path);
    }

    if let Some(found) = find_in_path("dell5323-audio-mode") {
        return Some(found);
    }

    // Fallback when running directly from a repo checkout (app/target/release/...)
    if let Ok(exe) = env::current_exe() {
        for ancestor in exe.ancestors().skip(1).take(5) {
            let repo_cli = ancestor.join("src").join("dell5323-audio-mode");
            if is_executable(&repo_cli) {
                return Some(repo_cli);
            }
            let sibling_cli = ancestor.join("dell5323-audio-mode");
            if is_executable(&sibling_cli) {
                return Some(sibling_cli);
            }
        }
    }

    None
}

#[derive(Clone, Debug)]
pub struct DspStatus {
    pub mode: String,
    pub preamp_db: f64,
    pub ctrl_id: String,
    pub sink_id: String,
    pub pipewire_ok: bool,
    pub error: String,
}

impl DspStatus {
    pub fn initial(mode: String, preamp_db: f64) -> Self {
        Self {
            mode,
            preamp_db,
            ctrl_id: String::new(),
            sink_id: String::new(),
            pipewire_ok: false,
            error: String::new(),
        }
    }
}

pub fn parse_status_output(text: &str, fallback_mode: &str, fallback_preamp: f64) -> DspStatus {
    let mut st = DspStatus::initial(fallback_mode.to_string(), fallback_preamp);
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with("Mode") {
            if let Some((_, rhs)) = line.split_once(':') {
                if let Some(tok) = rhs.split_whitespace().next() {
                    let mode = tok.to_ascii_lowercase();
                    if is_valid_mode(&mode) {
                        st.mode = mode;
                    }
                }
            }
        } else if line.starts_with("DSP Preamp") {
            if let Some((_, rhs)) = line.split_once(':') {
                if let Some(tok) = rhs.split_whitespace().next() {
                    if let Ok(val) = tok.parse::<f64>() {
                        st.preamp_db = clamp_preamp_db(val);
                    }
                }
            }
        } else if let Some(val) = line.strip_prefix("CTRL_ID=") {
            st.ctrl_id = val.trim().to_string();
        } else if let Some(val) = line.strip_prefix("SINK_ID=") {
            st.sink_id = val.trim().to_string();
        } else if line.contains("PipeWire query failed") {
            st.error = line.to_string();
        }
    }
    st.pipewire_ok = !st.ctrl_id.is_empty() && !st.sink_id.is_empty();
    st
}

pub fn resolve_quickset_app_command() -> String {
    let installed = Path::new("/usr/local/bin/dell5323-maxxaudio-app");
    if is_executable(installed) {
        return QUICKSET_APP_ACTION.to_string();
    }
    if let Ok(exe) = env::current_exe() {
        if let Ok(canon) = fs::canonicalize(&exe) {
            return format!("{} --toggle", canon.display());
        }
        return format!("{} --toggle", exe.display());
    }
    QUICKSET_APP_ACTION.to_string()
}

fn read_buttons_ini(path: &Path, out: &mut BTreeMap<String, String>) {
    let Ok(text) = fs::read_to_string(path) else {
        return;
    };
    let mut in_buttons = false;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            let section = &line[1..line.len() - 1];
            in_buttons = section.trim().eq_ignore_ascii_case("buttons");
            continue;
        }
        if in_buttons {
            if let Some((k, v)) = line.split_once('=') {
                let key = k.trim().to_ascii_uppercase();
                let val = v.replace(['\r', '\n'], "").trim().to_string();
                if !key.is_empty() {
                    out.insert(key, val);
                }
            }
        }
    }
}

fn write_buttons_ini(path: &Path, header: &str, entries: &BTreeMap<String, String>) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut out = String::new();
    out.push_str(header);
    out.push_str("[buttons]\n");
    for (k, v) in entries {
        out.push_str(&format!("{} = {}\n", k, v));
    }
    fs::write(path, out)
}

pub fn bind_quickset_button2(action: Option<&str>) -> std::io::Result<(PathBuf, String)> {
    let user_cfg = quickset_user_config();
    let target = action
        .map(str::to_string)
        .unwrap_or_else(resolve_quickset_app_command);

    let mut entries = BTreeMap::new();
    entries.insert("KEY_CONFIG".to_string(), "open-button3-config".to_string());
    entries.insert("KEY_PROG1".to_string(), "open-button3-config".to_string());
    entries.insert("KEY_PROG2".to_string(), target.clone());
    entries.insert("KEY_PROG3".to_string(), "toggle-mic-mute".to_string());
    entries.insert("KEY_PROG4".to_string(), "toggle-mic-mute".to_string());

    read_buttons_ini(Path::new(QUICKSET_SYSTEM_CONFIG), &mut entries);
    read_buttons_ini(&user_cfg, &mut entries);
    entries.insert("KEY_PROG2".to_string(), target.clone());

    let header = concat!(
        "# Dell Inspiron 13z 5323 Dedicated Physical Buttons User Config\n",
        "# Button 2 (KEY_PROG2) bound to Waves MaxxAudio 4 popup app\n\n"
    );
    write_buttons_ini(&user_cfg, header, &entries)?;
    Ok((user_cfg, target))
}

pub fn unbind_quickset_button2() -> std::io::Result<bool> {
    let user_cfg = quickset_user_config();
    if !user_cfg.is_file() {
        return Ok(false);
    }
    let mut entries = BTreeMap::new();
    read_buttons_ini(&user_cfg, &mut entries);
    let Some(cur) = entries.get("KEY_PROG2") else {
        return Ok(false);
    };
    if !cur.contains("dell5323-maxxaudio-app") {
        return Ok(false);
    }
    entries.insert("KEY_PROG2".to_string(), "cycle-maxxaudio".to_string());
    let header = "# Dell Inspiron 13z 5323 Dedicated Physical Buttons User Config\n\n";
    write_buttons_ini(&user_cfg, header, &entries)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preamp_clamping_and_format() {
        assert_eq!(clamp_preamp_db(10.0), 6.0);
        assert_eq!(clamp_preamp_db(-20.0), -12.0);
        assert_eq!(clamp_preamp_db(1.5), 1.5);
        assert_eq!(format_db(0.0), "0.0 dB");
        assert_eq!(format_db(1.5), "+1.5 dB");
        assert_eq!(format_db(-2.5), "-2.5 dB");
    }

    #[test]
    fn mode_cycling_wraps() {
        assert_eq!(next_mode("maxxsense"), "music");
        assert_eq!(next_mode("gaming"), "off");
        assert_eq!(next_mode("off"), "maxxsense");
    }

    #[test]
    fn parses_status_output() {
        let sample = "\
Mode           : music (Music)
DSP Preamp     : -1.50 dB (file: /home/u/.config/dell5323-maxxaudio/preamp_db)
Cached Ctrl ID : 58
CTRL_ID=58
SINK_ID=58
";
        let st = parse_status_output(sample, "maxxsense", 0.0);
        assert_eq!(st.mode, "music");
        assert_eq!(st.preamp_db, -1.5);
        assert_eq!(st.ctrl_id, "58");
        assert_eq!(st.sink_id, "58");
        assert!(st.pipewire_ok);
    }

    #[test]
    fn quickset_bind_unbind_preserves_other_keys() {
        let dir = env::temp_dir().join(format!("maxx_rs_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let prev_xdg = env::var_os("XDG_CONFIG_HOME");
        env::set_var("XDG_CONFIG_HOME", &dir);

        let conf = dir.join("dell5323-buttons.conf");
        fs::write(
            &conf,
            "[buttons]\nKEY_PROG1 = open-button3-config\nKEY_PROG2 = cycle-maxxaudio\nKEY_PROG3 = firefox\n",
        )
        .unwrap();

        let (written, target) = bind_quickset_button2(Some(QUICKSET_APP_ACTION)).unwrap();
        assert_eq!(written, conf);
        assert_eq!(target, QUICKSET_APP_ACTION);

        let mut map = BTreeMap::new();
        read_buttons_ini(&conf, &mut map);
        assert_eq!(map.get("KEY_PROG2").map(String::as_str), Some(QUICKSET_APP_ACTION));
        assert_eq!(map.get("KEY_PROG3").map(String::as_str), Some("firefox"));

        assert!(unbind_quickset_button2().unwrap());
        let mut map2 = BTreeMap::new();
        read_buttons_ini(&conf, &mut map2);
        assert_eq!(map2.get("KEY_PROG2").map(String::as_str), Some("cycle-maxxaudio"));
        assert_eq!(map2.get("KEY_PROG3").map(String::as_str), Some("firefox"));

        if let Some(v) = prev_xdg {
            env::set_var("XDG_CONFIG_HOME", v);
        } else {
            env::remove_var("XDG_CONFIG_HOME");
        }
        let _ = fs::remove_dir_all(&dir);
    }
}
