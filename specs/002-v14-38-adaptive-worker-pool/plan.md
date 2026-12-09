# Plan: Adaptive Worker Pool

Reuse the existing fixed thread pool and coordinator. The admission
controller is a small state machine with injected Memory samples.
Store policy and telemetry in resources/admission.rs; reuse resources::sample.
Pool::take samples at bounded intervals and Pool::dispatch applies the
target before sending new jobs. Existing in-flight and completed buffers
remain valid after target falls. Keep current result-channel capacity,
order, stop token, worker checkpoints and coordinator-only writes.

Progress owns batch-scoped shared WorkerStats, with a mutex for coherent
snapshots. Pool publishes target/in-flight/buffered after each dispatch and
receipt, and clears live counts on teardown. GUI uses effective cap instead
of presenting a user preference as the live worker count.

Tests: pure sample sequences and a fake-channel Pool dispatch regression;
avoid host-dependent timing. Run workspace locked test and Clippy on both
platforms. CPU quota explicitly omitted per owner decision. Real memory
and throughput measurements deferred; admission is not an OS RAM limit.
