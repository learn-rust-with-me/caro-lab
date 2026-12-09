# Plan: Task Controller

1. Verify exact HEAD and previous CI. Repair three reported Rustfmt
   differences in a separate commit; keep all strict gates.
2. Introduce task_controller.rs: private logical task state, lifecycle
   transitions and shared shutdown tracker. Keep history catalog state
   in its controller. Use independent coach request IDs with captured
   board epoch; retain current one-request-at-a-time behavior.
3. Extend shutdown.rs with WorkKind and coherent per-kind counts under
   a short mutex. Tickets remain owned by actual work, not just join
   handles. The UI shows outstanding kinds while closing. Keep no
   forced-exit timeout and existing final-save retry policy.
4. Route Game producer/consumer paths and view reads through task
   methods. Preserve existing message dispatch and persistence ordering.
   Add deterministic lifecycle tests and adapt prior integration tests.
5. Enable independent strict-source diagnostics for V14.39 without
   enabling V14.38 long-running workflows. Run exact-head locked CI.
6. Defer asynchronous I/O sequencing, coach transport hardening,
   desktop UAT and V14.38 integration to explicitly specified slices.
