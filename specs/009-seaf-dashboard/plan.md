# Plan

Add seaf-dashboard workspace binary; keep Caro production untouched. Parse bounded JSON on worker, reuse typed spec/implementation parsers and content hashes; never follow paths or execute code from evidence. Use shared Iced controls and design tokens. Add fixed fixture UAT with positive and expected-build-failure cases through existing sandbox API. Verify local dependency graph and unit tests through CI; real visual and runtime acceptance are separate. No automatic approval, Git writes, provider requests or production deployment.
