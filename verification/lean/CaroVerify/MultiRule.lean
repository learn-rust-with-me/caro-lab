import CaroVerify.Vct
import CaroVerify.Renju

set_option warningAsError true

namespace CaroVerify.Threat

/-- Rule, attacker and opening restriction are fixed for the entire replay
    and certificate check. Swap2 opening protocol is deliberately separate. -/
structure RuleConfig where
  rule : Rule
  attacker : Side
  noCenter : Bool

/-- Use the independently modeled Renju forbidden moves for both actors.
    For other rules only basic legality constrains a move. -/
def ruleLegal (cfg : RuleConfig) (b : Board) (s : Side) (m : Nat) : Bool :=
  if cfg.rule = .renju then renjuLegal b m s.code cfg.noCenter
  else basicLegal b m cfg.noCenter

def ruleMoves (cfg : RuleConfig) (s : FreePosition) : List Nat :=
  if s.result = .ongoing then
    (List.range 225).filter fun m => ruleLegal cfg s.board s.toMove m
  else []

/-- The state layout is shared with the Free reference; its result is
    computed under cfg.rule, not copied from another game's replay. -/
def ruleStep (cfg : RuleConfig) (s : FreePosition) (m : Nat) : FreePosition :=
  if s.result = .ongoing ∧ ruleLegal cfg s.board s.toMove m = true then
    let b := s.board.setIfInBounds m s.toMove.code
    let result :=
      if winsAt b m s.toMove cfg.rule then
        if s.toMove = cfg.attacker then Outcome.win else Outcome.nonwin
      else if b.toList.all (fun x => x != 0) then Outcome.nonwin
      else Outcome.ongoing
    ⟨b, nextSide s.toMove, result⟩
  else s

def ruleGame (cfg : RuleConfig) : Game FreePosition where
  outcome := fun s => s.result
  attackerTurn := fun s => decide (s.toMove = cfg.attacker)
  legalMoves := ruleMoves cfg
  step := ruleStep cfg

def replayRules (cfg : RuleConfig) (moves : List Nat) : Option FreePosition :=
  moves.foldl (fun state m => do
    let s ← state
    if s.result = .ongoing ∧ ruleLegal cfg s.board s.toMove m = true then
      some (ruleStep cfg s m)
    else none) (some initialFree)

/-- Never substitute an empty/default board when replay rejects a prefix. -/
def verifyRuleReplay (cfg : RuleConfig) (moves : List Nat)
    (fuel : Nat) (policy : Policy) : Bool :=
  match replayRules cfg moves with
  | none => false
  | some s => verifyPolicy (ruleGame cfg) fuel s policy

theorem rule_moves_exact (cfg : RuleConfig) (s : FreePosition) (m : Nat) :
    m ∈ ruleMoves cfg s ↔
      s.result = .ongoing ∧ m < 225 ∧ ruleLegal cfg s.board s.toMove m = true := by
  by_cases h : s.result = .ongoing
  · simp [ruleMoves, h]
  · simp [ruleMoves, h]

theorem illegal_rule_step (cfg : RuleConfig) (s : FreePosition) (m : Nat)
    (h : ruleLegal cfg s.board s.toMove m = false) :
    ruleStep cfg s m = s := by
  simp [ruleStep, h]

theorem terminal_rule_step (cfg : RuleConfig) (s : FreePosition) (m : Nat)
    (h : s.result ≠ .ongoing) : ruleStep cfg s m = s := by
  simp [ruleStep, h]

theorem terminal_rule_moves (cfg : RuleConfig) (s : FreePosition)
    (h : s.result ≠ .ongoing) : ruleMoves cfg s = [] := by
  simp [ruleMoves, h]

theorem invalid_rule_replay_rejected (cfg : RuleConfig) (moves : List Nat)
    (fuel : Nat) (policy : Policy) (h : replayRules cfg moves = none) :
    verifyRuleReplay cfg moves fuel policy = false := by
  simp [verifyRuleReplay, h]

/-- Soundness is conditional on the independently declared rule game.
    A successful replay and bounded winning strategy must both exist. -/
theorem verify_rule_replay_sound (cfg : RuleConfig) (moves : List Nat)
    (fuel : Nat) (policy : Policy)
    (h : verifyRuleReplay cfg moves fuel policy = true) :
    ∃ s, replayRules cfg moves = some s ∧ canWinWithin (ruleGame cfg) fuel s := by
  cases hr : replayRules cfg moves with
  | none => simp [verifyRuleReplay, hr] at h
  | some s =>
    have hv : verifyPolicy (ruleGame cfg) fuel s policy = true := by
      simpa [verifyRuleReplay, hr] using h
    exact ⟨s, rfl, verify_policy_sound _ _ _ _ hv⟩

#guard !(verifyRuleReplay ⟨.free, .x, false⟩ [0,0] 1 (.attack [1] .terminal))
#guard !(replayRules ⟨.free, .x, true⟩ [112]).isSome
#guard (replayRules ⟨.free, .x, false⟩ [112]).isSome
#guard !(replayRules ⟨.renju, .x, false⟩ [111,0,113,14,97,210,127,224,112]).isSome

end CaroVerify.Threat
