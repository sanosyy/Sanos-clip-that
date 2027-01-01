# Sanos, clip that.

Screen recording and instant clips for Linux on Wayland, built on `gpu-screen-recorder`. I used to use an outdated UI for `gpu-screen-recorder` until it fully stopped working after i swapped to Wayland. So i decided to make this app written in rust that also uses `gpu-screen-recorder` but in a way that you can use it with and without an UI, allowing the app to use as little as 2.5MB of ram WHILE on replay buffer.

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
