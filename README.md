# API Kitten

API Kitten is a desktop app for creating and testing API endpoints. It is in the family of Postman, Insomnia and Bruno, with one difference: the OpenAPI file is the document. There is no separate collection format. Endpoints are the operations in your spec, grouped by their tags.

API Kitten is in development. It has no release yet.

![API Kitten workspace, shown as a design mockup](.design/exports/dark/02-workspace.png)

The image above is a design mockup, not a screenshot of a running build.

## What makes it different

- **The spec is the document.** API Kitten reads and writes OpenAPI 3.0 and 3.1 files in JSON and YAML. Nothing else is saved next to them.
- **"In spec" and "Local only" labels.** Each value shows whether saving writes it to the file or keeps it on your device.
- **Responses are checked against the spec.** A status code the spec describes is marked as described. A status code it does not describe is marked as not in the spec.
- **Comments and key order survive saving.** Saving changes only the lines that were edited. Indentation and line endings stay as they were.
- **Secrets stay in the system keychain.** Tokens and passwords are never written to a spec, to request history or to logs.

## Platforms and packages

API Kitten targets Windows, macOS and Linux, on x86-64 and ARM64.

Release packages are planned, and none has been built yet:

| Platform | Packages |
| --- | --- |
| Windows | Portable zip, `setup.exe` installer (NSIS), `setup.msi` installer (WiX) |
| macOS | Portable zip, `.dmg` |
| Linux | Portable `tar.gz`, `.deb`, `.rpm`, AppImage, Flatpak |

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

The `just` recipes are being written. `just dev` runs the app, `just test` runs the tests, `just lint` runs Clippy and `just package` builds the release packages.

## Documentation

- [ARCHITECTURE.md](ARCHITECTURE.md): the crates, their rules and the decisions already made.
- [.design/README.md](.design/README.md): the screens, the design system and the open design questions.
- [examples/whisker-cafe.yaml](examples/whisker-cafe.yaml): a sample OpenAPI 3.0.3 file to open in the app.

## License

API Kitten is licensed under the MIT License. See [LICENSE](LICENSE).

The bundled fonts in [.design/assets/fonts](.design/assets/fonts) are licensed under the SIL Open Font License.
