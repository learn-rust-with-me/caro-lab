# Plan

Add seaf-ai-provider as a standalone workspace member. Keep seaf-core and Caro
experiment policy independent from the AI layer. Implement typed task routes,
budget reservations, provider error categories, strict structured proposals and
a deterministic mock. Use reqwest with existing TLS feature set; fixed HTTPS
endpoints for cloud and loopback for local. Add provider-specific JSON codecs,
explicit external consent, no application/reqwest retry, bounded response,
credential-safe errors. MCP supports only the fixed modern JSON gateway tool.
Test local HTTP round trip/redirect refusal, fixtures, budgets, cancellation,
schema and denied cloud requests. No live network or merge. The local lockfile
graph edit must be verified by cargo metadata --locked in CI.
