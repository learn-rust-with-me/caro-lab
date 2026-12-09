# Phase 6B.1 — Full-board Free VCT and shared-policy compression

Status: source candidate, not accepted CI evidence. Based on Phase 6A
repair 90b276a. Promotion requires exact CI for both candidates.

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
