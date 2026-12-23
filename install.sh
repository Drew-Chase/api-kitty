#!/bin/sh
set -eu

repository="drew-chase/api-kitty"
app_id="io.github.drew_chase.ApiKitten"
app_name="API Kitten"
program="api-kitten"
arch_packages="libxcb libxkbcommon libxkbcommon-x11 wayland vulkan-icd-loader"

usage() {
  cat <<'USAGE'
Installs API Kitten for your user on Arch Linux and other Linux systems.

Usage: install.sh [options]

  --version VERSION  Install this version instead of the newest
  --file PATH        Install from a downloaded .tar.gz instead of GitHub
  --uninstall        Remove the app and keep its settings and history
  --help             Show this help
USAGE
}

say() {
  printf '%s\n' "$*"
}

fail() {
  printf 'install.sh: %s\n' "$*" >&2
  exit 1
}

has() {
  command -v "$1" >/dev/null 2>&1
}

download() {
  if has curl; then
    curl --fail --silent --show-error --location --proto '=https' --output "$2" "$1"
  elif has wget; then
    wget --quiet --https-only --output-document="$2" "$1"
  else
    fail "curl or wget is needed to download the app."
  fi
}

find_processor() {
  case "$(uname -m)" in
    x86_64 | amd64) say x86_64 ;;
    aarch64 | arm64) say aarch64 ;;
    *) fail "$app_name has no build for $(uname -m) processors." ;;
  esac
}

find_newest_version() {
  download "https://api.github.com/repos/$repository/releases/latest" "$work/latest.json" ||
    fail "No release could be read from https://github.com/$repository. Download the .tar.gz yourself and use --file."
  sed -n 's/.*"tag_name"[^"]*"v\([^"]*\)".*/\1/p' "$work/latest.json" | head -n 1
}

fetch_archive() {
  [ -n "$version" ] || version="$(find_newest_version)"
  version="${version#v}"
  case "$version" in
    "" | *[!0-9A-Za-z.+-]*) fail "\"$version\" is not a version." ;;
  esac
  name="$program-v$version-linux-$(find_processor).tar.gz"
  address="https://github.com/$repository/releases/download/v$version"
  say "Downloading $app_name $version"
  download "$address/$name" "$work/$name" || fail "$name could not be downloaded."
  download "$address/SHA256SUMS.txt" "$work/SHA256SUMS.txt" || fail "The checksums could not be downloaded."
  expected="$(awk -v name="$name" '$2 == name { print $1 }' "$work/SHA256SUMS.txt")"
  actual="$(sha256sum "$work/$name" | cut -d ' ' -f 1)"
  [ -n "$expected" ] || fail "The release has no checksum for $name."
  [ "$expected" = "$actual" ] || fail "The download is damaged. Try again."
  archive="$work/$name"
}

install_libraries() {
  if has pacman; then
    missing="$(pacman -T $arch_packages || true)"
    [ -n "$missing" ] || return 0
    missing="$(printf '%s' "$missing" | tr '\n' ' ')"
    say "$app_name needs these packages: $missing"
    if has sudo && [ -t 1 ] && [ -r /dev/tty ] && sudo pacman -S --needed $missing </dev/tty; then
      return 0
    fi
    say "Install them with: sudo pacman -S --needed $missing"
  elif has ldd; then
    missing="$(ldd "$home/$program" 2>/dev/null | awk '/not found/ { print $1 }' | sort -u | tr '\n' ' ')"
    [ -z "$missing" ] || say "Install the packages that hold these libraries before you open $app_name: $missing"
  fi
}

