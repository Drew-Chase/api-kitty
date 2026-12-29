# Changelog

All notable changes to API Kitten are listed here.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0] - 2026-12-29

Specs changed by another program are loaded by themselves, without losing your edits.

### Added

- When another program changes an open spec, the app loads the new contents by itself. **Undo** brings the previous version
  back.
- If you have unsaved edits when that happens, they are kept, and a message lets you load the file or keep your edits.
- A message says when an open spec was deleted, moved or renamed. The spec then counts as unsaved, so closing it asks first.
- A file that is empty, broken or only half written is not loaded over the version you have open. The app says so, and
  loads the file once it works again.

## [0.3.0] - 2026-12-23

Imported collections are saved where you choose, and specs can have a display name.

### Added

- The window opens with the size, position and maximized or full screen state it had when you closed the app.
- A spec can have a display name, which the app shows instead of its file name. Set it with **File > Set display name**. It
  is kept in the spec as `x-apikitten-name`.
- Importing asks where to save each spec, one by one or all in one folder. By default, Bruno collections and
  files exported from Insomnia are saved next to their source. Postman collections and ones found in the Insomnia app go in
  API Kitten's `collections` folder. Existing files are never replaced unless you choose them.

### Changed

- Imported specs are saved and named after their collection, instead of staying unsaved.
- The window is 1280 by 720 the first time it opens, and can be made as narrow as 800 pixels instead of 960.
- While a menu in the menu bar is open, moving the mouse over another one opens it.

## [0.2.0] - 2026-12-22

Bring your collections over from Bruno, Postman and Insomnia.

### Added

- Import collections from Bruno, Postman and Insomnia as new OpenAPI 3.1 specs, from **File > Import collections** or the
  welcome screen:
  - **Bruno:** finds the collections on your computer, or takes a collection's folder or an exported file. Both `.bru` and
    OpenCollection `.yml` collections work.
  - **Postman:** lists the collections in your account with an API key, which is never stored, or takes an exported file.
  - **Insomnia:** finds the collections on your computer, or takes an exported file.
- A summary after each import that lists what was left out, joined or needs checking. Passwords, tokens and other values
  that look like secrets are left out. One with an ordinary name can't be recognized, so check a spec before you share it.
- The licenses of the third-party libraries in the app, in every package.
- `install.sh`, which installs the app and adds it to the launcher on Arch Linux and other Linux systems.

### Changed

- A spec you haven't saved yet is named after its title instead of "Untitled".

## [0.1.0] - 2026-12-22

The first release of API Kitten, a desktop app for creating and testing API endpoints where your OpenAPI file is the
document. The packages are not signed yet, so Windows and macOS may warn you the first time you open the app.

### Added

- Open, create and save OpenAPI 3.0 and 3.1 files in YAML and JSON. Saving changes only the lines you edited, so
  comments, key order, indentation and line endings stay as they were.
- Send requests to the endpoints in your spec, with parameters, headers, bodies and sign-in details filled in from it.
- Check each response against the spec, and save a response as an example.
- Edit endpoints and schemas in forms, or edit the source with a form beside it.
- Find problems in a spec, with a link to where each one is.
- Read the docs of an endpoint next to its request.
- Switch between the servers in your spec, or use an address of your own that stays on your computer.
- Keep a request history on your computer, with known secrets removed.
- Keep secrets in the system keychain, or only until you close the app when there is no keychain. They are never written
  to your spec.
- See which values are saved to the spec and which stay on your computer.
- Search endpoints, schemas and commands with Ctrl+K, or Cmd+K on macOS.
- Arrange the panels by dragging them, hide them from their tabs, and reset the layout from the View menu.
- Choose a dark or light theme, a clearer interface font, the code size and reduced motion.
- Use window buttons drawn by the app, or switch to the system's own window frame.
- See every release and its notes by clicking the version number, and install new versions from the Update Available
  button.
- Packages for Windows, macOS and Linux on x86-64 and ARM64: `setup.exe`, `setup.msi` and portable zip for Windows,
  `.dmg` and portable zip for macOS, and `.deb`, `.rpm`, AppImage, Flatpak and `tar.gz` for Linux.

[Unreleased]: https://github.com/drew-chase/api-kitty/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/drew-chase/api-kitty/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/drew-chase/api-kitty/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/drew-chase/api-kitty/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/drew-chase/api-kitty/releases/tag/v0.1.0
