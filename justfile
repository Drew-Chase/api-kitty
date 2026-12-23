set windows-shell := ["powershell.exe", "-NoLogo", "-NoProfile", "-Command"]
set shell := ["bash", "-c"]

app := "api-kitten"
packager := "cargo run --quiet --package packager --"

[private]
@default:
    just --list

[doc("Runs the app")]
[group("develop")]
dev:
    cargo run --package {{app}}

[doc("Builds the release program")]
[group("develop")]
build:
    cargo build --release --package {{app}}

[doc("Tests every crate, or only the named one: just test kitten_spec")]
[group("check")]
test crate="":
    cargo test {{ if crate == "" { "--workspace" } else { "--package " + crate } }}

[doc("Formats the code")]
[group("check")]
fmt:
    cargo fmt --all

[doc("Fails when code isn't formatted")]
[group("check")]
fmt-check:
    cargo fmt --all -- --check

[doc("Lints every target and fails on warnings")]
[group("check")]
lint:
    cargo clippy --workspace --all-targets -- -D warnings

[doc("Type checks every target")]
[group("check")]
check:
    cargo check --workspace --all-targets

[doc("Writes the licenses of the libraries in the app, needs cargo-about 0.9.3")]
[group("package")]
licenses:
    {{packager}} licenses

[doc("Fails when the library licenses are out of date, needs cargo-about 0.9.3")]
[group("check")]
licenses-check:
    {{packager}} licenses --check

[doc("Runs everything CI checks")]
[group("check")]
ci: fmt-check lint licenses-check test

[doc("Installs the libraries needed to build on Debian and Ubuntu")]
[group("develop")]
[linux]
linux-deps:
    sudo apt-get update
    sudo apt-get install --yes --no-install-recommends build-essential pkg-config libfontconfig-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev

[doc("Regenerates the design assets")]
[group("design")]
design:
    node .design/tools/build.mjs

[doc("Renders the app icon as PNG, ICO and ICNS into target/package/icons")]
[group("package")]
icons:
    {{packager}} icons

[doc("Builds every package this system can make, into dist/")]
[group("package")]
package *formats: build
    {{packager}} package {{formats}}

[doc("Builds the portable .tar.gz")]
[group("package")]
[linux]
tarball: (package "tarball")

[doc("Builds the .deb, needs cargo-deb")]
[group("package")]
[linux]
deb: (package "deb")

[doc("Builds the .rpm that dnf installs, needs cargo-generate-rpm")]
[group("package")]
[linux]
rpm: (package "rpm")

[doc("Builds the AppImage, needs appimagetool")]
[group("package")]
[linux]
appimage: (package "appimage")

[doc("Builds the Flatpak bundle, needs flatpak-builder and the 25.08 runtime")]
[group("package")]
[linux]
flatpak: (package "flatpak")

[doc("Builds the .dmg disk image")]
[group("package")]
[macos]
dmg: (package "dmg")

[doc("Builds the zipped .app")]
[group("package")]
[macos]
macos-portable: (package "macos-portable")

[doc("Builds the NSIS setup.exe, needs NSIS")]
[group("package")]
[windows]
nsis: (package "nsis")

[doc("Builds the setup.msi, needs WiX 5")]
[group("package")]
[windows]
msi: (package "msi")

[doc("Builds the portable .zip")]
[group("package")]
[windows]
windows-portable: (package "windows-portable")

[doc("Writes SHA256SUMS.txt for the files in a folder")]
[group("release")]
checksums directory="dist":
    {{packager}} checksums {{directory}}

[doc("Prints the app version and fails when the tag doesn't match it")]
[group("release")]
release-version tag="":
    @{{packager}} version {{ if tag == "" { "" } else { "--tag " + tag } }}

[doc("Sets the version, then commits, tags and pushes so CI publishes a release")]
[group("release")]
publish version="":
    uv -g commit-push-tag --path ./app/ {{version}}

[doc("Removes build output and packages")]
[group("develop")]
clean:
    {{packager}} clean
    cargo clean
