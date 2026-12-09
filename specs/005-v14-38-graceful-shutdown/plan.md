# Implementation Plan: Graceful Shutdown & Search Cancellation

Use Iced 0.13.1 window::close_requests, window::close and
Application::exit_on_close_request(false), verified against the tagged
iced source. Introduce shutdown.rs with RAII work tickets, requested
window ID, retry gate and close-issued flag. All GUI task producers
register before returning Task; blocking closure owns ticket until it
finishes (including unwind). Cloud coach owns its ticket until future
returns or is dropped. On close, intercept before pending-history or
confirmation guards, freeze clock, signal cancellation and suppress
ordinary messages. Tick polls drain and final saves. Display a dedicated
shutdown view; no new operations may start. A failed persistence attempt
keeps state in memory and retries after five seconds.

Retain existing process-exit-on-fatal-runtime-error policy; on normal
successful GUI close return normally after tracked work and saves.
Existing project lock remains held by main throughout. Reuse session
two-slot and history idempotent persistence, no schema or migration.
Control all bot search paths; cancellation is cooperative, not a
hard time guarantee. Existing pool Drop joins workers on cancellation.
Test lifecycle and cancellation with injected state rather than actual
OS window or sleeps; exercise real desktop at Phase 8.
Previous Phase 6 run failed four Rustfmt differences; fix separately.
No acceptance waiver and no new pull request.
