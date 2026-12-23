# kitten_import

Turns Bruno, Postman and Insomnia collections into OpenAPI 3.1 documents. Every source is read into the model in
`src/collection.rs`, and `src/convert` is the only code that writes OpenAPI. Sources are never changed and nothing in
them runs.

## Where collections come from

- **Bruno** has no command that lists or exports collections, so its files are read directly: the workspaces and
  collections named in `preferences.json`, `ui-state-snapshot.json` and each `workspace.yml`. Both formats on disk work:
  `.bru` files with `bruno.json`, and OpenCollection `.yml`, which Bruno has used by default since 3.1. Folders that no
  longer exist are counted, not listed.
- **Insomnia** keeps one JSON record per line in `insomnia.<Type>.db`. The last record with an `_id` wins, and deleted
  ones are dropped. Exports in format 4 (JSON) and 5 (YAML) also work. A design document that already holds an OpenAPI
  spec is opened as that spec.
- **Postman** collections come from its API or from an exported v2.0 or v2.1 file. The key is sent only to Postman's US or
  EU address, redirects are not followed, and the key is never stored.

## Conversion rules

| Source | OpenAPI |
|---|---|
| Collection name | `info.title` and `x-apikitten-name`. An OpenAPI document inside Insomnia gets only the second |
| Folder | Tag, with nested folders joined as `A / B` |
| Request | Operation with a summary, description and unique `operationId` |
| `:id` or `{{id}}` as a path segment | `{id}` with a path parameter |
| Address before the path, per environment | `servers`. An address without a value becomes a server variable |
| Query and headers | Parameters. Disabled ones are optional |
| JSON body | Example and an inferred schema. Comments, trailing commas and variables are accepted |
| Form, multipart, file, text, XML, GraphQL | The matching media type |
| Bearer, basic, API key, OAuth 2, digest | Security schemes, inherited from folders |
| Saved responses | Responses with examples |

- OpenAPI allows one operation per path and method. Requests that share both are joined: their parameters are combined and
  each body is kept as a named example. Paths that differ only in parameter names count as the same.
- OpenAPI also allows one query parameter per name, so only the first of several is kept.
- A disabled variable that repeats the one in the address becomes another server.
- Bodies over 256 KB or nested deeper than 48 levels are not kept as examples.
- gRPC, WebSocket, Socket.IO, scripts, tests and sign-in types OpenAPI can't describe are listed in the report instead.

## Secrets

Left out: sign-in values, variables marked secret, encrypted values, passwords in addresses, and any value whose name
looks like a credential. A last pass removes those values from the rest of the document. The report gives names and
places, never values.

What it can't do:

- A secret under an ordinary name, or inside free text, isn't recognized unless the same value is a known secret elsewhere.
- Values under 4 characters aren't searched for, and ones under 12 are removed only as whole words, so ordinary text
  survives.

## Limits

One file can be 64 MB, and one collection 256 MB, 20,000 files and 32 folders deep. Links to other folders aren't followed.
