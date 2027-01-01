"""Global shortcuts using each desktop's own settings."""
import os, re
from pathlib import Path
from gi.repository import Gio, GLib

ACTIONS = [("record", "Start / stop recording", "<Alt>F9"),
           ("pause", "Pause / resume recording", "<Alt>F7"),
           ("replay", "Start / stop replay buffer", "<Alt><Shift>F10"),
           ("save", "Save clip (replay buffer)", "<Alt>F10"),
           ("show", "Show the window", "<Alt>F8")]
EXE = str(Path.home() / ".local/bin/sanos-clip")
DESKTOP = os.environ.get("XDG_CURRENT_DESKTOP", "").lower()


def backend():
    """(list schema, list key, item schema, path prefix) for Cinnamon or GNOME."""
    if "cinnamon" in DESKTOP:
        base = "org.cinnamon.desktop.keybindings"
        return (base, "custom-list", base + ".custom-keybinding",
                "/org/cinnamon/desktop/keybindings/custom-keybindings/")
    if "gnome" in DESKTOP:
        base = "org.gnome.settings-daemon.plugins.media-keys"
        return (base, "custom-keybindings", base + ".custom-keybinding",
                "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/")


def entries():
    """The custom shortcut list, and ours as {action: (list name, settings)}."""
    schema, key, item, prefix = backend()
    parent, ours = Gio.Settings.new(schema), {}
    for name in parent.get_strv(key):
        path = name if name.startswith("/") else f"{prefix}{name}/"
        entry = Gio.Settings.new_with_path(item, path)
        command = entry.get_string("command")
        if command.startswith(EXE + " "):
            ours[command.split()[-1]] = (name, entry)
    return parent, ours


def setup():
    if not backend():
        return  # KDE reads the shortcuts from the .desktop file
    schema, key, item, prefix = backend()
    parent, ours = entries()
    names = parent.get_strv(key)
    number = 0
    for ident, label, binding in ACTIONS:
        if ident in ours:
            continue  # keep the user's own key
        while any(n.rstrip("/").endswith(f"custom{number}") for n in names):
            number += 1
        name = f"custom{number}"
        if "gnome" in DESKTOP:
            name = f"{prefix}{name}/"
        entry = Gio.Settings.new_with_path(item, name if name.startswith("/") else f"{prefix}{name}/")
        entry.set_string("name", f"Sanos: {label}")
        entry.set_string("command", f"{EXE} {ident}")
        if "cinnamon" in DESKTOP:
            entry.set_strv("binding", [binding])
        else:
            entry.set_string("binding", binding)
        names.append(name)
    parent.set_strv(key, names)
    Gio.Settings.sync()


def remove():
    if not backend():
        return
    key = backend()[1]
    parent, ours = entries()
    gone = []
    for name, entry in ours.values():
        gone.append(name)
        for field in ("name", "command", "binding"):
            entry.reset(field)
    parent.set_strv(key, [n for n in parent.get_strv(key) if n not in gone])
    Gio.Settings.sync()


def current():
    """{action: key text} as the desktop has it now."""
    if backend():
        found = {}
        for ident, (_, entry) in entries()[1].items():
            value = entry.get_value("binding").unpack()
            text = ", ".join(value) if isinstance(value, list) else value
            if text:
                found[ident] = text.replace("<", "").replace(">", "+")
        return found
    if "kde" not in DESKTOP:
        return {}
    # KDE only stores keys that differ from the defaults.
    found = {i: k.replace("<", "").replace(">", "+") for i, _, k in ACTIONS}
    try:
        text = (Path(GLib.get_user_config_dir()) / "kglobalshortcutsrc").read_text()
    except OSError:
        return found
    section = re.search(r"\[services\]\[io\.github\.sanos\.ClipThat\.desktop\]\n([^\[]*)", text)
    for line in (section.group(1).splitlines() if section else []):
        ident, _, value = line.partition("=")
        if value:
            found[ident] = value.split(",")[0].replace("\\t", ", ")
    return found


def settings_command():
    if "kde" in DESKTOP:
        return ["systemsettings", "kcm_keys"]
    if "cinnamon" in DESKTOP:
        return ["cinnamon-settings", "keyboard"]
    if "gnome" in DESKTOP:
        return ["gnome-control-center", "keyboard"]


def hint():
    if "kde" in DESKTOP:
        return ("In System Settings > Shortcuts, look for Sanos, clip that. If it is missing,"
                " use Add New > Application.")
    if backend():
        return "Edit these under Custom Shortcuts in your keyboard settings."
    return "Copy a command and bind it in your desktop or compositor settings."
