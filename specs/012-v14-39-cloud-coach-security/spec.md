# Feature Specification: V14.39 Phase 3.1 — Cloud Coach security boundary

Branch: dev/v14.39-architecture-ui
Baseline: c832858846c8df81e47f8cd8f93f3787f065a1bd
Status: initial security slice; implementation and CI tracked separately.

## Threat model
The optional explicitly requested cloud coach is a network trust boundary.
The existing endpoint is fixed HTTPS and secrets are environment-only.
A large/untrusted response, malformed configuration, redirect, error body
or control characters can exceed the UI's needs or expose data. Treat all
remote text as untrusted display-only content. This slice does not claim
a verified exploit or defend against a compromised OS/environment.

## Requirements
- FR-001: Keep the fixed api.openai.com HTTPS endpoint, default certificate
  verification, environment-only credential, explicit Coach action and
  offline hint. No redirects, HTTP fallback or implicit provider endpoint.
  Preserve OS/environment proxy support; no new proxy configuration.
- FR-002: Accept only nonempty ASCII graphic API key values, up to 4096
  bytes, and model IDs of 1..256 ASCII alphanumeric/underscore/hyphen/
  dot/colon bytes. Use a sensitive Authorization header. Do not log or
  persist keys, headers, model errors or response bodies. No request
  when credentials/configuration are invalid.
- FR-003: Use 10-second connect and existing 30-second total request/body
  timeout. Return status-only diagnostics for non-success HTTP; do not
  read error bodies or retry automatically. Keep 800 completion tokens.
- FR-004: Reject declared response length over 65536 bytes; stream
  chunks into a bounded 65536-byte accumulation, checking before each
  append even when length is unknown. No unbounded response.json() or
  response.text(). This bounds application accumulation, not all TLS,
  network, allocator or parser memory.
- FR-005: Parse only bounded JSON, extract a nonempty text message,
  reject content over 12288 UTF-8 bytes or unexpected control characters
  (LF/TAB allowed). Do not execute text, commands or tool calls.
  Serialize only model, token limit, system instructions and the current
  board/rule/turn; no historical records, local files or credentials in
  the body. Reject malformed board/side values.
- FR-006: Retain TaskController IDs and ticket lifetime, stale-result
  filtering and shutdown drain. No new external API calls in tests.
  Use deterministic unit tests for key/model/header, request shape,
  exact/over-limit/unknown-length accumulation, invalid JSON/shape/text,
  HTTP status and fixed error messages.
- FR-007: No dependency, lockfile, engine, schema, version, CPU quota,
  PR, merge or release change. Real network and GUI UAT remain open.

## Acceptance
Exact-head locked strict Windows/Linux build/test/Clippy/Rustfmt, audit
and Gitleaks pass. Tests prove validation/accumulation policy in isolation,
not end-to-end TLS, proxy or actual API compatibility. Subsequent slices
review data paths, storage inputs, completion handling during write
failure and asynchronous persistence.
