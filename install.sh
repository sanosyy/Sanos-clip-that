#!/usr/bin/env bash
# Installs (or with --uninstall removes) "Sanos, clip that." for the current user.
set -euo pipefail

main() {
    local repo="${SANOS_REPO:-sanosyy/Sanos-clip-that}"
    local raw="https://raw.githubusercontent.com/$repo/main"
    local id="io.github.sanos.ClipThat"
    local data="${XDG_DATA_HOME:-$HOME/.local/share}"
    local app="$data/sanos-clip" bin="$HOME/.local/bin/sanos-clip"
    local desktop="$data/applications/$id.desktop"
    local icon="$data/icons/hicolor/512x512/apps/$id.png"

    if [[ "${1:-}" == "--uninstall" ]]; then
        [[ -x "$bin" ]] && "$bin" remove-keys || true
        rm -rf "$app" "$bin" "$desktop" "$icon"
        echo "Removed. Your videos and settings were kept."
        return
    fi
    [[ $EUID -ne 0 ]] || { echo "Run as your normal user, not root."; exit 1; }

    if command -v pacman >/dev/null; then
        local missing
        missing=$(pacman -T gpu-screen-recorder python-gobject gtk4 || true)
        if [[ -n "$missing" ]]; then
            # shellcheck disable=SC2086
            sudo pacman -S --needed $missing </dev/tty
        fi
    fi
    command -v gpu-screen-recorder >/dev/null || { echo "Install gpu-screen-recorder first."; exit 1; }
    LC_ALL=C.UTF-8 python3 -c 'import gi; gi.require_version("Gtk","4.0"); from gi.repository import Gtk' \
        || { echo "Install PyGObject and GTK4 first."; exit 1; }

    local tmp
    tmp=$(mktemp -d)
    for f in sanos.py keys.py assets/icon.png; do
        curl -fsSL "$raw/$f" -o "$tmp/${f##*/}"
    done
    install -Dm755 "$tmp/sanos.py" "$app/sanos.py"
    install -Dm644 "$tmp/keys.py" "$app/keys.py"
    install -Dm644 "$tmp/icon.png" "$icon"
    rm -rf "$tmp"
    rm -f "$app/shortcuts.py" "$data/icons/hicolor/scalable/apps/$id.svg"
    mkdir -p "${bin%/*}" "${desktop%/*}"
    ln -sf "$app/sanos.py" "$bin"
    cat > "$desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Sanos, clip that.
Comment=Screen recording and instant clips
Exec="$bin"
Icon=$id
Categories=AudioVideo;Recorder;
StartupWMClass=$id
Actions=record;pause;replay;save;show;

[Desktop Action record]
Name=Start / stop recording
Exec="$bin" record
X-KDE-Shortcuts=Alt+F9

[Desktop Action pause]
Name=Pause / resume recording
Exec="$bin" pause
X-KDE-Shortcuts=Alt+F7

[Desktop Action replay]
Name=Start / stop replay buffer
Exec="$bin" replay
X-KDE-Shortcuts=Alt+Shift+F10

[Desktop Action save]
Name=Save clip
Exec="$bin" save
X-KDE-Shortcuts=Alt+F10

[Desktop Action show]
Name=Show window
Exec="$bin" show
X-KDE-Shortcuts=Alt+F8
DESKTOP
    "$bin" setup-keys || echo "Could not set up shortcuts; see Keybindings in the app."
    command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1 || true
    echo "Installed. Find \"Sanos, clip that.\" in your app menu."
}

main "$@"
