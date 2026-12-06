#!/usr/bin/env bash
# Installs quickfiles for the current user only, in ~/.local: a release from GitHub, with
# the desktop file, the icon and the man page of the same version.
#   ./install.sh                     install or update to the latest version
#   ./install.sh --version v1.2.3    install that version; "continuous" is the last build of main
#   ./install.sh --uninstall         remove quickfiles; asks whether to also delete the configuration,
#                                    themes, markers and logs (the default) or keep them
# Also works without a local copy:
#   curl -fsSL https://raw.githubusercontent.com/andreadev-it/quickfiles/main/packaging/linux/install.sh | bash
#   curl -fsSL https://raw.githubusercontent.com/andreadev-it/quickfiles/main/packaging/linux/install.sh | bash -s -- --version v1.2.3
#   curl -fsSL https://raw.githubusercontent.com/andreadev-it/quickfiles/main/packaging/linux/install.sh | bash -s -- --uninstall
set -euo pipefail

repo="andreadev-it/quickfiles"

bin_dir="$HOME/.local/bin"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
apps_dir="$data_dir/applications"
icons_dir="$data_dir/icons/hicolor/scalable/apps"
man_dir="$data_dir/man/man1"

binary="$bin_dir/quickfiles"
desktop_file="$apps_dir/quickfiles.desktop"
icon_file="$icons_dir/quickfiles.svg"
man_file="$man_dir/quickfiles.1"

# Where quickfiles keeps the user's files: configuration, keymap and themes; markers and
# recent commands; logs
user_dirs=(
    "${XDG_CONFIG_HOME:-$HOME/.config}/quickfiles"
    "$data_dir/quickfiles"
    "${XDG_STATE_HOME:-$HOME/.local/state}/quickfiles"
)

# Without them, the menu may show the new entry or icon only after logging in again
refresh_caches() {
    if command -v update-desktop-database >/dev/null; then
        update-desktop-database "$apps_dir" || true
    fi
    if command -v gtk-update-icon-cache >/dev/null; then
        gtk-update-icon-cache --quiet "$data_dir/icons/hicolor" 2>/dev/null || true
    fi
}

# Deleting everything is the default; without a terminal to ask on, the default applies
wants_user_files_deleted() {
    local answer=""
    # Through a pipe (curl | bash) standard input is the script itself, so the answer is read from the terminal
    if ! { exec 3</dev/tty; } 2>/dev/null; then
        echo "No terminal to ask on: deleting the configuration, themes and markers too."
        return 0
    fi
    echo "Delete the configuration, themes, markers and logs too?"
    echo "  Y: remove everything (default)"
    echo "  n: remove only the app and keep them, for a later install"
    read -r -p "[Y/n] " answer <&3 || true
    exec 3<&-
    case "$answer" in
        [nN]*) return 1 ;;
        *) return 0 ;;
    esac
}

uninstall() {
    local delete_user_files=false
    if wants_user_files_deleted; then
        delete_user_files=true
    fi
    rm -fv "$binary" "$desktop_file" "$icon_file" "$man_file"
    if [ "$delete_user_files" = true ]; then
        for dir in "${user_dirs[@]}"; do
            if [ -d "$dir" ]; then
                rm -rf "$dir"
                echo "removed '$dir'"
            fi
        done
    fi
    refresh_caches
    if [ "$delete_user_files" = true ]; then
        echo "quickfiles removed, with its configuration, themes and markers."
    else
        echo "quickfiles removed; the configuration, themes and markers are kept."
    fi
}

download() {
    curl -fsSL --retry 3 -o "$2" "$1"
}

# The release tag to install: the one asked for, or the latest version, which GitHub's
# releases/latest redirects to. "1.2.3" is accepted for "v1.2.3".
resolve_tag() {
    local version="$1" url tag
    case "$version" in
        "")
            url="$(curl -fsSLI --retry 3 -o /dev/null -w '%{url_effective}' "https://github.com/$repo/releases/latest")"
            tag="${url##*/}"
            # Without any version released, the redirect goes to the list of releases
            case "$tag" in
                v[0-9]*) ;;
                *)
                    echo "No version of quickfiles has been released yet: use --version continuous for the last build of main." >&2
                    exit 1
                    ;;
            esac
            ;;
        [0-9]*) tag="v$version" ;;
        *) tag="$version" ;;
    esac
    echo "$tag"
}

install_all() {
    local tag release_url raw_url
    if ! command -v curl >/dev/null; then
        echo "curl is required." >&2
        exit 1
    fi
    if [ "$(uname -m)" != "x86_64" ]; then
        echo "Only x86_64 builds are available, this machine is $(uname -m)." >&2
        exit 1
    fi

    tag="$(resolve_tag "$1")"
    release_url="https://github.com/$repo/releases/download/$tag"
    # The repo files at the release's own tag, so they match the binary
    raw_url="https://raw.githubusercontent.com/$repo/$tag"

    tmp_dir="$(mktemp -d)"
    trap 'rm -rf "$tmp_dir"' EXIT

    echo "Downloading quickfiles $tag..."
    asset="quickfiles-linux-x86_64"
    if ! download "$release_url/$asset" "$tmp_dir/$asset"; then
        echo "No release $tag found: the versions are listed at https://github.com/$repo/releases" >&2
        exit 1
    fi
    download "$release_url/$asset.sha256" "$tmp_dir/$asset.sha256"
    (cd "$tmp_dir" && sha256sum --check --quiet "$asset.sha256")
    download "$raw_url/packaging/linux/quickfiles.desktop" "$tmp_dir/quickfiles.desktop"
    download "$raw_url/packaging/linux/quickfiles.svg" "$tmp_dir/quickfiles.svg"
    download "$raw_url/docs/quickfiles.1" "$tmp_dir/quickfiles.1"

    install -Dm755 "$tmp_dir/$asset" "$binary"
    install -Dm644 "$tmp_dir/quickfiles.svg" "$icon_file"
    install -Dm644 "$tmp_dir/quickfiles.1" "$man_file"
    # Absolute path: the desktop session's PATH may not include ~/.local/bin
    mkdir -p "$apps_dir"
    sed "s|^Exec=quickfiles|Exec=$binary|" "$tmp_dir/quickfiles.desktop" > "$desktop_file"
    chmod 644 "$desktop_file"

    refresh_caches

    echo "Installed quickfiles $tag:"
    echo "  $binary"
    echo "  $desktop_file"
    echo "  $icon_file"
    echo "  $man_file"
    case ":$PATH:" in
        *":$bin_dir:"*) ;;
        *) echo "Note: $bin_dir is not in PATH: add it to run 'quickfiles' from a terminal." ;;
    esac
}

# Everything runs from here, so a download through a pipe cut halfway runs nothing
usage() {
    echo "Usage: install.sh [--version VERSION | --uninstall]" >&2
    exit 1
}

main() {
    local action=install version=""
    while [ $# -gt 0 ]; do
        case "$1" in
            --uninstall) action=uninstall ;;
            --version)
                [ $# -ge 2 ] || usage
                version="$2"
                shift
                ;;
            --version=*) version="${1#*=}" ;;
            *) usage ;;
        esac
        shift
    done
    case "$action" in
        install) install_all "$version" ;;
        uninstall) uninstall ;;
    esac
}

main "$@"
