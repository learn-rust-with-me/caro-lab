# SEAF v0.5.0 — AI Provider Engine

Implement a unified async provider abstraction with mock, local Ollama and
llama.cpp, explicit cloud OpenAI/Claude/Gemini, and a restricted JSON MCP bridge.
Route by trusted task configuration; deny external transmission by default.
Reserve calls/tokens/cost before dispatch, settle reported usage, and fail closed
on unknown usage or cancellation. Use strict bounded JSON proposal schema and
no autonomous execution. Only existing workspace dependency versions; no
production integration or API calls in tests. Add docs and offline tests.

Acceptance requires locked Windows/Linux CI. Live provider acceptance is
separate and requires credentials, compatible models, servers and approval.
MCP is a limited gateway contract, not full protocol compatibility.
