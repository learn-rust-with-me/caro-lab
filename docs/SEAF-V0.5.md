# SEAF v0.5.0 — AI Provider Engine

## Components
The standalone workspace crate seaf-ai-provider adds an async AiProvider trait,
task-based Router, strict Proposal JSON validation and an in-memory reservation
ledger. It does not give AI code execution, shell, Git, filesystem or deployment
permissions. The existing Caro production binary and SEAF evaluation gates are
unchanged. v0.6 can consume validated suggestions through its own policy.

| Provider | Transport |
|---|---|
| Mock | deterministic offline, synthetic usage |
| Ollama | local 127.0.0.1 /api/chat, non-streaming JSON |
| llama.cpp | local 127.0.0.1 /v1/chat/completions |
| OpenAI | fixed HTTPS /v1/chat/completions |
| Claude | fixed HTTPS /v1/messages, prompt JSON + local schema validation |
| Gemini | fixed HTTPS v1beta generateContent |
| MCP | fixed local /mcp, JSON-only 2026-07-28 seaf_propose gateway contract |

No remote MCP discovery, OAuth, SSE, older protocol revisions, tool listing,
sampling, elicitation or arbitrary tool invocation. A compatible trusted gateway
must be installed separately. It must expose the fixed seaf_propose tool with
arguments model, system, prompt, input_token_allowance, max_output_tokens,
returning result.structuredContent = {proposal: {title,rationale,change,tests,risks},
usage: {input_tokens,output_tokens}}. A plain ChatGPT login is not such a gateway.
MCP is treated as external-capable and requires consent and configured prices.
Loopback inference services must themselves be trusted not to forward data to
third parties; a loopback address does not prove offline inference.

## Run
From clean checkout:
```sh
cargo test --locked -p seaf-ai-provider --all-targets
cargo run --locked -p seaf-ai-provider --example provider_demo -- mock
cargo run --locked -p seaf-ai-provider --example provider_demo -- ollama qwen2.5:3b 11434
cargo run --locked -p seaf-ai-provider --example provider_demo -- llama-cpp local-model 8080
```
The last two commands require already running servers and installed compatible
models. Model names are examples, not recommendations or verified availability.
The demo sends only a synthetic benchmark prompt; it does not read source files.

For external routes explicitly set SEAF_ALLOW_EXTERNAL=1,
SEAF_INPUT_PRICE_MICROUSD_PER_MTOK, SEAF_OUTPUT_PRICE_MICROUSD_PER_MTOK,
SEAF_BUDGET_MICROUSD, and the respective OPENAI_API_KEY, ANTHROPIC_API_KEY,
or GEMINI_API_KEY in your environment, not source or command-line arguments.
Set rates from the applicable model's current pricing with conservative margins.
1 USD = 1000000 micro-USD. E.g. 2 USD/million tokens = 2000000 micro-USD/million.
Choose an available model supporting the request features; no default cloud model.
Run provider_demo -- openai MODEL, -- claude MODEL, -- gemini MODEL, or -- mcp MODEL PORT.
MCP gateway does not use a cloud API key in this client. The gateway's own
authentication and downstream consent are outside this crate.

## Safety and budgeting
One route per task; no automatic fallback or retries. Built-in HTTP clients
disable redirects and proxies, restrict local hosts to numeric loopback, use
fixed cloud HTTPS endpoints, mark auth headers sensitive, limit response body to
1 MiB and impose a configured timeout. No error response body or secret printed.
Only completed, non-tool, structurally valid proposals are returned. Malformed
JSON, unknown fields, duplicate fields, empty tests/risks or oversized strings
are rejected. Model output is untrusted data, never a command or approval.

The ledger reserves calls, input allowance, output tokens and price estimates
before transmission; usage refunds unused reservation on successful accounted
responses, even if proposal validation fails. Unknown usage, errors,
cancellation or token overrun keep the reservation and block that ledger.
Cached Claude input is counted conservatively; Gemini total minus prompt includes
reasoning tokens. The estimate is not a hard financial cap: token allowance is
a caller-configured estimate, model billing can differ, and in-memory state is
lost on process restart. Use provider account quotas and external monitoring.
No persistent cost ledger, tokenizer, current price fetch, hard CPU/RAM quota,
multi-process enforcement or inference server cancellation guarantee.

## Verification
Protocol docs: OpenAI Chat Completions, Anthropic Messages, Google Gemini
generateContent, Ollama API, llama.cpp server and MCP 2026-07-28 Streamable HTTP.
Unit tests use synthetic responses and a loopback test server only; no live
credentials or billable calls are needed. Live compatibility for individual
models/servers remains unverified. v0.5 uses existing workspace reqwest, serde,
serde_json and tokio versions; lockfile adds a local package entry only.
Exact-head locked CI must pass before merge.
