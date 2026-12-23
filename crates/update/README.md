# kitten_update

Finds new versions of the app on GitHub releases and installs them. It knows nothing about the interface.

`self_update` lists the releases, downloads files and swaps programs in place. This crate decides how the running copy
was installed and what its update looks like.

| Installed from | Download | How it updates |
|---|---|---|
| `.tar.gz`, Windows portable zip | the same archive | the program is replaced |
| AppImage | `.AppImage` | the file named by `$APPIMAGE` is replaced |
| macOS `.dmg` or zip | `-portable.zip` | the whole `.app` is replaced, so its signature stays valid |
| `.deb`, `.rpm` | the same package | `pkexec` asks for permission and the package manager installs it |
| Windows setup | `-setup.exe` | runs with `/UPDATE` after the app closes, showing only its progress bar |
| Windows MSI | `-setup.msi` | runs with `/passive` after the app closes. Windows asks for permission |
| Flatpak, a build made by Cargo, a folder that can't be written | none | the app opens the release page |

## Reasons

- Every download is checked against the release's `SHA256SUMS.txt`, and one without a checksum is refused. This catches
  damage, not a taken-over GitHub account. That would need releases signed with a key kept outside GitHub.
- `$APPIMAGE` counts only when the program runs from that image. A terminal that is itself an AppImage passes the
  variable on to everything started in it.
- A Flatpak can't replace itself from inside its sandbox, and ours has no remote to update from.
- Paths reach PowerShell as environment variables, so an odd file name can't change the script.
- Only a preview version is offered other previews.
- Installers on Windows are cleared from the temporary folder by the next update, because they can't delete themselves.

Everything here blocks, so call it from a background thread.
