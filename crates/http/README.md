# kitten_http

Sends requests for API Kitten. These are the choices the code can't explain on its own.

- **Redirects are followed by hand.** reqwest's own policy keeps custom API key headers when the host changes. Here, leaving the origin drops `Authorization`, `Cookie`, headers from `Auth::Header`, any header whose name looks like a credential (`is_credential_name`, which ignores case and punctuation and is also what the app uses to keep values out of stored data), and query secrets echoed in `Location`. A move from `http` to `https` on the same host and default ports keeps them.
- **A redirect that can't be followed is the response.** When `Location` isn't a usable `http` or `https` address, such as `myapp://callback` at the end of an OAuth flow, the 3xx response itself is returned.
- **Responses are decompressed here, not by reqwest.** reqwest removes `Content-Encoding` and `Content-Length` when it decompresses, and the app shows every header. `max_body_bytes` counts decompressed bytes. `deflate` is accepted with and without its zlib wrapper, because servers send both; the low half of the first byte is 8 only when the wrapper is there.
- **`final_url` is safe to show and store.** Query auth values read `hidden` and user names and passwords are removed.

## Limits

- Header names arrive in lower case, and repeats are grouped by name.
- `reason` is the standard phrase for the status, not the one the server sent.
- Header values that aren't UTF-8 are read as Latin-1.
- Cookies set during a redirect chain are not carried to the next hop.
- A 307 or 308 redirect resends the body, even to another host.
- The system proxy settings apply.
- `to_curl` omits the default `User-Agent` and `Accept`, so curl sends its own.
