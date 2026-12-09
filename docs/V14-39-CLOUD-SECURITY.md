# V14.39 — Cloud Coach security boundary

## Scope and data flow

An explicit Coach button request sends the current 15x15 board, rule,
turn and first-center restriction, along with the configured model and
fixed coaching prompt, to https://api.openai.com/v1/chat/completions.
Offline Hint, ordinary bot play and self-play do not use this network
path. No history, session files or credentials are included in the
JSON body. The key is read from OPENAI_API_KEY and used only as a
sensitive Authorization header; the model comes from OPENAI_MODEL
(default gpt-4.1-mini). No key persistence or logging is added.

| Boundary | Policy |
|---|---|
| Transport | Fixed HTTPS URL; TLS validation retained; redirects disabled |
| Proxy | Existing OS/environment proxy behavior retained; trusted local environment assumption |
| Credential | Nonempty ASCII graphic, <=4096 bytes; sensitive header |
| Model | 1..256 ASCII alphanumeric, underscore, hyphen, dot or colon |
| Timeouts | 10s connect, 30s total request/body |
| Non-success HTTP | Numeric status only; no remote error body or automatic retry |
| Response | Declared length checked; streamed accumulation <=65536 bytes |
| Advice | Nonempty UTF-8 string <=12288 bytes; LF/TAB allowed, other controls rejected |
| Completion | Existing coach request ID and game epoch; stale result ignored |
| Execution | Text only, no tool execution, code evaluation or shell |

The byte cap limits accumulated application response data; it is not a
hard bound on HTTP chunks allocated by the transport, TLS buffers,
allocator overhead, or parsed JSON. There is no claim of secret
zeroization, protection from a compromised OS/proxy/environment, or
verification of the model's advice. Environment proxies may be used
as before; trust the machine configuration. The application does not
automatically follow a redirect or execute returned instructions.

## Verification

Eleven offline unit tests cover credential/header sensitivity, model
syntax, exact payload shape and board values, declared/unknown length,
cumulative and oversized chunks, valid UTF-8 text, invalid JSON/shape/
controls, advice/body caps, status-only errors. Tests use synthetic
credentials, no network or persisted data. Strict CI is required.
Live HTTPS/redirect/chunked transport, proxy compatibility and GUI
shutdown need authorized integration/UAT. Do not use real credentials
in logs, test fixtures or GitHub Actions.

## Follow-up security work

- Audit data root/relative record path handling, symlink and permissions.
- Validate persisted inputs and bound file reads where compatibility allows.
- Ensure completion messages are not lost during pending history failures.
- Specify serialized async persistence with drain acknowledgments and
  fault injection before changing I/O ordering.
- Review dependencies and reproducible package integrity at acceptance.

No new dependency or data format change. This is the first security
slice, not a comprehensive security certification.
