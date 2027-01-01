pub mod keys;
use serde_json::{json, Value};
use std::{env, fs, io::*, os::unix::net::UnixStream, os::unix::process::CommandExt};
use std::{path::PathBuf, process::*, thread, time::Duration};

pub const APP_ID: &str = "io.github.sanos.ClipThat";
pub const NAME: &str = "Sanos, clip that.";
pub const GSR: &str = "gpu-screen-recorder";

pub fn home() -> PathBuf { env::var_os("HOME").map(Into::into).unwrap_or_else(|| "/".into()) }
fn xdg(var: &str, fallback: &str) -> PathBuf {
    env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(fallback))
}
pub fn config_dir() -> PathBuf { xdg("XDG_CONFIG_HOME", ".config").join("sanos-clip") }
pub fn cache_dir() -> PathBuf { xdg("XDG_CACHE_HOME", ".cache").join("sanos-clip") }
pub fn runtime_dir() -> PathBuf { env::var_os("XDG_RUNTIME_DIR").map(Into::into).unwrap_or_else(cache_dir) }
pub fn socket() -> PathBuf { runtime_dir().join("sanos-clip.sock") }

fn videos() -> String {
    let h = home().display().to_string();
    let dirs = fs::read_to_string(xdg("XDG_CONFIG_HOME", ".config").join("user-dirs.dirs")).unwrap_or_default();
    dirs.lines().find_map(|l| l.strip_prefix("XDG_VIDEOS_DIR="))
        .map(|v| v.trim_matches('"').replace("$HOME", &h))
        .unwrap_or(h + "/Videos")
}

/// (id, label) pairs from a gpu-screen-recorder list command.
pub fn query(flag: &str) -> Vec<(String, String)> {
    let Ok(out) = Command::new(GSR).arg(flag).stderr(Stdio::null()).output() else { return vec![] };
    String::from_utf8_lossy(&out.stdout).lines().filter(|l| !l.trim().is_empty())
        .map(|l| (l.split('|').next().unwrap_or(l).into(), l.replace('|', "  "))).collect()
}

pub fn sources() -> Vec<(String, String)> {
    let mut s = query("--list-capture-options");
    s.retain(|(i, _)| !["window", "focused", "region"].contains(&i.as_str()) && !i.starts_with("/dev/"));
    if s.is_empty() { s.push(("portal".into(), "portal".into())); }
    s
}

/// Saved settings, with defaults for anything missing.
pub fn load_config() -> Value {
    let mut c = json!({"desktop": "default_output", "mic": "", "fps": 60, "quality": "very_high",
        "codec": "auto", "container": "mp4", "seconds": 60, "folder": videos(), "storage": "ram"});
    let saved: Value = fs::read_to_string(config_dir().join("config.json")).ok()
        .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    if let Some(s) = saved.as_object() {
        c.as_object_mut().unwrap().extend(s.clone());
    }
    if c["source"].is_null() { c["source"] = sources()[0].0.clone().into(); }
    c
}

pub fn save_config(c: &Value) -> Result<()> {
    fs::create_dir_all(config_dir())?;
    let tmp = config_dir().join("config.tmp");
    fs::write(&tmp, c.to_string())?;
    fs::rename(tmp, config_dir().join("config.json"))
}

pub fn sibling(name: &str) -> PathBuf {
    env::current_exe().and_then(fs::canonicalize).map(|p| p.with_file_name(name)).unwrap_or_else(|_| name.into())
}

/// Send a command to the background process: (recording, replaying, message).
/// With `start`, launches it first if it is not running.
pub fn send(cmd: &str, start: bool) -> Option<(bool, bool, String)> {
    for attempt in 0..150 {
        if let Ok(mut s) = UnixStream::connect(socket()) {
            let _ = s.set_read_timeout(Some(Duration::from_secs(20)));
            let mut r = String::new();
            if writeln!(s, "{cmd}").is_ok() && s.read_to_string(&mut r).is_ok() && r.len() >= 2 {
                return Some((&r[0..1] == "1", &r[1..2] == "1", r[2..].trim().into()));
            }
        }
        if !start { return None; }
        if attempt % 25 == 0 {
            if let Ok(mut child) = Command::new(sibling("sanos-clip")).arg("daemon").current_dir(home())
                .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).spawn() {
                thread::spawn(move || child.wait());
            }
        }
        thread::sleep(Duration::from_millis(20));
    }
    None
}
