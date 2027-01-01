# Sanos, clip that.

Screen recording and instant clips for Linux on Wayland, built on `gpu-screen-recorder`.

## Install

```bash
curl -fsSL https://raw.githubusercontent.com/YOURNAME/sanos-clip-that/main/install.sh | bash
```

Arch-based distros get dependencies installed automatically. Elsewhere, install
`gpu-screen-recorder`, PyGObject and GTK4 first.

## Uninstall

```bash
curl -fsSL https://raw.githubusercontent.com/YOURNAME/sanos-clip-that/main/install.sh | bash -s -- --uninstall
```

## Keybindings

Open **Keybindings** in the app. Global keys use the desktop's shortcut portal, and the
app must be running. Without portal support, bind these commands yourself:
`sanos-clip record | pause | replay | save | show`.
