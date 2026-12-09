# Plan
Reuse the existing session, sandbox, provider configuration and typed plan
APIs. Share a small trusted fixture and use a constant negative mock router.
Positive and negative UAT use the real sandbox runtime only when an operator
explicitly invokes the example on Linux. Offline tests cover pre-execution
state and ticket creation. Live-provider example uses a fresh synthetic
session and distinct prepare/implement commands; no sandbox invocation.
Document evidence paths, failure recovery and pending release gates.
