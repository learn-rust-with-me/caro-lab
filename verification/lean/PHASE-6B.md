# Phase 6B.1 — Full-board Free VCT and shared-policy compression

Status: accepted and fast-forward promoted to integration/lean4 at a0ee5d5. Based on accepted Phase 6A repair 90b276a.

The policy is a shared continuation: attack menus are existential and
the defender operator quantifies over the complete legal list provided
by the game. Every defense is checked in its own successor state, even
when the same policy is shared. The kernel theorem verify_policy_sound
concludes canWinWithin without trusting a threat-reduction heuristic.
Policy rejection is not a loss proof. No cache or state merging.

The legal alternating prefix [111,0,113,14,97,210,127,224] yields
X to move on a 15x15 board. X at 112 creates two open threes but no
immediate winning move. The policy chooses a four extension from
[110,114,82,142] and a winning finish from
[109,110,114,115,67,82,142,157]. An independent directional JavaScript
enumeration found 216 first defenses and 46224 second defense edges
(216 * 214) in a selected five-ply strategy, including all off-threat
moves. An explicit tree of that strategy would contain 92882 nodes;
the shared policy contains six constructors and thirteen move
literals. This is structural compression, not a measured memory or
runtime claim. Verification still visits all required states.

Rust uses caro-core legal/win and enumerates coverage independently.
Lean replays the same prefix and independently verifies the policy.
The alternative prefix with O at 0,1,2,3 permits an O counterwin
at 4; the policy must reject. A reduced attack menu, short fuel,
illegal replay and false terminal are additional controls. Five
Rust tests and fourteen generated guards are required; cumulative
expected generated guards: 20966. Five additional fixed Lean guards
exercise the generic checker. No runtime dependencies or bot changes.

Limitations: constructed legal fixture, not an archived match or
exhaustive VCT solver; one positive five-ply board strategy, Free
only. No completeness, optimality, production Rust engine refinement,
arbitrary-board proof, or measured speedup. Theorem soundness is
relative to the supplied Game contract. Blocked/Exact/Renju and
production integration remain open. No master merge.

## Acceptance record
Exact source a0ee5d599f4177cbd9f11098eb5d12c9d61e241c:
Lean run 48266104732 and Rust run 48266104833 succeeded. Kernel build,
877 audited declarations, 20966 generated guards, five VCT Rust tests,
Linux/Windows workspace checks, dependency audit and Gitleaks passed.
Artifact 16265294025, 161616 bytes, reported digest
sha256:ee0cc671fee56c56842fbef5e8efc72c4c6a7ec0d39959fb7fc63328ad3a1f46.
Artifact metadata verified, not independently downloaded/hashed. UAT and
release packaging skipped by workflow conditions. Fast-forward promotion
verified at exact a0ee5d5; no force update or master merge.
