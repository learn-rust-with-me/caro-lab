import Lean

set_option warningAsError true

namespace CaroVerify

inductive Rule where
  | free | blocked | exact | renju
  deriving DecidableEq, Repr

inductive Side where
  | x | o
  deriving DecidableEq, Repr

def Side.code : Side → Nat
  | .x => 1
  | .o => 2

def Side.opponent : Side → Nat
  | .x => 2
  | .o => 1

/-- Classify a maximal same-colour run. A board edge is not an opposing stone.
    Renju here means win detection only, not forbidden-move legality. -/
def runWins (rule : Rule) (side : Side) (n : Nat) (l r : Bool) : Bool :=
  match rule with
  | .free => decide (5 ≤ n)
  | .blocked => decide (n = 5) && !(l && r)
  | .exact => decide (n = 5)
  | .renju => match side with
    | .x => decide (n = 5)
    | .o => decide (5 ≤ n)

theorem free_iff (s : Side) (n : Nat) (l r : Bool) :
    runWins .free s n l r = true ↔ 5 ≤ n := by
  simp [runWins]

theorem exact_iff (s : Side) (n : Nat) (l r : Bool) :
    runWins .exact s n l r = true ↔ n = 5 := by
  simp [runWins]

theorem blocked_iff (s : Side) (n : Nat) (l r : Bool) :
    runWins .blocked s n l r = true ↔ n = 5 ∧ ¬ (l = true ∧ r = true) := by
  cases l <;> cases r <;> simp [runWins]

theorem both_ends_blocked (s : Side) (n : Nat) :
    runWins .blocked s n true true = false := by
  simp [runWins]

theorem renju_x_iff (n : Nat) (l r : Bool) :
    runWins .renju .x n l r = true ↔ n = 5 := by
  simp [runWins]

theorem renju_o_iff (n : Nat) (l r : Bool) :
    runWins .renju .o n l r = true ↔ 5 ≤ n := by
  simp [runWins]

theorem free_monotone (s : Side) (a b : Nat) (l r : Bool)
    (h : a ≤ b) (ha : runWins .free s a l r = true) :
    runWins .free s b l r = true :=
  (free_iff s b l r).2 (Nat.le_trans ((free_iff s a l r).1 ha) h)

-- Executable regression examples; they supplement, not replace, the theorems.
#guard runWins .blocked .x 5 false true
#guard !(runWins .blocked .x 6 false false)
#guard runWins .free .x 6 true true
#guard !(runWins .renju .x 6 false false)
#guard runWins .renju .o 6 false false

end CaroVerify