desktop_path() {
  printf '"%s"' "$(printf '%s' "$1" | sed -e 's/[\\"`$]/\\\\&/g' -e 's/%/%%/g')"
}

write_desktop_file() {
  mkdir -p "$applications"
  cat >"$desktop_file" <<DESKTOP
[Desktop Entry]
Type=Application
Name=API Kitten
GenericName=API client
Comment=Create and test API endpoints
Exec=$(desktop_path "$command_path")
Icon=io.github.drew_chase.ApiKitten
Terminal=false
Categories=Development;
Keywords=OpenAPI;REST;HTTP;API;
StartupWMClass=io.github.drew_chase.ApiKitten
DESKTOP
}

write_icon() {
  mkdir -p "$icons"
  cat >"$icon_file" <<'ICON'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="384" height="384" shape-rendering="crispEdges"><rect x="2" y="0" width="20" height="1" fill="#2ED3B7"/><rect x="1" y="1" width="22" height="1" fill="#2ED3B7"/><rect x="0" y="2" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="3" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="4" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="5" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="6" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="7" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="8" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="9" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="10" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="11" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="12" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="13" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="14" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="15" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="16" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="17" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="18" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="19" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="20" width="24" height="1" fill="#2ED3B7"/><rect x="0" y="21" width="24" height="1" fill="#1A9A86"/><rect x="1" y="22" width="22" height="1" fill="#1A9A86"/><rect x="2" y="23" width="20" height="1" fill="#1A9A86"/><g transform="translate(4 3)"><rect x="1" y="1" width="2" height="1" fill="#061014"/><rect x="13" y="1" width="2" height="1" fill="#061014"/><rect x="1" y="2" width="1" height="1" fill="#061014"/><rect x="2" y="2" width="1" height="1" fill="#B9CDCB"/><rect x="3" y="2" width="1" height="1" fill="#061014"/><rect x="12" y="2" width="1" height="1" fill="#061014"/><rect x="13" y="2" width="1" height="1" fill="#B9CDCB"/><rect x="14" y="2" width="1" height="1" fill="#061014"/><rect x="1" y="3" width="1" height="1" fill="#061014"/><rect x="2" y="3" width="1" height="1" fill="#FF8FAB"/><rect x="3" y="3" width="1" height="1" fill="#B9CDCB"/><rect x="4" y="3" width="1" height="1" fill="#061014"/><rect x="11" y="3" width="1" height="1" fill="#061014"/><rect x="12" y="3" width="1" height="1" fill="#B9CDCB"/><rect x="13" y="3" width="1" height="1" fill="#FF8FAB"/><rect x="14" y="3" width="1" height="1" fill="#061014"/><rect x="1" y="4" width="1" height="1" fill="#061014"/><rect x="2" y="4" width="2" height="1" fill="#FF8FAB"/><rect x="4" y="4" width="1" height="1" fill="#B9CDCB"/><rect x="5" y="4" width="6" height="1" fill="#061014"/><rect x="11" y="4" width="1" height="1" fill="#B9CDCB"/><rect x="12" y="4" width="2" height="1" fill="#FF8FAB"/><rect x="14" y="4" width="1" height="1" fill="#061014"/><rect x="1" y="5" width="1" height="1" fill="#061014"/><rect x="2" y="5" width="12" height="1" fill="#B9CDCB"/><rect x="14" y="5" width="1" height="1" fill="#061014"/><rect x="0" y="6" width="1" height="1" fill="#061014"/><rect x="1" y="6" width="6" height="1" fill="#B9CDCB"/><rect x="7" y="6" width="2" height="1" fill="#7F9C9C"/><rect x="9" y="6" width="6" height="1" fill="#B9CDCB"/><rect x="15" y="6" width="1" height="1" fill="#061014"/><rect x="0" y="7" width="1" height="1" fill="#061014"/><rect x="1" y="7" width="6" height="1" fill="#B9CDCB"/><rect x="7" y="7" width="2" height="1" fill="#7F9C9C"/><rect x="9" y="7" width="6" height="1" fill="#B9CDCB"/><rect x="15" y="7" width="1" height="1" fill="#061014"/><rect x="0" y="8" width="1" height="1" fill="#061014"/><rect x="1" y="8" width="2" height="1" fill="#B9CDCB"/><rect x="3" y="8" width="1" height="1" fill="#17A892"/><rect x="4" y="8" width="1" height="1" fill="#E9FFFA"/><rect x="5" y="8" width="6" height="1" fill="#B9CDCB"/><rect x="11" y="8" width="1" height="1" fill="#17A892"/><rect x="12" y="8" width="1" height="1" fill="#E9FFFA"/><rect x="13" y="8" width="2" height="1" fill="#B9CDCB"/><rect x="15" y="8" width="1" height="1" fill="#061014"/><rect x="0" y="9" width="1" height="1" fill="#061014"/><rect x="1" y="9" width="2" height="1" fill="#B9CDCB"/><rect x="3" y="9" width="2" height="1" fill="#17A892"/><rect x="5" y="9" width="6" height="1" fill="#B9CDCB"/><rect x="11" y="9" width="2" height="1" fill="#17A892"/><rect x="13" y="9" width="2" height="1" fill="#B9CDCB"/><rect x="15" y="9" width="1" height="1" fill="#061014"/><rect x="0" y="10" width="1" height="1" fill="#061014"/><rect x="1" y="10" width="2" height="1" fill="#B9CDCB"/><rect x="3" y="10" width="2" height="1" fill="#17A892"/><rect x="5" y="10" width="2" height="1" fill="#B9CDCB"/><rect x="7" y="10" width="2" height="1" fill="#FF6F93"/><rect x="9" y="10" width="2" height="1" fill="#B9CDCB"/><rect x="11" y="10" width="2" height="1" fill="#17A892"/><rect x="13" y="10" width="2" height="1" fill="#B9CDCB"/><rect x="15" y="10" width="1" height="1" fill="#061014"/><rect x="0" y="11" width="1" height="1" fill="#061014"/><rect x="1" y="11" width="1" height="1" fill="#B9CDCB"/><rect x="2" y="11" width="1" height="1" fill="#F4FBF9"/><rect x="3" y="11" width="3" height="1" fill="#B9CDCB"/><rect x="6" y="11" width="1" height="1" fill="#F4FBF9"/><rect x="7" y="11" width="2" height="1" fill="#FF6F93"/><rect x="9" y="11" width="1" height="1" fill="#F4FBF9"/><rect x="10" y="11" width="3" height="1" fill="#B9CDCB"/><rect x="13" y="11" width="1" height="1" fill="#F4FBF9"/><rect x="14" y="11" width="1" height="1" fill="#B9CDCB"/><rect x="15" y="11" width="1" height="1" fill="#061014"/><rect x="0" y="12" width="1" height="1" fill="#061014"/><rect x="1" y="12" width="4" height="1" fill="#B9CDCB"/><rect x="5" y="12" width="1" height="1" fill="#F4FBF9"/><rect x="6" y="12" width="1" height="1" fill="#061014"/><rect x="7" y="12" width="2" height="1" fill="#F4FBF9"/><rect x="9" y="12" width="1" height="1" fill="#061014"/><rect x="10" y="12" width="1" height="1" fill="#F4FBF9"/><rect x="11" y="12" width="4" height="1" fill="#B9CDCB"/><rect x="15" y="12" width="1" height="1" fill="#061014"/><rect x="1" y="13" width="1" height="1" fill="#061014"/><rect x="2" y="13" width="4" height="1" fill="#B9CDCB"/><rect x="6" y="13" width="1" height="1" fill="#F4FBF9"/><rect x="7" y="13" width="2" height="1" fill="#061014"/><rect x="9" y="13" width="1" height="1" fill="#F4FBF9"/><rect x="10" y="13" width="4" height="1" fill="#B9CDCB"/><rect x="14" y="13" width="1" height="1" fill="#061014"/><rect x="2" y="14" width="2" height="1" fill="#061014"/><rect x="4" y="14" width="8" height="1" fill="#B9CDCB"/><rect x="12" y="14" width="2" height="1" fill="#061014"/><rect x="4" y="15" width="8" height="1" fill="#061014"/></g></svg>
ICON
}

refresh_launcher() {
  if has update-desktop-database; then
    update-desktop-database "$applications" >/dev/null 2>&1 || true
  fi
}

install_app() {
  has tar || fail "tar is needed to unpack the app."
  if [ -n "$archive" ]; then
    [ -f "$archive" ] || fail "$archive does not exist."
  else
    fetch_archive
  fi
  mkdir "$work/unpacked"
  tar -xzf "$archive" -C "$work/unpacked" --strip-components=1 || fail "$archive could not be unpacked."
  [ -f "$work/unpacked/$program" ] || fail "$archive does not hold $app_name."
  chmod 755 "$work/unpacked/$program"

  if [ -e "$command_path" ] && [ ! -L "$command_path" ]; then
    fail "$command_path already exists and was not made by this script. Move it away first."
  fi
  mkdir -p "$home" "$commands"
  for file in "$work/unpacked"/*; do
    target="$home/${file##*/}"
    cp "$file" "$target.new"
    mv -f "$target.new" "$target"
  done
  ln -sfn "$home/$program" "$command_path"
  write_desktop_file
  write_icon
  refresh_launcher
  install_libraries

  say "Installed $app_name. Open it from your launcher, or run $program."
  case ":$PATH:" in
    *":$commands:"*) ;;
    *) say "$commands is not in your PATH, so the $program command needs its full path: $command_path" ;;
  esac
}

uninstall_app() {
  if [ ! -d "$home" ] && [ ! -e "$desktop_file" ]; then
    say "$app_name was not installed by this script."
    return 0
  fi
  if [ "$(readlink "$command_path" 2>/dev/null)" = "$home/$program" ]; then
    rm -f "$command_path"
  fi
  for file in "$program" LICENSE THIRD-PARTY-LICENSES.txt JetBrainsMono-OFL.txt PixelifySans-OFL.txt; do
    rm -f "$home/$file"
  done
  rmdir "$home" 2>/dev/null || true
  rm -f "$desktop_file" "$icon_file"
  refresh_launcher
  say "Removed $app_name. Its settings and history are still there."
}

main() {
  version=""
  archive=""
  action="install"
  while [ $# -gt 0 ]; do
    case "$1" in
      --version | --file)
        [ $# -gt 1 ] || fail "$1 needs a value."
        if [ "$1" = --version ]; then version="$2"; else archive="$2"; fi
        shift
        ;;
      --uninstall) action="uninstall" ;;
      --help | -h)
        usage
        return 0
        ;;
      *) fail "Unknown option $1. Use --help to see them all." ;;
    esac
    shift
  done

  [ "$(uname -s)" = Linux ] || fail "This script is for Linux."
  [ "$(id -u)" -ne 0 ] || fail "Run this as your own user, without sudo."
  [ -n "${HOME:-}" ] || fail "HOME is not set."

  data="${XDG_DATA_HOME:-$HOME/.local/share}"
  home="$HOME/.local/lib/$program"
  commands="$HOME/.local/bin"
  command_path="$commands/$program"
  applications="$data/applications"
  desktop_file="$applications/$app_id.desktop"
  icons="$data/icons/hicolor/scalable/apps"
  icon_file="$icons/$app_id.svg"

  if [ "$action" = uninstall ]; then
    uninstall_app
    return 0
  fi
  work="$(mktemp -d)"
  trap 'rm -rf "$work"' EXIT
  trap 'exit 1' HUP INT TERM
  install_app
}

main "$@"
