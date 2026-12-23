# Packaging

`just package` builds every package this system can make into `dist/`, named
`api-kitten-v<version>-<system>-<processor><ending>`. The version comes from `app/Cargo.toml`. Every package carries
`LICENSE` and the OFL texts of the bundled fonts.

| System | Recipes | Tools needed beyond Rust |
|---|---|---|
| Linux | `tarball`, `deb`, `rpm`, `appimage`, `flatpak` | cargo-deb, cargo-generate-rpm, appimagetool, flatpak-builder with the 25.08 runtime and SDK, and the libraries from `just linux-deps` |
| macOS | `dmg`, `macos-portable` | the command line tools (`codesign`, `hdiutil`, `ditto`) |
| Windows | `nsis`, `msi`, `windows-portable` | NSIS, WiX 5.0.2 (`dotnet tool install --global wix --version 5.0.2`), LLVM on ARM64 |

`APPIMAGETOOL` and `APPIMAGE_RUNTIME` point at a particular appimagetool and AppImage runtime.
Set `APPIMAGE_EXTRACT_AND_RUN=1` where FUSE is missing.

## Releases

The app updates itself from these releases, so the package names, `SHA256SUMS.txt` and the setup program's `/UPDATE`
option have to stay as they are. `crates/update/README.md` says how each package updates.

Pushing a tag `vX.Y.Z` runs `.github/workflows/release.yml`, which publishes a GitHub release with an empty changelog
and every package plus `SHA256SUMS.txt`. A version with a hyphen becomes a prerelease. Running the workflow by hand
uploads the packages to the run and creates no release. `just publish <version>` makes the tag.

## Choices

- WiX 5.0.2 builds both x64 and ARM64 and predates the maintenance fee that later versions ask for.
- The NSIS installer is per user and needs no administrator rights. The MSI installs for the whole machine.
- `dnf` installs the `.rpm`; there is no separate package for it.
- The Linux programs are built on Ubuntu 22.04, so they need glibc 2.35 or newer.
- The program looks for libraries in `../lib` beside it. The AppImage puts `libxkbcommon-x11` there,
  since not every desktop has them.
- The Flatpak packages the built program rather than compiling from source, and reaches files only through portals.
- The macOS app is signed ad hoc and not notarized, and no Windows file is signed, so both systems warn on first start.
- MSI and macOS versions drop a prerelease suffix, because neither accepts one.
- The icon renderer draws only the rectangles that the pixel-art icon is made of. Sizes too small for the full tile
  show the cat face alone, so every icon pixel stays a whole number of screen pixels.
- The AppStream `project_license` is `LicenseRef-proprietary` with a link to `LICENSE`, which is how AppStream marks a
  license of our own. `metadata_license` stays MIT, because it covers only the metainfo file and has to be a permissive license.

The application id is `io.github.drew_chase.ApiKitten`. The app sets it on its windows so desktops match them to the
launcher. The macOS bundle id is `io.github.drew-chase.ApiKitten`, because bundle ids can't hold underscores.
