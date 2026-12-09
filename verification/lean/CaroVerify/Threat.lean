import CaroVerify.Board

set_option warningAsError true

namespace CaroVerify.Threat

inductive Outcome where
  | ongoing | win | nonwin
  deriving DecidableEq, Repr

/-- Explicit game contract. Legal actions must be supplied by the game,
    never inferred from the untrusted certificate. -/
structure Game (State : Type) where
  outcome : State → Outcome
  attackerTurn : State → Bool
  legalMoves : State → List Nat
  step : State → Nat → State

inductive Certificate where
  | terminal
  | choose (move : Nat) (next : Certificate)
  | all (replies : List (Nat × Certificate))

/-- Canonical ordered defense coverage: no missing or extra entries.
    Labels must agree with the game's legal move list. -/
def checkAll (check : Nat → Certificate → Bool) :
    List Nat → List (Nat × Certificate) → Bool
  | [], [] => true
  | m :: ms, (q, c) :: cs =>
    decide (m = q) && (check m c && checkAll check ms cs)
  | _, _ => false

theorem check_all_exact (check : Nat → Certificate → Bool)
    (moves : List Nat) (replies : List (Nat × Certificate))
    (h : checkAll check moves replies = true) :
    replies.map Prod.fst = moves ∧
      ∀ m ∈ moves, ∃ c, check m c = true := by
  induction moves generalizing replies with
  | nil =>
    cases replies with
    | nil => simp
    | cons x xs => simp [checkAll] at h
  | cons m ms ih =>
    cases replies with
    | nil => simp [checkAll] at h
    | cons entry cs =>
      rcases entry with ⟨q, c⟩
      have hh : m = q ∧ check m c = true ∧ checkAll check ms cs = true := by
        simpa [checkAll] using h
      have ht := ih cs hh.2.2
      refine ⟨?_, ?_⟩
      · simp only [List.map_cons, Prod.fst]
        rw [ht.1, hh.1]
      · intro p hp
        simp only [List.mem_cons] at hp
        rcases hp with hp | hp
        · subst p
          exact ⟨c, hh.2.1⟩
        · exact ht.2 p hp

/-- The mathematical winning strategy, independent of certificate shape.
    Fuel counts remaining moves by both players. No vacuous AND win. -/
def canWinWithin (g : Game State) : Nat → State → Prop
  | 0, s => g.outcome s = .win
  | fuel + 1, s =>
    g.outcome s = .win ∨
      (g.outcome s = .ongoing ∧
        ((g.attackerTurn s = true ∧
          ∃ m, m ∈ g.legalMoves s ∧ canWinWithin g fuel (g.step s m)) ∨
         (g.attackerTurn s = false ∧ g.legalMoves s ≠ [] ∧
          ∀ m ∈ g.legalMoves s, canWinWithin g fuel (g.step s m))))

/-- Verify a supplied positive witness. No search, heuristic score,
    omitted defense, or non-winning terminal is trusted. -/
def verify (g : Game State) : Nat → State → Certificate → Bool
  | 0, s, .terminal => decide (g.outcome s = .win)
  | 0, _, _ => false
  | _ + 1, s, .terminal => decide (g.outcome s = .win)
  | fuel + 1, s, .choose m c =>
    decide (g.outcome s = .ongoing) &&
      (decide (g.attackerTurn s = true) &&
       (decide (m ∈ g.legalMoves s) && verify g fuel (g.step s m) c))
  | fuel + 1, s, .all replies =>
    decide (g.outcome s = .ongoing) &&
      (decide (g.attackerTurn s = false) &&
       (decide (g.legalMoves s ≠ []) &&
        checkAll (fun m c => verify g fuel (g.step s m) c) (g.legalMoves s) replies))

/-- Every accepted certificate proves a winning strategy in the declared
    game, against every legal defender action and within the fuel bound. -/
theorem verify_sound (g : Game State) (fuel : Nat) (s : State)
    (cert : Certificate) (h : verify g fuel s cert = true) :
    canWinWithin g fuel s := by
  induction fuel generalizing s cert with
  | zero =>
    cases cert with
    | terminal => simpa [verify, canWinWithin] using h
    | choose m c => simp [verify] at h
    | all replies => simp [verify] at h
  | succ fuel ih =>
    cases cert with
    | terminal =>
      exact Or.inl (by simpa [verify] using h)
    | choose m c =>
      have hh : g.outcome s = .ongoing ∧ g.attackerTurn s = true ∧
          m ∈ g.legalMoves s ∧ verify g fuel (g.step s m) c = true := by
        simpa [verify] using h
      exact Or.inr ⟨hh.1, Or.inl ⟨hh.2.1, m, hh.2.2.1,
        ih (g.step s m) c hh.2.2.2⟩⟩
    | all replies =>
      have hh : g.outcome s = .ongoing ∧ g.attackerTurn s = false ∧
          g.legalMoves s ≠ [] ∧
          checkAll (fun m c => verify g fuel (g.step s m) c)
            (g.legalMoves s) replies = true := by
        simpa [verify] using h
      have hc := check_all_exact _ _ _ hh.2.2.2
      apply Or.inr
      refine ⟨hh.1, Or.inr ⟨hh.2.1, hh.2.2.1, ?_⟩⟩
      intro m hm
      rcases hc.2 m hm with ⟨c, hv⟩
      exact ih (g.step s m) c hv

