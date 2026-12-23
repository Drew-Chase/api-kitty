# kitten_storage

Local app data for API Kitten: settings, window placement, recent files, request history, panel layouts,
request drafts and secrets. Nothing here is ever written to a spec.

## Where the data is

The system's local app data folder, or `API_KITTEN_DATA_DIR` when it is set. Setting the
variable moves the files only; `Storage::open` still uses the system keychain.

```
settings.json
window.json
recent.json
history/<spec key>.json
drafts/<spec key>.json
secrets/<spec key>.json
layouts/<hash of the view name>.json
.lock
.secrets.lock
```

Each file is `{ "version": 1, "data": ... }`.

## Threads

Every call reads or writes files, and keychain calls can block for as long as the user
takes to answer an unlock prompt. Call `Storage` and `SecretStore` from a background
thread, never the UI thread.

`Storage::open` waits at most three seconds for the keychain. The check only reads, so a
locked keychain passes it and prompts on the first real use. When no keychain answers,
secrets last for the session and `secrets().persists()` is `false`.

## Why it works this way

- One lock file guards every read and change, so two instances don't lose each other's
  history entries. Files are replaced by rename, so a reader never sees half a file.
- A file that is corrupt or from another format version is renamed to `*.bad`.
- A file that can't be read at all is left alone: getters return defaults and changes
  return an error, so good data isn't overwritten.
- Keychain errors are rebuilt as text, because some `keyring` errors carry the stored
  secret.
- The keychain can't be listed, so `secrets/<spec key>.json` names the secrets saved for a spec,
  never their values. A name is written before its secret and dropped after it is removed, so a
  crash leaves at worst a name with nothing behind it. A store that doesn't persist has no list.
- `.secrets.lock` is held while a secret and its name change together, so two instances can't
  interleave. It is separate from `.lock`, because an unlock prompt can hold it for minutes.
- Secrets are stored as UTF-8 bytes, which doubles what fits in Windows Credential
  Manager (2560 bytes) compared with storing them as a password.

## What callers must know

- Save and remove secrets with `save_secret` and `remove_secret`, not through `secrets()`, so
  their names are listed. `forget_secrets` deletes everything listed, plus the keys given to it.
- `forget_spec` removes history and drafts only.
- `SecretKey` has no server part. Put the server in `field` when a value differs by server.
- History and drafts are stored as given. Leave secrets out of them, including ones inside
  server URLs and error messages.
- A spec that is moved or renamed gets a new `SpecKey`.
