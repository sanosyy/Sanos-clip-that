#!/usr/bin/env bash
# Installs (or with --uninstall removes) "Sanos, clip that." for the current user.
set -euo pipefail

die() { echo "$*" >&2; exit 1; }

# Ask on the terminal, because stdin is the script itself under "curl | bash".
confirm() {
    local answer
    { printf '%s [Y/n] ' "$1" >/dev/tty && read -r answer </dev/tty; } 2>/dev/null \
        || die "No terminal to ask on. Install the packages listed above, then run this again."
    [[ -z "$answer" || "$answer" =~ ^[Yy] ]]
}

dependencies() {
    local need=() p
    if command -v pacman >/dev/null; then
        while read -r p; do [[ -n "$p" ]] && need+=("$p"); done \
            < <(pacman -T gpu-screen-recorder gtk4 libnotify || true)
        cargo --version >/dev/null 2>&1 || need+=(rust)
        command -v cc >/dev/null || need+=(gcc)
        command -v pkg-config >/dev/null || need+=(pkgconf)
        local install=(pacman -S --needed --noconfirm)
    elif command -v apt-get >/dev/null; then
        command -v notify-send >/dev/null || need+=(libnotify-bin)
        cargo --version >/dev/null 2>&1 || need+=(cargo)
        command -v cc >/dev/null || need+=(gcc)
        command -v pkg-config >/dev/null || need+=(pkg-config)
        pkg-config --exists gtk4 2>/dev/null || need+=(libgtk-4-dev)
        local install=(apt-get install -y)
    elif command -v dnf >/dev/null; then
        command -v notify-send >/dev/null || need+=(libnotify)
        cargo --version >/dev/null 2>&1 || need+=(cargo)
        command -v cc >/dev/null || need+=(gcc)
        command -v pkg-config >/dev/null || need+=(pkgconf-pkg-config)
        pkg-config --exists gtk4 2>/dev/null || need+=(gtk4-devel)
        local install=(dnf install -y)
    else
        return 0
    fi
    ((${#need[@]})) || return 0
    echo "This app requires the following to build and run:"
    printf '  - %s\n' "${need[@]}"
    confirm "Install them?" || die "Nothing was installed."
    sudo "${install[@]}" "${need[@]}" </dev/tty
}

main() {
    local repo="${SANOS_REPO:-sanosyy/Sanos-clip-that}"
    local id="io.github.sanos.ClipThat" src=""
    # Building from a local checkout? Resolve it before changing directory.
    local self="${BASH_SOURCE[0]:-}"
    if [[ -f "$self" && -f "$(dirname "$self")/Cargo.toml" ]]; then
        src=$(cd "$(dirname "$self")" && pwd)
    fi
    cd "$HOME"   # the folder you ran this from may have been deleted

    local data="${XDG_DATA_HOME:-$HOME/.local/share}"
    local bin="$HOME/.local/bin" cache="${XDG_CACHE_HOME:-$HOME/.cache}/sanos-clip"
    local desktop="$data/applications/$id.desktop"
    local icon="$data/icons/hicolor/512x512/apps/$id.png"

    if [[ "${1:-}" == "--uninstall" ]]; then
        if [[ -x "$bin/sanos-clip" ]]; then
            "$bin/sanos-clip" stop >/dev/null 2>&1 || true
            "$bin/sanos-clip" remove-keys || true
        fi
        rm -rf "$data/sanos-clip" "$bin/sanos-clip" "$bin/sanos-clip-gui" "$desktop" "$icon" "$cache/build"
        echo "Removed. Your videos and settings were kept."
        return
    fi
    [[ $EUID -ne 0 ]] || die "Run as your normal user, not root."

    dependencies
    command -v gpu-screen-recorder >/dev/null \
        || die "gpu-screen-recorder is missing. Install it from your distro or https://git.dec05eba.com/gpu-screen-recorder, then run this again."

    local tmp
    tmp=$(mktemp -d)
    if [[ -z "$src" ]]; then
        curl -fsSL "https://github.com/$repo/archive/refs/heads/main.tar.gz" | tar -xz -C "$tmp" --strip-components=1
        src="$tmp"
    fi
    echo "Building (the first time takes a few minutes)..."
    CARGO_TARGET_DIR="$cache/build" cargo build --release --locked --manifest-path "$src/Cargo.toml" \
        || die "Build failed. If your Rust is too old, install a newer one from https://rustup.rs"

    rm -f "$bin/sanos-clip"   # the Python version left a symlink here
    install -Dm755 "$cache/build/release/sanos-clip" "$bin/sanos-clip"
    install -Dm755 "$cache/build/release/sanos-clip-gui" "$bin/sanos-clip-gui"
    install -Dm644 "$src/assets/icon.png" "$icon"
    rm -rf "$tmp" "$data/sanos-clip" "$data/icons/hicolor/scalable/apps/$id.svg"
    mkdir -p "${desktop%/*}"
    {
        cat <<DESKTOP
[Desktop Entry]
Type=Application
Name=Sanos, clip that.
Comment=Screen recording and instant clips
Exec="$bin/sanos-clip"
Icon=$id
Categories=AudioVideo;Recorder;
StartupWMClass=$id
Actions=record;pause;replay;save;show;
DESKTOP
        local action key name
        while IFS='|' read -r action key name; do
            printf '\n[Desktop Action %s]\nName=%s\nExec="%s" %s\nX-KDE-Shortcuts=%s\n' \
                "$action" "$name" "$bin/sanos-clip" "$action" "$key"
        done <<ACTIONS
record|Alt+F9|Start / stop recording
pause|Alt+F7|Pause / resume recording
replay|Alt+Shift+F10|Start / stop replay buffer
save|Alt+F10|Save clip
show|Alt+F8|Show window
ACTIONS
    } > "$desktop"
    "$bin/sanos-clip" setup-keys || echo "Could not set up shortcuts; see Keybindings in the app."
    command -v kbuildsycoca6 >/dev/null && kbuildsycoca6 >/dev/null 2>&1 || true
    echo "Installed. Find \"Sanos, clip that.\" in your app menu."
    echo "If the old version is still open, close it."
}

main "$@"
