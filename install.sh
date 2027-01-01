#!/usr/bin/env bash
# Installs (or with --uninstall removes) "Sanos, clip that." for the current user.
set -euo pipefail

main() {
    local repo="${SANOS_REPO:-YOURNAME/sanos-clip-that}"
    local raw="https://raw.githubusercontent.com/$repo/main"
    local id="io.github.sanos.ClipThat"
    local data="${XDG_DATA_HOME:-$HOME/.local/share}"
    local app="$data/sanos-clip" bin="$HOME/.local/bin/sanos-clip"
    local desktop="$data/applications/$id.desktop"
    local icon="$data/icons/hicolor/scalable/apps/$id.svg"

    if [[ "${1:-}" == "--uninstall" ]]; then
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
    python3 -c 'import gi; gi.require_version("Gtk","4.0"); from gi.repository import Gtk' \
        || { echo "Install PyGObject and GTK4 first."; exit 1; }

    local tmp
    tmp=$(mktemp -d)
    for f in sanos.py shortcuts.py assets/icon.svg; do
        curl -fsSL "$raw/$f" -o "$tmp/${f##*/}"
    done
    install -Dm755 "$tmp/sanos.py" "$app/sanos.py"
    install -Dm644 "$tmp/shortcuts.py" "$app/shortcuts.py"
    install -Dm644 "$tmp/icon.svg" "$icon"
    rm -rf "$tmp"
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
DESKTOP
    command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1 || true
    echo "Installed. Find \"Sanos, clip that.\" in your app menu."
}

main "$@"
