# Sanos, clip that.

Screen recording and instant clips for Linux on Wayland, built on `gpu-screen-recorder`.

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/sanosyy/Sanos-clip-that/main/install.sh | bash
```

The installer lists any missing dependencies and asks before installing them.
On non-Arch distros you may need to install `gpu-screen-recorder` yourself.

Closing the window keeps recording and replay running in a small background
process. Stop them with the hotkeys, the window, or `sanos-clip stop`.

## Uninstall

```bash
curl -fsSL https://raw.githubusercontent.com/sanosyy/Sanos-clip-that/main/install.sh | bash -s -- --uninstall
```

## Keybindings

The installer adds shortcuts for KDE Plasma, Cinnamon and GNOME, editable in the
system keyboard settings. Elsewhere, bind `sanos-clip record | pause | replay | save | show | stop`.
