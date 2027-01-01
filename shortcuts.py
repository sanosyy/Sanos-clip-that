"""Global hotkeys through the XDG GlobalShortcuts portal (works on Wayland)."""
from gi.repository import Gio, GLib

BUS = "org.freedesktop.portal.Desktop"
PATH = "/org/freedesktop/portal/desktop"
IFACE = "org.freedesktop.portal.GlobalShortcuts"

# id, description, suggested key
ACTIONS = [("record", "Start / stop recording", "ALT+F9"),
           ("pause", "Pause / resume recording", "ALT+F7"),
           ("replay", "Start / stop replay buffer", "ALT+SHIFT+F10"),
           ("save", "Save clip (replay buffer)", "ALT+F10"),
           ("show", "Show the window", "ALT+F8")]


class Shortcuts:
    def __init__(self, app_id, activated, changed):
        self.keys, self.error, self.session, self.count = {}, None, None, 0
        self.changed = changed
        try:
            # Private connection, so Register is its first portal call.
            address = Gio.dbus_address_get_for_bus_sync(Gio.BusType.SESSION)
            self.bus = Gio.DBusConnection.new_for_address_sync(
                address, Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT
                | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
            try:
                self.call("org.freedesktop.host.portal.Registry", "Register",
                          GLib.Variant("(sa{sv})", (app_id, {})))
            except GLib.Error:
                pass  # older portals have no registry
            self.signal(IFACE, "Activated", PATH,
                        lambda p: activated(p[1]) if p[0] == self.session else None)
            self.signal(IFACE, "ShortcutsChanged", PATH, lambda p: self.store(p[1]))
            self.request("CreateSession", "(a{sv})", (), self.created,
                         {"session_handle_token": GLib.Variant("s", "sanos")})
        except GLib.Error as e:
            self.fail(e.message)

    def call(self, iface, method, args):
        return self.bus.call_sync(BUS, PATH, iface, method, args, None,
                                  Gio.DBusCallFlags.NONE, 5000, None)

    def signal(self, iface, name, path, callback):
        self.bus.signal_subscribe(BUS, iface, name, path, None, Gio.DBusSignalFlags.NONE,
                                  lambda *a: callback(a[5].unpack()))

    def request(self, method, signature, args, done, extra=None):
        self.count += 1
        token = f"sanos{self.count}"
        sender = self.bus.get_unique_name()[1:].replace(".", "_")

        def response(result):
            code, data = result
            done(data) if code == 0 else self.fail("Shortcut request was cancelled")

        self.signal("org.freedesktop.portal.Request", "Response",
                    f"{PATH}/request/{sender}/{token}", response)
        options = {"handle_token": GLib.Variant("s", token), **(extra or {})}
        self.call(IFACE, method, GLib.Variant(signature, (*args, options)))

    def created(self, data):
        self.session = data["session_handle"]
        items = [(i, {"description": GLib.Variant("s", d),
                      "preferred_trigger": GLib.Variant("s", k)}) for i, d, k in ACTIONS]
        try:
            self.request("BindShortcuts", "(oa(sa{sv})sa{sv})",
                         (self.session, items, ""),
                         lambda r: self.store(r.get("shortcuts", [])))
        except GLib.Error as e:
            self.fail(e.message)

    def store(self, shortcuts):
        self.error = None
        self.keys = {i: p.get("trigger_description", "") for i, p in shortcuts}
        self.changed()

    def fail(self, message):
        self.error = message
        self.changed()

    def configure(self):
        """Open the desktop's shortcut editor. False if that isn't possible."""
        try:
            self.call(IFACE, "ConfigureShortcuts",
                      GLib.Variant("(osa{sv})", (self.session or "/", "", {})))
            return True
        except GLib.Error:
            return False
