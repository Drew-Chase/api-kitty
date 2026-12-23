# API Kitten

API Kitten is a desktop app for creating and testing API endpoints. It is in the family of Postman, Insomnia and Bruno, with one difference: the OpenAPI file is the document. There is no separate collection format. Endpoints are the operations in your spec, grouped by their tags.

API Kitten is in early development. [CHANGELOG.md](CHANGELOG.md) lists what each release brings.

![API Kitten showing a request, its response and the request history](docs/screenshot.png)

## What makes it different

- **The spec is the document.** API Kitten reads and writes OpenAPI 3.0 and 3.1 files in JSON and YAML. Nothing else is saved next to them.
- **"In spec" and "Local only" labels.** Each value shows whether saving writes it to the file or keeps it on your device.
- **Responses are checked against the spec.** A status code the spec describes is marked as described. A status code it does not describe is marked as not in the spec.
- **Comments and key order survive saving.** Saving changes only the lines that were edited. Indentation and line endings stay as they were.
- **Secrets stay in the system keychain.** Tokens and passwords are never written to a spec, to request history or to logs.

## Display names

**File > Set display name** gives a spec a name that the app shows instead of its file name, so `openapi-v3.json` can appear as "Whisker Cafe". The name is kept in the spec as `x-apikitten-name`, an extension field that other OpenAPI tools ignore.

## Importing collections

**File > Import collections** turns a collection into a new OpenAPI 3.1 spec, named after the collection. Before anything is written, you choose where each spec is saved. By default, a Bruno collection or a file exported from Insomnia is saved next to its source. A Postman collection, or one found in the Insomnia app, goes in the `collections` folder of API Kitten's data.

| From | What you can import |
| --- | --- |
| Bruno | Collections on this computer, a collection's folder, or an exported file |
| Postman | Collections in your account, with an API key, or an exported file |
| Insomnia | Collections on this computer, or an exported file |

Passwords, tokens and other values that look like secrets are left out, and the summary names each one. A secret with an ordinary name can't be recognized, so check the spec before you share it. Scripts, tests and gRPC or WebSocket requests are not imported. The Flatpak can't see other apps' files, so choose a file there.

[crates/import/README.md](crates/import/README.md) has the conversion rules.

## Free and Pro

Pro is planned, and none of its features are built yet.

| Free | Pro |
| --- | --- |
| Sending requests | Secret storage in password managers such as 1Password and Bitwarden |
| Editing specs | Accounts with cloud sync |
| Import from Postman, Insomnia and Bruno | |
| Secrets kept for the session | |
| Themes | |
| Accessibility settings | |

## Platforms and packages

API Kitten targets Windows, macOS and Linux, on x86-64 and ARM64.

Every release has these packages:

| Platform | Packages |
| --- | --- |
| Windows | Portable zip, `setup.exe` installer (NSIS), `setup.msi` installer (WiX) |
| macOS | Portable zip, `.dmg` |
| Linux | Portable `tar.gz`, `.deb`, `.rpm`, AppImage, Flatpak |

### Installing on Linux with a script

`install.sh` installs the newest release for your user on Arch Linux and other Linux systems. It checks the download, adds API Kitten to your launcher and needs no root access. On Arch it also offers to install missing system libraries.

```
curl -fsSL https://raw.githubusercontent.com/drew-chase/api-kitty/master/install.sh | sh
```

To install a `.tar.gz` you already downloaded, run `./install.sh --file <path>`. To remove the app and keep its settings, run `./install.sh --uninstall`.

## Building

You need:

- Rust, using the toolchain pinned in `rust-toolchain.toml`.
- On Windows, the MSVC C++ build tools and a Windows SDK.
- [`just`](https://github.com/casey/just), the task runner for this project.

Build and run from the repository root:

```
cargo build
cargo run -p api-kitten
```

`just` lists every recipe. `just dev` runs the app, `just test` runs the tests, `just lint` runs Clippy and `just package` builds the release packages.

## Documentation

- [CHANGELOG.md](CHANGELOG.md): what changed in each release.
- [ARCHITECTURE.md](ARCHITECTURE.md): the crates, their rules and the decisions already made.
- [.design/README.md](.design/README.md): the screens, the design system and the open design questions.
- [examples/whisker-cafe.yaml](examples/whisker-cafe.yaml): a sample OpenAPI 3.0.3 file to open in the app.

## License

API Kitten has its own license. See [LICENSE](LICENSE) for the terms. In short, the free edition costs nothing at home and at work, Pro features need a paid license, and you may read the source and change it for your own use, but not sell it or build a competing product from it. It is not an open source license.

The libraries in the app keep their own licenses, listed in [THIRD-PARTY-LICENSES.txt](packaging/licenses/THIRD-PARTY-LICENSES.txt). The bundled fonts in [.design/assets/fonts](.design/assets/fonts) are licensed under the SIL Open Font License.
