#!/usr/bin/env python3
"""Sanos, clip that. A GTK4 front end for gpu-screen-recorder."""
import json, os, signal, subprocess, sys, threading, time
from pathlib import Path

import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gio, GLib, Gtk

from shortcuts import ACTIONS, Shortcuts

APP_ID = "io.github.sanos.ClipThat"
NAME = "Sanos, clip that."

GSR = "gpu-screen-recorder"
CONF = Path(GLib.get_user_config_dir()) / "sanos-clip"
CACHE = Path(GLib.get_user_cache_dir()) / "sanos-clip"


def query(flag):
    """Return (id, label) pairs from a gpu-screen-recorder list command."""
    try:
        out = subprocess.run([GSR, flag], capture_output=True, text=True, timeout=10).stdout
    except (OSError, subprocess.TimeoutExpired):
        return []
    return [(l.split("|")[0], l.replace("|", "  ")) for l in out.splitlines() if l.strip()]


class App(Gtk.Application):
    def __init__(self):
        super().__init__(application_id=APP_ID,
                         flags=Gio.ApplicationFlags.HANDLES_COMMAND_LINE)
        self.procs = {}   # "record" / "replay" -> Popen
        self.win = self.keys_win = self.shortcuts = None
        try:
            self.cfg = json.loads((CONF / "config.json").read_text())
        except (OSError, ValueError):
            self.cfg = {}

    # Global hotkeys: the compositor runs "gsr-clip <cmd>", which lands here.
    def do_command_line(self, line):
        args = line.get_arguments()[1:]
        first = self.win is None
        if first:
            self.build()
        if args:
            self.run_action(args[0])
        if first or not args:
            self.win.present()
        return 0

    def build(self):
        self.win = Gtk.ApplicationWindow(application=self, title=NAME, icon_name=APP_ID,
                                         default_width=460)
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8)
        for side in ("top", "bottom", "start", "end"):
            getattr(box, f"set_margin_{side}")(16)
        self.win.set_child(box)
        grid = Gtk.Grid(row_spacing=8, column_spacing=12)
        box.append(grid)
        self.getters = {}

        def row(label, widget):
            n = len(self.getters)
            grid.attach(Gtk.Label(label=label, xalign=0), 0, n, 1, 1)
            widget.set_hexpand(True)
            grid.attach(widget, 1, n, 1, 1)

        def choice(key, label, items):
            w = Gtk.DropDown.new_from_strings([text for _, text in items])
            ids = [i for i, _ in items]
            if self.cfg.get(key) in ids:
                w.set_selected(ids.index(self.cfg[key]))
            row(label, w)
            self.getters[key] = lambda: ids[w.get_selected()]

        def number(key, label, lo, hi, default):
            w = Gtk.SpinButton.new_with_range(lo, hi, 1)
            w.set_value(self.cfg.get(key, default))
            row(label, w)
            self.getters[key] = w.get_value_as_int

        def same(*values):
            return [(v, v) for v in values]

        sources = [s for s in query("--list-capture-options")
                   if s[0] not in ("window", "focused", "region")
                   and not s[0].startswith("/dev/")]
        audio = [("", "None")] + query("--list-audio-devices")
        choice("source", "Capture", sources or [("portal", "portal")])
        choice("desktop", "Desktop audio",
               [("default_output", "Default output")] + audio)
        choice("mic", "Microphone", audio)
        number("fps", "FPS", 1, 500, 60)
        choice("quality", "Quality", same("very_high", "ultra", "high", "medium"))
        choice("codec", "Video codec", same("auto", "h264", "hevc", "av1"))
        choice("container", "Container", same("mp4", "mkv"))
        number("seconds", "Clip length (s)", 2, 3600, 60)
        videos = GLib.get_user_special_dir(GLib.UserDirectory.DIRECTORY_VIDEOS)
        folder = Gtk.Entry(text=self.cfg.get("folder", videos or str(Path.home() / "Videos")))
        row("Save to", folder)
        self.getters["folder"] = folder.get_text

        def button(text, callback):
            b = Gtk.Button(label=text)
            b.connect("clicked", lambda *_: callback())
            box.append(b)
            return b

        self.buttons = {
            "record": button("Start recording", lambda: self.toggle("record")),
            "replay": button("Start replay buffer", lambda: self.toggle("replay")),
        }
        self.save_button = button("Save clip", self.save_clip)
        self.pause_button = button("Pause / resume recording", self.pause)
        button("Keybindings", self.show_keys)
        self.status = Gtk.Label(label="Ready", wrap=True, selectable=True,
                                max_width_chars=50)
        box.append(self.status)
        self.win.connect("close-request", self.on_close)
        self.refresh()
        self.shortcuts = Shortcuts(APP_ID, self.run_action, self.fill_keys)

    def run_action(self, name):
        actions = {"record": lambda: self.toggle("record"),
                   "replay": lambda: self.toggle("replay"),
                   "save": self.save_clip, "pause": self.pause,
                   "show": self.win.present}
        if name in actions:
            actions[name]()

    def show_keys(self):
        self.keys_win = Gtk.Window(title="Keybindings", transient_for=self.win,
                                   default_width=560)
        self.fill_keys()
        self.keys_win.present()

    def fill_keys(self):
        if not self.keys_win:
            return
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10)
        for side in ("top", "bottom", "start", "end"):
            getattr(box, f"set_margin_{side}")(16)
        grid = Gtk.Grid(row_spacing=8, column_spacing=14)
        box.append(grid)
        exe = str(Path.home() / ".local/bin/sanos-clip")
        for row, (ident, label, _) in enumerate(ACTIONS):
            key = self.shortcuts.keys.get(ident) or "Not set"
            copy = Gtk.Button(label="Copy command")
            copy.connect("clicked", lambda b, c=f"{exe} {ident}": b.get_clipboard().set(c))
            grid.attach(Gtk.Label(label=label, xalign=0, hexpand=True), 0, row, 1, 1)
            grid.attach(Gtk.Label(label=key, xalign=0), 1, row, 1, 1)
            grid.attach(copy, 2, row, 1, 1)
        change = Gtk.Button(label="Change keys…")
        change.connect("clicked", lambda *_: self.configure_keys())
        box.append(change)
        note = self.shortcuts.error or "Keys are managed by your desktop."
        box.append(Gtk.Label(wrap=True, max_width_chars=60, label=note +
                   " If a key shows Not set, assign it in system settings, or bind"
                   " the copied command as a custom shortcut."))
        self.keys_win.set_child(box)

    def configure_keys(self):
        if not self.shortcuts.configure():
            try:
                subprocess.Popen(["systemsettings", "kcm_keys"])
            except OSError:
                self.say("Open your desktop's keyboard settings to change keys")

    def refresh(self):
        for mode, name in (("record", "recording"), ("replay", "replay buffer")):
            verb = "Stop" if mode in self.procs else "Start"
            self.buttons[mode].set_label(f"{verb} {name}")
        self.save_button.set_sensitive("replay" in self.procs)
        self.pause_button.set_sensitive("record" in self.procs)

    def say(self, text, notify=False):
        self.status.set_text(text)
        if notify:
            note = Gio.Notification.new(NAME)
            note.set_body(text)
            self.send_notification(None, note)

    def toggle(self, mode):
        if mode in self.procs:
            self.procs[mode].send_signal(signal.SIGINT)
            self.say("Stopping…")
            return
        c = {key: get() for key, get in self.getters.items()}
        folder = Path(c["folder"]).expanduser()
        try:
            folder.mkdir(parents=True, exist_ok=True)
            CONF.mkdir(parents=True, exist_ok=True)
            CACHE.mkdir(parents=True, exist_ok=True)
            (CONF / "config.json").write_text(json.dumps(c))
        except OSError as e:
            return self.say(str(e), True)
        cmd = [GSR, "-w", c["source"], "-f", str(c["fps"]), "-q", c["quality"],
               "-k", c["codec"], "-c", c["container"]]
        tracks = "|".join(a for a in (c["desktop"], c["mic"]) if a)
        if tracks:
            cmd += ["-a", tracks]
        if c["source"] == "portal":
            cmd += ["-restore-portal-session", "yes",
                    "-portal-session-token-filepath", str(CONF / f"token-{mode}")]
        if mode == "replay":
            cmd += ["-r", str(c["seconds"]), "-o", str(folder)]
        else:
            name = time.strftime("Video_%Y-%m-%d_%H-%M-%S.") + c["container"]
            cmd += ["-o", str(folder / name)]
        log = CACHE / f"{mode}.log"
        try:
            with open(log, "w") as err:
                proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=err, text=True)
        except OSError as e:
            return self.say(f"Could not start {GSR}: {e}", True)
        self.procs[mode] = proc
        threading.Thread(target=self.watch, args=(mode, proc, log), daemon=True).start()
        self.refresh()
        self.say(f"{mode.title()} started", True)

    def watch(self, mode, proc, log):
        for line in proc.stdout:   # gpu-screen-recorder prints each saved path
            if line.startswith("/"):
                GLib.idle_add(self.say, f"Saved {line.strip()}", True)
        GLib.idle_add(self.finished, mode, proc.wait(), log)

    def finished(self, mode, code, log):
        self.procs.pop(mode, None)
        self.refresh()
        if code:
            tail = "\n".join(log.read_text(errors="replace").splitlines()[-4:])
            self.say(f"{mode.title()} failed (code {code}):\n{tail}", True)
        else:
            self.status.set_text(self.status.get_text().replace("Stopping…", "Stopped"))

    def save_clip(self):
        if "replay" not in self.procs:
            return self.say("Start the replay buffer first", True)
        self.procs["replay"].send_signal(signal.SIGUSR1)

    def pause(self):
        if "record" in self.procs:
            self.procs["record"].send_signal(signal.SIGUSR2)
            self.say("Pause toggled", True)

    def on_close(self, *_):
        # Let gpu-screen-recorder finish writing files before exiting.
        for proc in list(self.procs.values()):
            proc.send_signal(signal.SIGINT)
            try:
                proc.wait(timeout=15)
            except subprocess.TimeoutExpired:
                proc.kill()
        return False


if __name__ == "__main__":
    GLib.set_prgname(APP_ID)
    GLib.set_application_name(NAME)
    sys.exit(App().run(sys.argv))
