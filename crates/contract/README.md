# kitten_contract

JSON Schema, as OpenAPI 3.0 and 3.1 use it: checking values and responses, making examples and naming types.

## Why it behaves as it does

- Specs and bodies are untrusted, so checking stops after a fixed depth and a fixed amount of work. `validate` then adds a violation saying the check is incomplete, and `check_response` reports the body as skipped. Violations found before the limit are kept; anything after it is dropped, because a partly checked branch could produce a false failure.
- A schema that refers back to itself for the same value is assumed to match, which errs towards not reporting a failure.
- Patterns are ECMA regular expressions. Those the `regex` crate can't compile, such as lookarounds and backreferences, are ignored.
- `validate` doesn't know whether a value is a request or a response, so a missing property is accepted when it is `readOnly` or `writeOnly`. `check_response` only accepts missing `writeOnly` properties.
- With `nullable: true` in 3.0, `null` is accepted even when `enum` or `allOf` would reject it, which is what spec authors usually mean.
- A `HEAD` response never carries the body the spec describes, and may leave out `Content-Type` too, so neither is reported as missing.
- JSON nested deeper than `serde_json` reads into a value is valid, so its check is skipped instead of failed.
- `date-time` needs an offset, as RFC 3339 says. `time` accepts one but doesn't need it.

## Not covered

- `unevaluatedProperties`, `unevaluatedItems`, `$dynamicRef`, `$anchor`, `$id` and references to other files or URLs. They are ignored, and `check_response` reports the body as skipped when a reference can't be found.
- Response header values aren't checked against their schemas, only that required headers are there.
- Examples can't be made from an arbitrary `pattern`; only a literal start such as `^visit_` is used.
