# Phase 23 - exact-head offline runtime acceptance

Source under test: 17448762ed07d0f99552062cb90d3a7a89cf682b. This validation-only branch must not be merged
as a production change. The workflow checks out this exact source separately
from the harness, runs the existing locked SDK extraction and verification,
then builds reviewed CLI binaries with locked offline dependencies.

Acceptance cases:
- Separate-process evolution proposal and journal replay, premature handoff and stale head rejection, durable explicit rejection, unchanged source export.
- SDK per-application observation separation and duplicate rejection.
- Opaque test artifact signed trial with negative health, restoration of stable bytes, replay floor, new signed healthy trial, and invalid-signature rejection.

No real credentials, production keys, cloud provider calls, candidate
execution, deployment or application data. Only the result JSON is uploaded;
ephemeral test keys and stores stay in the disposable runner. A successful
run is synthetic offline process-level UAT, not independent security approval,
actual sandbox isolation, model quality, power-loss testing or release authority.
Podman availability may be recorded but no image is pulled or executed.
The real live-provider, sandbox, benchmark, GUI and live deployment UAT gates
remain as documented in SEAF-PRODUCTION-READINESS.md and SEAF-STABILIZATION.md.

Do not advance Integration PR #27 solely on the basis of this workflow.