theorem terminal_requires_win (g : Game State) (fuel : Nat) (s : State) :
    verify g fuel s .terminal = true ↔ g.outcome s = .win := by
  cases fuel <;> simp [verify]

theorem zero_fuel_nonwin_rejected (g : Game State) (s : State)
    (c : Certificate) (h : g.outcome s ≠ .win) :
    verify g 0 s c = false := by
  cases c <;> simp [verify, h]

theorem empty_defense_rejected (g : Game State) (fuel : Nat) (s : State)
    (replies : List (Nat × Certificate)) (h : g.legalMoves s = []) :
    verify g (fuel + 1) s (.all replies) = false := by
  simp [verify, h]

inductive CheckStatus where
  | provenWin | rejectedCertificate | unknown
  deriving DecidableEq, Repr

/-- Rejected means this certificate failed; it never means a game loss.
    No supplied witness (including an exhausted solver) is unknown. -/
def classify (g : Game State) (fuel : Nat) (s : State) :
    Option Certificate → CheckStatus
  | none => .unknown
  | some c => if verify g fuel s c then .provenWin else .rejectedCertificate

theorem classified_proven_sound (g : Game State) (fuel : Nat) (s : State)
    (cert : Option Certificate) (h : classify g fuel s cert = .provenWin) :
    canWinWithin g fuel s := by
  cases cert with
  | none => simp [classify] at h
  | some c =>
    by_cases hv : verify g fuel s c = true
    · exact verify_sound g fuel s c hv
    · simp [classify, hv] at h

theorem absent_certificate_unknown (g : Game State) (fuel : Nat) (s : State) :
    classify g fuel s none = .unknown := rfl

/-- Free-rule reference board. The outcome invariant is established by
    replay from empty; arbitrary manufactured positions are not trusted. -/
structure FreePosition where
  board : Board
  toMove : Side
  result : Outcome

def freeLegalMoves (b : Board) : List Nat :=
  (List.range 225).filter fun m => basicLegal b m false

def initialFree : FreePosition := ⟨boardOf [], .x, .ongoing⟩

def nextSide : Side → Side
  | .x => .o
  | .o => .x

def freeStep (attacker : Side) (s : FreePosition) (m : Nat) : FreePosition :=
  if s.result = .ongoing ∧ basicLegal s.board m false = true then
    let b := s.board.setIfInBounds m s.toMove.code
    let result :=
      if winsAt b m s.toMove .free then
        if s.toMove = attacker then Outcome.win else Outcome.nonwin
      else if b.toList.all (fun x => x != 0) then Outcome.nonwin
      else Outcome.ongoing
    ⟨b, nextSide s.toMove, result⟩
  else s

def freeGame (attacker : Side) : Game FreePosition where
  outcome := fun s => s.result
  attackerTurn := fun s => decide (s.toMove = attacker)
  legalMoves := fun s => if s.result = .ongoing then freeLegalMoves s.board else []
  step := freeStep attacker

def replayFree (attacker : Side) (moves : List Nat) : Option FreePosition :=
  moves.foldl (fun state m => do
    let s ← state
    if s.result = .ongoing ∧ basicLegal s.board m false = true then
      some (freeStep attacker s m)
    else none) (some initialFree)

/-- Synthetic quiet-then-forcing tree: a defender has three legal replies,
    and all must have a winning continuation. Not a board VCT equivalence. -/
def threeReplyGame : Game Nat where
  outcome := fun s =>
    if 10 ≤ s then .win else if s = 9 then .nonwin else .ongoing
  attackerTurn := fun s => s != 1
  legalMoves := fun s =>
    if s = 0 then [5] else if s = 1 then [2, 3, 4]
    else if 2 ≤ s ∧ s ≤ 4 then [8] else []
  step := fun s m => if s = 0 ∧ m = 5 then 1 else
    if s = 1 then m else if m = 8 then 10 else 9

def threeReplyCertificate : Certificate :=
  .choose 5 (.all [(2, .choose 8 .terminal),
    (3, .choose 8 .terminal), (4, .choose 8 .terminal)])

#guard verify threeReplyGame 3 0 threeReplyCertificate
#guard !(verify threeReplyGame 2 0 threeReplyCertificate)
#guard !(verify threeReplyGame 3 0 (.choose 5 (.all [
  (2, .choose 8 .terminal), (4, .choose 8 .terminal)])))
#guard !(verify threeReplyGame 3 0 (.choose 5 (.all [
  (2, .choose 8 .terminal), (2, .choose 8 .terminal), (4, .choose 8 .terminal)])))
#guard !(verify threeReplyGame 3 0 (.all []))
#guard !(verify threeReplyGame 3 9 .terminal)
#guard !(verify threeReplyGame 3 8 (.all []))
#guard decide (classify threeReplyGame 3 0 none = .unknown)

end CaroVerify.Threat
