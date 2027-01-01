# Sanos, clip that.

Screen recording and instant clips for Linux on Wayland, built on `gpu-screen-recorder`.

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/sanosyy/Sanos-clip-that/main/install.sh | bash
```

Arch-based distros get dependencies installed automatically. Elsewhere, install
`gpu-screen-recorder`, PyGObject and GTK4 first.

## Uninstall

```bash
curl -fsSL https://raw.githubusercontent.com/sanosyy/Sanos-clip-that/main/install.sh | bash -s -- --uninstall
```

## Keybindings

The installer adds shortcuts for KDE Plasma, Cinnamon and GNOME, editable in the
system keyboard settings. Elsewhere, bind `sanos-clip record | pause | replay | save | show`.
