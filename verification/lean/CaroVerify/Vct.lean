import CaroVerify.Threat

set_option warningAsError true

namespace CaroVerify.Threat

/-- A shared continuation is checked afresh at every successor state.
    An attack menu is existential, a defense is universal over game legal
    moves. The policy cannot supply a reduced defense set. -/
inductive Policy where
  | terminal
  | attack (moves : List Nat) (next : Policy)
  | defend (next : Policy)

def someMove (check : Nat → Bool) : List Nat → Bool
  | [] => false
  | m :: ms => check m || someMove check ms

def everyMove (check : Nat → Bool) : List Nat → Bool
  | [] => true
  | m :: ms => check m && everyMove check ms

theorem some_move_sound (check : Nat → Bool) (moves : List Nat)
    (h : someMove check moves = true) :
    ∃ m, m ∈ moves ∧ check m = true := by
  induction moves with
  | nil => simp [someMove] at h
  | cons m ms ih =>
    have hh : check m = true ∨ someMove check ms = true := by
      simpa [someMove] using h
    rcases hh with hm | hs
    · exact ⟨m, List.mem_cons_self, hm⟩
    · rcases ih hs with ⟨q, hq, hc⟩
      exact ⟨q, List.mem_cons_of_mem _ hq, hc⟩

theorem every_move_sound (check : Nat → Bool) (moves : List Nat)
    (h : everyMove check moves = true) :
    ∀ m ∈ moves, check m = true := by
  induction moves with
  | nil =>
    intro m hm
    simp at hm
  | cons m ms ih =>
    have hh : check m = true ∧ everyMove check ms = true := by
      simpa [everyMove] using h
    intro q hq
    simp only [List.mem_cons] at hq
    rcases hq with hq | hq
    · subst q
      exact hh.1
    · exact ih hh.2 q hq

/-- No trusted compression heuristic, cache, or state equivalence.
    Each universal edge re-evaluates the shared policy on its own state. -/
def verifyPolicy (g : Game State) : Nat → State → Policy → Bool
  | 0, s, .terminal => decide (g.outcome s = .win)
  | 0, _, _ => false
  | _ + 1, s, .terminal => decide (g.outcome s = .win)
  | fuel + 1, s, .attack moves next =>
    decide (g.outcome s = .ongoing) &&
      (decide (g.attackerTurn s = true) &&
        (let legal := g.legalMoves s
         someMove (fun m => decide (m ∈ legal) &&
           verifyPolicy g fuel (g.step s m) next) moves))
  | fuel + 1, s, .defend next =>
    decide (g.outcome s = .ongoing) &&
      (decide (g.attackerTurn s = false) &&
       (decide (g.legalMoves s ≠ []) &&
        everyMove (fun m => verifyPolicy g fuel (g.step s m) next)
          (g.legalMoves s)))

/-- Compressed evidence has the same winning-strategy conclusion as
    explicit AND/OR evidence, for every Game and bounded horizon. -/
theorem verify_policy_sound (g : Game State) (fuel : Nat) (s : State)
    (policy : Policy) (h : verifyPolicy g fuel s policy = true) :
    canWinWithin g fuel s := by
  induction fuel generalizing s policy with
  | zero =>
    cases policy with
    | terminal => simpa [verifyPolicy, canWinWithin] using h
    | attack moves next => simp [verifyPolicy] at h
    | defend next => simp [verifyPolicy] at h
  | succ fuel ih =>
    cases policy with
    | terminal => exact Or.inl (by simpa [verifyPolicy] using h)
    | attack moves next =>
      have hh : g.outcome s = .ongoing ∧ g.attackerTurn s = true ∧
          someMove (fun m => decide (m ∈ g.legalMoves s) &&
            verifyPolicy g fuel (g.step s m) next) moves = true := by
        simpa [verifyPolicy] using h
      rcases some_move_sound _ _ hh.2.2 with ⟨m, _, hm⟩
      have hc : m ∈ g.legalMoves s ∧
          verifyPolicy g fuel (g.step s m) next = true := by
        simpa using hm
      exact Or.inr ⟨hh.1, Or.inl ⟨hh.2.1, m, hc.1,
        ih (g.step s m) next hc.2⟩⟩
    | defend next =>
      have hh : g.outcome s = .ongoing ∧ g.attackerTurn s = false ∧
          g.legalMoves s ≠ [] ∧
          everyMove (fun m => verifyPolicy g fuel (g.step s m) next)
            (g.legalMoves s) = true := by
        simpa [verifyPolicy] using h
      refine Or.inr ⟨hh.1, Or.inr ⟨hh.2.1, hh.2.2.1, ?_⟩⟩
      intro m hm
      exact ih (g.step s m) next (every_move_sound _ _ hh.2.2.2 m hm)

def immediateFreeWins (b : CaroVerify.Board) (s : CaroVerify.Side) : List Nat :=
  (freeLegalMoves b).filter fun m =>
    CaroVerify.winsAt (b.setIfInBounds m s.code) m s .free

def policyStatus (g : Game State) (fuel : Nat) (s : State) :
    Option Policy → CheckStatus
  | none => .unknown
  | some p => if verifyPolicy g fuel s p then .provenWin else .rejectedCertificate

theorem policy_status_sound (g : Game State) (fuel : Nat) (s : State)
    (policy : Option Policy) (h : policyStatus g fuel s policy = .provenWin) :
    canWinWithin g fuel s := by
  cases policy with
  | none => simp [policyStatus] at h
  | some p =>
    by_cases hv : verifyPolicy g fuel s p = true
    · exact verify_policy_sound g fuel s p hv
    · simp [policyStatus, hv] at h

#guard verifyPolicy threeReplyGame 3 0
  (.attack [5] (.defend (.attack [8] .terminal)))
#guard !(verifyPolicy threeReplyGame 2 0
  (.attack [5] (.defend (.attack [8] .terminal))))
#guard !(verifyPolicy threeReplyGame 3 0
  (.attack [] (.defend (.attack [8] .terminal))))
#guard !(verifyPolicy threeReplyGame 3 8 (.defend .terminal))
#guard decide (policyStatus threeReplyGame 3 0 none = .unknown)

end CaroVerify.Threat
