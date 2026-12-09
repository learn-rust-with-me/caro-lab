# SEAF — persistent AI budget and local Git review

Prerequisite: production-readiness branch (PR #16), exact-head CI. This is
still release-candidate development. No automatic push, PR submission, merge,
deployment or release from generated candidates.

## Persistent budget ledger

One operator-created directory can be shared by multiple Evolution sessions
and the live-provider acceptance example. Use a trusted local filesystem,
private permissions and one canonical ledger for the intended budget period.
Do not create new ledgers as automatic refills or to evade unknown costs.

    cargo run --locked -p seaf-coding-agent --example budget_ledger -- init seaf-budget 100 2000000 0

Example: 100 calls, 2,000,000 tokens, 0 micro-USD (local model). For a billable
provider choose a positive total budget in micro-USD (1 USD = 1,000,000
micro-USD) and configure conservative provider prices, consent and credentials
as in SEAF-V0.5.md. No current prices are assumed.

Bash:

    export SEAF_BUDGET_LEDGER="$PWD/seaf-budget"
    export SEAF_AGENT_PROVIDER=ollama
    export SEAF_AGENT_MODEL=your-installed-model
    export SEAF_AGENT_TOKEN_BUDGET=120000

PowerShell:

    $env:SEAF_BUDGET_LEDGER = (Resolve-Path ./seaf-budget).Path

Existing real evolution prepare/implement and live_provider_acceptance commands
now require SEAF_BUDGET_LEDGER. The offline deterministic demo is unchanged.
SEAF_AGENT_TOKEN_BUDGET is a phase reservation, not a cumulative balance.
For cloud use SEAF_BUDGET_MICROUSD as the phase cost reservation, plus existing
operator-configured prices. Prepare reserves four calls, implement three.
The full requested phase hold must fit the remaining shared balance.

    cargo run --locked -p seaf-coding-agent --example budget_ledger -- status seaf-budget

Ledger writes a synced, bounded, SHA-256-linked intent before provider work.
Exclusive create-new event files serialize reservations across cooperating
processes. Known unused calls/tokens/cost are refunded at phase completion.
Failed requests with unknown usage retain the entire phase hold and freeze
the ledger. A crash, cancellation or failed settlement leaves a pending
reservation; no automatic replay, reset, top-up or refund. Preserve evidence
and reconcile charges out of band before approving a separately allocated
budget. Partial/corrupt journal fails closed; local trusted writers can
rewrite history, so anchor the head externally for independent integrity.
Unix directory sync is used; Windows directory fsync is not implemented.
No network-filesystem or hostile-writer guarantee, signed accounting, provider
invoice reconciliation, calendar reset or account-wide hard billing cap.
Max 2049 events (1024 reservations/settlements), one pending phase at a time.
Legacy proposal examples and direct library consumers remain in-memory unless
explicitly integrated with this ledger; this is not universal interception.

## Git Manager (local only; Linux)

Requires the completed Session Handoff stage (actual sandbox scan/build/test
commands and operator confirmation), a trusted immutable whole-tree export,
and a separate complete SHA-1 bare Git repository with files-backed refs,
no concurrent ref/config/object mutations or untrusted hooks/alternates.
Use Git 2.45+ with --show-ref-format support and verify /usr/bin/git.
Never use a live checkout, production bare repository, shallow/partial clone
or candidate-controlled repository. Prepare a local review repository from
a trusted local repo yourself, e.g.:

    git clone --bare --no-local -- /path/to/trusted/local/repo /path/to/review.git

The Git Manager does not clone or fetch. Git tree paths, modes and object IDs
must exactly match the reviewed export and proposed candidate. SHA-1 here
is Git object-ID compatibility, not proof of authenticity; separate SHA-256
bindings cover the reviewed export, candidate, plan and implementation.
Git repository and runtime configuration are trusted. No automatic
execution of generated code, checkout, filters, hooks, network, remote
credential use or arbitrary model commands. Fixed Git plumbing and a
new temporary index create candidate objects, commit and a new experimental
ref only. Use an isolated bare repository and do not mutate it concurrently.

    cargo run --locked -p seaf-coding-agent --example git_manager -- ticket run-01 trusted-export /path/to/review.git experiment-001

Review ticket SHA-256, actual patch, target repository, base and candidate
digests, session head and explicit experimental ref. Then confirm:

    cargo run --locked -p seaf-coding-agent --example git_manager -- commit run-01 trusted-export /path/to/review.git experiment-001 REVIEWED_TICKET_SHA git-handoff-001

The command verifies everything again, creates a new private evidence
directory and writes intent.json, index, objects.json and receipt.json.
Creates refs/heads/seaf/experiment/experiment-001 only, compare-and-create
with --no-deref. Existing refs and symbolic ref paths are rejected.
No master/main updates. A crash may leave unreachable Git objects or a
successfully created ref without receipt: investigate the exact recorded ref
and objects; never delete or auto-retry blindly. Commit is unsigned and local,
not an accepted upgrade. Human Git review and a protected external workflow
must handle any subsequent push/PR. No PR API or autonomous remote mutation.
Linux tests exercise local Git plumbing on synthetic data; actual Handoff to
Git acceptance remains separate until trusted sandbox UAT is completed.

## Next release gates
Exact-head CI, real Ubuntu image/runtime and live AI acceptance, GUI QA,
independent Caro held-out benchmark, protected remote PR workflow, signed
release and rollback verification. No production release or merge.
