import CaroVerify.MultiRule

set_option warningAsError true

namespace CaroVerify.Threat

/-- The root is supplied separately from the continuation. A successful
    check cannot silently substitute a different engine move. -/
def verifyEngineMove (cfg : RuleConfig) (history : List Nat)
    (candidate fuel : Nat) (continuation : Policy) : Bool :=
  verifyRuleReplay cfg history fuel (.attack [candidate] continuation)

theorem verify_engine_move_sound (cfg : RuleConfig) (history : List Nat)
    (candidate fuel : Nat) (continuation : Policy)
    (h : verifyEngineMove cfg history candidate (fuel + 1) continuation = true) :
    ∃ s, replayRules cfg history = some s ∧
      s.result = .ongoing ∧ s.toMove = cfg.attacker ∧
      candidate ∈ ruleMoves cfg s ∧
      canWinWithin (ruleGame cfg) fuel (ruleStep cfg s candidate) := by
  cases hr : replayRules cfg history with
  | none => simp [verifyEngineMove, verifyRuleReplay, hr] at h
  | some s =>
    have hv : verifyPolicy (ruleGame cfg) (fuel + 1) s
        (.attack [candidate] continuation) = true := by
      simpa [verifyEngineMove, verifyRuleReplay, hr] using h
    have hh : s.result = .ongoing ∧ s.toMove = cfg.attacker ∧
        candidate ∈ ruleMoves cfg s ∧
        verifyPolicy (ruleGame cfg) fuel (ruleStep cfg s candidate) continuation = true := by
      simpa [verifyPolicy, someMove, ruleGame] using hv
    exact ⟨s, rfl, hh.1, hh.2.1, hh.2.2.1,
      verify_policy_sound _ _ _ _ hh.2.2.2⟩

theorem zero_engine_fuel_rejected (cfg : RuleConfig) (history : List Nat)
    (candidate : Nat) (continuation : Policy) :
    verifyEngineMove cfg history candidate 0 continuation = false := by
  cases hr : replayRules cfg history <;>
    simp [verifyEngineMove, verifyRuleReplay, hr, verifyPolicy]

#guard !(verifyEngineMove ⟨.free, .x, false⟩ [0,0] 112 1 .terminal)
#guard !(verifyEngineMove ⟨.free, .x, false⟩ [] 112 0 .terminal)
#guard verifyEngineMove ⟨.free, .x, false⟩ [108,0,109,14,110,210,111,224] 112 1 .terminal
#guard !(verifyEngineMove ⟨.free, .x, false⟩ [108,0,109,14,110,210,111,224] 113 1 .terminal)

end CaroVerify.Threat
