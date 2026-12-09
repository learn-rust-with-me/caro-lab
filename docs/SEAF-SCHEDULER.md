# SEAF phase 17 — Continuous Evolution Scheduler

Release-candidate implementation for Linux. An operator-managed timer invokes
a one-shot tick; no daemon, timer installation, remote scheduler or background
process is started by this change. It is bounded orchestration, not permission
for an AI to change its own scheduler policy.

## Scope and guarantees

- Fixed operator-enrolled queue (1–32 jobs); priority, earliest due time,
  deterministic tie-breaking and recovery-first ordering.
- One job per tick, max 1024 dispatches per scheduler instance, separate
  cap on plan attempts, no catch-up storms. A recurring reconcile is
  scheduled from completion time, not from the missed due time.
- A one-shot planning job uses an existing initialized Evolution session
  and immutable export, pins its exact initial session head, uses only
  Ollama or llama.cpp on 127.0.0.1, and reserves four calls and the configured
  phase token budget from a pre-existing shared ledger. No cloud/MCP,
  provider fallback, credential discovery, or automatic budget refill.
- Planning stops at Planned or ClarificationRequired, never confirms the
  plan or runs implementation, sandbox, Git, benchmark, release or update.
- Reconciliation calls the managed rollback store directly: expires or
  rejects corrupt trial slots and verifies stable bytes. It does not run,
  stop or restart a live application. No AI while an enrolled trial is
  pending, an enrolled stable artifact is corrupt, shared budget is blocked,
  or host MemAvailable is below the configured threshold.
- No cross-process concurrent dispatch from the same scheduler, exclusive
  OS lock. A SHA-256-linked claim is persisted before side effects. An
  unmatched claim, corrupt journal, failed dispatch, clock regression or
  unknown publication stops further automatic dispatch. Review the target
  session, ledger, and rollback store independently. Do not delete records
  or blindly repeat work.
- STOP is a durable one-way latch, set without the writer lock. It prevents
  future dispatches and is checked before each local HTTP call. It cannot
  revoke a request already sent or cancel an ongoing filesystem operation.
  A stopped/uncertain provider phase may leave the ledger frozen or pending.
  Do not delete STOP to resume; reconcile out of band and explicitly enroll
  a new bounded scheduler only after reviewing outstanding work.
- Trusted host, trusted clock, private local filesystem, immutable exports,
  operator and local model endpoint are assumed. Journals are not
  authenticated against hostile writers; anchor heads externally. The
  model service must be trusted, not a remote proxy. The scheduler does
  not enforce CPU/RAM limits on the independently running AI service;
  use service/VM resource limits and monitor it externally.

## 1. Prepare a policy

First use existing Evolution, Budget Ledger and Rollback Manager commands
to create the actual session, budget and store. Do not enroll production
secrets or a live mutable source checkout. Review source for secrets.
Run from a trusted source tree; build a release binary once.

    cargo test --locked -p seaf-coding-agent --all-targets
    cargo build --locked --release -p seaf-coding-agent --example evolution_scheduler

The following JSON is a schema example, not a live policy. Replace ALL paths,
the model with an installed trusted local model, and the session head with
the actual SHA-256 from evolution status. Set not_before to the desired
Unix timestamp. An old timestamp makes a job immediately due. Use canonical
absolute paths with no symlink aliases. Session, export, store, ledger and
scheduler writable directories must not overlap (multiple read-only exports
may be shared). Policy is immutable after init.

    {
      "max_dispatches": 128,
      "max_plan_attempts": 1,
      "min_available_mib": 2048,
      "ledger": "/srv/seaf/budget",
      "model": {
        "provider": "ollama",
        "model": "your-installed-model",
        "port": 11434,
        "phase_tokens": 100000,
        "input_allowance": 16384,
        "max_output": 2048,
        "request_seconds": 60
      },
      "jobs": [
        {
          "id": "caro-plan",
          "priority": 100,
          "not_before": 1,
          "action": {
            "kind": "prepare",
            "session": "/srv/seaf/sessions/run-01",
            "export": "/srv/seaf/exports/source-01",
            "session_head_sha256": "REPLACE_WITH_INITIAL_HEAD"
          }
        },
        {
          "id": "caro-health-reconcile",
          "priority": 100,
          "not_before": 1,
          "action": {
            "kind": "reconcile",
            "store": "/srv/seaf/artifact-store",
            "every_seconds": 60,
            "max_runs": 120
          }
        }
      ]
    }

provider is ollama or llama_cpp. Ports 1..65535. Request timeout 5..60s;
phase_tokens must cover all four maximum input/output reservations, at most
600000 tokens. Minimum free host memory 256..65536 MiB. Priority 0..100.
Recurring interval 30..86400 seconds; max_runs 1..1024. max_plan_attempts
may be zero (reconciliation only). A due recurring task precedes a due
planning task regardless of priority. Exhausted limits are terminal;
inspect status and renew explicitly after independent review. A plan
deferred for memory/budget/trial reasons consumes no dispatch. Enrollment
validates the exact initial session and source digest and existing stores.

## 2. Initialize and manually test

    cargo run --locked -p seaf-coding-agent --example evolution_scheduler -- init /srv/seaf/scheduler /srv/seaf/policy.json
    cargo run --locked -p seaf-coding-agent --example evolution_scheduler -- status /srv/seaf/scheduler
    cargo run --locked -p seaf-coding-agent --example evolution_scheduler -- tick /srv/seaf/scheduler

Inspect status after each tick. A healthy run may be idle, deferred, planned,
clarification, or reconciled. Exit 2 indicates a fault or unmatched claim.
Other nonzero exits indicate command/I/O/timeout failure. Never interpret
absence of output as success. The CLI uses a 300-second Tokio timeout
for the async phase, not an OS deadline for blocking filesystem work;
the external supervisor should impose a hard process timeout. Cancellation
after claim intentionally leaves unknown work pending. No automatic retries.
A completed result stores the target head or a bounded failure code, not
prompt text or keys.

## 3. Optional Ubuntu systemd user timer

See deploy/seaf-scheduler/ for example service/timer files. These are
templates, not installed services. Review actual absolute paths and account,
copy built binary to a trusted location, adapt the unit and run manually
before enabling. Use a dedicated unprivileged account, not root. The timer
runs one tick per minute, does not queue missed ticks after downtime,
and does not override any operator confirmation. Do not set restart=always.
Long ticks do not overlap under the same systemd unit/OS lock. If health
deadlines are shorter than timer cadence, use an appropriately reviewed
external health observer; this scheduler is not a real-time watchdog.

To stop automatic dispatch:

    cargo run --locked -p seaf-coding-agent --example evolution_scheduler -- stop /srv/seaf/scheduler

Disable the actual timer separately. Keep rollback safety available through
the existing rollback_manager reconcile STORE, which operates independently
of the scheduler's fault/stop/budget limits. Monitor systemd status and
bounded journal capacity externally. No automatically resumed trial,
deployment or arbitrary command execution is supported.

## Acceptance and limitations

Offline tests exercise due-time selection, recovery priority, recurring
timing, bounded one-shot planning through the real Session and Ledger with
mock provider, real managed-store reconciliation on synthetic artifacts,
exclusive lock, emergency stop, overlapping paths, unmatched claim, and
journal corruption. No new dependency or lockfile change. Exact-head CI
is required. Real Ubuntu timer, local provider, crash/power-loss acceptance,
independent benchmark and real application lifecycle are not yet verified.
Observation of application defects, dynamic task creation, autonomous
implementation/benchmark jobs, remote CI and signed release/rollback of live
applications are not automated here. No master merge or release.
