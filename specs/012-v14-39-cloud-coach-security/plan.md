# Plan: Cloud Coach hardening

1. Read exact HEAD, previous strict-source/verify logs and coach code.
   Apply three reported Rustfmt changes in a separate commit. Prior
   original_clippy_exit=0 does not prove strict test success.
2. Introduce private bounded configuration, request and response helpers
   and sanitized error variants in coach.rs. Build an HTTPS-only client,
   disable redirects, preserve TLS verification and proxy environment.
3. Bound response accumulation with content_length and chunk checks,
   validate JSON/content, and keep advice display-only. Preserve explicit
   request trigger and existing task lifetime.
4. Add offline deterministic tests and a threat-model/limits document;
   no live keys, network requests or fabricated end-to-end results.
5. Run strict CI on exact head; record pending desktop/API compatibility.
   Continue security path/storage review in the next slice.
