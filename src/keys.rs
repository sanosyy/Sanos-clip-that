//! Global shortcuts using each desktop's own settings.
use std::{env, fs, process::Command};

pub const ACTIONS: [(&str, &str, &str); 5] = [
    ("record", "Start / stop recording", "<Alt>F9"),
    ("pause", "Pause / resume recording", "<Alt>F7"),
    ("replay", "Start / stop replay buffer", "<Alt><Shift>F10"),
    ("save", "Save clip (replay buffer)", "<Alt>F10"),
    ("show", "Show the window", "<Alt>F8")];

pub fn exe() -> String { crate::home().join(".local/bin/sanos-clip").display().to_string() }
fn desktop() -> String { env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase() }

/// (list schema, list key, path prefix) for Cinnamon or GNOME.
fn backend() -> Option<(&'static str, &'static str, &'static str)> {
    let d = desktop();
    if d.contains("cinnamon") {
        Some(("org.cinnamon.desktop.keybindings", "custom-list",
              "/org/cinnamon/desktop/keybindings/custom-keybindings/"))
    } else if d.contains("gnome") {
        Some(("org.gnome.settings-daemon.plugins.media-keys", "custom-keybindings",
              "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/"))
    } else { None }
}

fn gsettings(args: &[&str]) -> Option<String> {
    let o = Command::new("gsettings").args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}
fn quoted(s: &str) -> Vec<String> { s.split('\'').skip(1).step_by(2).map(String::from).collect() }

fn item(schema: &str, prefix: &str, name: &str) -> String {
    let path = if name.starts_with('/') { name.into() } else { format!("{prefix}{name}/") };
    format!("{schema}.custom-keybinding:{path}")
}

/// All list names, and ours as (action, list name).
fn entries() -> Option<(Vec<String>, Vec<(String, String)>)> {
    let (schema, key, prefix) = backend()?;
    let names = quoted(&gsettings(&["get", schema, key])?);
    let start = format!("{} ", exe());
    let ours = names.iter().filter_map(|n| {
        let command = quoted(&gsettings(&["get", &item(schema, prefix, n), "command"])?).pop()?;
        Some((command.strip_prefix(&start)?.to_string(), n.clone()))
    }).collect();
    Some((names, ours))
}

fn set_list(names: &[String]) {
    let Some((schema, key, _)) = backend() else { return };
    let list: Vec<String> = names.iter().map(|n| format!("'{n}'")).collect();
    let value = if list.is_empty() { "@as []".into() } else { format!("[{}]", list.join(", ")) };
    gsettings(&["set", schema, key, &value]);
}

pub fn setup() {
    let (Some((schema, _, prefix)), Some((mut names, ours))) = (backend(), entries()) else { return };
    let mut number = 0;
    for (ident, label, binding) in ACTIONS {
        if ours.iter().any(|(i, _)| i == ident) { continue; } // keep the user's own key
        while names.iter().any(|n| n.trim_end_matches('/').ends_with(&format!("custom{number}"))) { number += 1; }
        let mut name = format!("custom{number}");
        if desktop().contains("gnome") { name = format!("{prefix}{name}/"); }
        let path = item(schema, prefix, &name);
        gsettings(&["set", &path, "name", &format!("{:?}", format!("Sanos: {label}"))]);
        gsettings(&["set", &path, "command", &format!("{:?}", format!("{} {ident}", exe()))]);
        let value = if desktop().contains("cinnamon") { format!("['{binding}']") } else { format!("'{binding}'") };
        gsettings(&["set", &path, "binding", &value]);
        names.push(name);
    }
    set_list(&names);
}

pub fn remove() {
    let (Some((schema, _, prefix)), Some((mut names, ours))) = (backend(), entries()) else { return };
    for (_, name) in ours {
        gsettings(&["reset-recursively", &item(schema, prefix, &name)]);
        names.retain(|n| *n != name);
    }
    set_list(&names);
}

fn pretty(k: &str) -> String { k.replace('<', "").replace('>', "+") }

/// (action, key text) as the desktop has it now.
pub fn current() -> Vec<(String, String)> {
    if let (Some((schema, _, prefix)), Some((_, ours))) = (backend(), entries()) {
        return ours.into_iter().filter_map(|(i, n)| {
            let keys = quoted(&gsettings(&["get", &item(schema, prefix, &n), "binding"])?);
            (!keys.is_empty()).then(|| (i, pretty(&keys.join(", "))))
        }).collect();
    }
    if !desktop().contains("kde") { return vec![]; }
    // KDE only stores keys that differ from the defaults.
    let mut found: Vec<(String, String)> = ACTIONS.iter().map(|a| (a.0.into(), pretty(a.2))).collect();
    let file = crate::config_dir().with_file_name("kglobalshortcutsrc");
    let text = fs::read_to_string(file).unwrap_or_default();
    let header = format!("[services][{}.desktop]", crate::APP_ID);
    for line in text.lines().skip_while(|l| *l != header).skip(1).take_while(|l| !l.starts_with('[')) {
        if let (Some((ident, value)), found) = (line.split_once('='), &mut found) {
            if let Some(f) = found.iter_mut().find(|f| f.0 == ident) {
                f.1 = value.split(',').next().unwrap_or("").replace("\\t", ", ");
            }
        }
    }
    found
}

pub fn settings_command() -> Option<[&'static str; 2]> {
    let d = desktop();
    if d.contains("kde") { Some(["systemsettings", "kcm_keys"]) }
    else if d.contains("cinnamon") { Some(["cinnamon-settings", "keyboard"]) }
    else if d.contains("gnome") { Some(["gnome-control-center", "keyboard"]) }
    else { None }
}

pub fn hint() -> &'static str {
    if desktop().contains("kde") {
        "In System Settings > Shortcuts, look for Sanos, clip that. If it is missing, use Add New > Application."
    } else if backend().is_some() {
        "Edit these under Custom Shortcuts in your keyboard settings."
    } else {
        "Copy a command and bind it in your desktop or compositor settings."
    }
}
