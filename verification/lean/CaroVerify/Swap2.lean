import CaroVerify.Rules

set_option warningAsError true

namespace CaroVerify.Swap2

-- Numeric phase tags are the existing checkpoint protocol, not a UI state machine.
def validPhase (phase ply : Nat) : Bool :=
  match phase with
  | 0 => decide (ply < 3)
  | 1 => decide (ply = 3)
  | 2 => decide (3 ≤ ply ∧ ply < 5)
  | 3 => decide (ply = 5)
  | 4 => decide (3 ≤ ply)
  | _ => false

def actor (phase side firstColor : Nat) : Nat :=
  match phase with
  | 0 | 3 => 1
  | 1 | 2 => 2
  | _ => if side = firstColor then 1 else 2

def afterPlacement (phase ply : Nat) : Nat :=
  match phase, ply with
  | 0, 3 => 1
  | 2, 5 => 3
  | _, _ => phase

def chooseColor (phase color : Nat) : Option Nat :=
  if color = 1 ∨ color = 2 then
    match phase with
    | 1 => some (3 - color)
    | 3 => some color
    | _ => none
  else none

theorem opening_placement_valid (ply : Nat) (h : ply < 3) :
    validPhase (afterPlacement 0 (ply + 1)) (ply + 1) = true := by
  have hp : ply = 0 ∨ ply = 1 ∨ ply = 2 := by omega
  rcases hp with h0 | h1 | h2 <;> subst ply <;> decide

theorem extra_placement_valid (ply : Nat) (h₁ : 3 ≤ ply) (h₂ : ply < 5) :
    validPhase (afterPlacement 2 (ply + 1)) (ply + 1) = true := by
  have hp : ply = 3 ∨ ply = 4 := by omega
  rcases hp with h3 | h4 <;> subst ply <;> decide

theorem actor_range (phase side firstColor : Nat) :
    actor phase side firstColor = 1 ∨ actor phase side firstColor = 2 := by
  unfold actor
  split <;> simp <;> exact Classical.em _

theorem invalid_choice (phase color : Nat) (h₁ : color ≠ 1) (h₂ : color ≠ 2) :
    chooseColor phase color = none := by
  simp [chooseColor, h₁, h₂]

theorem direct_choice_complement (color : Nat) (h : color = 1 ∨ color = 2) :
    chooseColor 1 color = some (3 - color) := by
  simp [chooseColor, h]

theorem extra_choice_same (color : Nat) (h : color = 1 ∨ color = 2) :
    chooseColor 3 color = some color := by
  simp [chooseColor, h]

theorem playing_valid (ply : Nat) (h : 3 ≤ ply) :
    validPhase 4 ply = true := by
  simp [validPhase, h]

#guard afterPlacement 0 3 == 1
#guard actor 1 2 1 == 2
#guard chooseColor 1 1 == some 2
#guard actor 4 2 2 == 1
#guard afterPlacement 2 5 == 3
#guard actor 3 2 1 == 1
#guard chooseColor 3 2 == some 2
#guard chooseColor 2 1 == none

end CaroVerify.Swap2
