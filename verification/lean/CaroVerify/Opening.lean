import CaroVerify.Swap2

set_option warningAsError true

namespace CaroVerify.Swap2

/-- Typed opening protocol: invalid combinations of ply and phase are not
    representable. Play states are terminal for this opening-only machine. -/
inductive Opening where
  | firstX | firstO | secondX | chooseSecond | addO | addX | chooseFirst
  | play3X | play3O | play5X | play5O
  deriving DecidableEq, Repr

inductive Event where
  | place1X | place1O | place2X | place2O
  | secondChooseX | secondChooseO | requestPair
  | firstChooseX | firstChooseO
  deriving DecidableEq, Repr

def openingPhase : Opening → Nat
  | .firstX | .firstO | .secondX => 0
  | .chooseSecond => 1
  | .addO | .addX => 2
  | .chooseFirst => 3
  | _ => 4

def openingPly : Opening → Nat
  | .firstX => 0
  | .firstO => 1
  | .secondX => 2
  | .chooseSecond | .addO | .play3X | .play3O => 3
  | .addX => 4
  | _ => 5

def openingFirstColor : Opening → Option Nat
  | .play3X | .play5X => some 1
  | .play3O | .play5O => some 2
  | _ => none

def openingNextColor : Opening → Option Nat
  | .play3X | .play3O | .play5X | .play5O => some 2
  | _ => none

def eventActor : Event → Nat
  | .place1X | .place1O | .firstChooseX | .firstChooseO => 1
  | _ => 2

def isPlacement : Event → Bool
  | .place1X | .place1O | .place2X | .place2O => true
  | _ => false

def eventChoice : Event → Option Nat
  | .firstChooseX | .secondChooseX => some 1
  | .firstChooseO | .secondChooseO => some 2
  | _ => none

def openingStep : Opening → Event → Option Opening
  | .firstX, .place1X => some .firstO
  | .firstO, .place1O => some .secondX
  | .secondX, .place1X => some .chooseSecond
  | .chooseSecond, .secondChooseX => some .play3O
  | .chooseSecond, .secondChooseO => some .play3X
  | .chooseSecond, .requestPair => some .addO
  | .addO, .place2O => some .addX
  | .addX, .place2X => some .chooseFirst
  | .chooseFirst, .firstChooseX => some .play5X
  | .chooseFirst, .firstChooseO => some .play5O
  | _, _ => none

theorem opening_state_valid (s : Opening) :
    validPhase (openingPhase s) (openingPly s) = true := by
  cases s <;> decide

theorem accepted_event_actor (s : Opening) (e : Event) :
    match openingStep s e with
    | none => True
    | some _ => eventActor e = actor (openingPhase s) 2 1 := by
  cases s <;> cases e <;> first | exact True.intro | rfl | exact And.intro rfl rfl

theorem accepted_event_ply (s : Opening) (e : Event) :
    match openingStep s e with
    | none => True
    | some n => openingPly n = openingPly s + (if isPlacement e then 1 else 0) := by
  cases s <;> cases e <;> first | exact True.intro | rfl | exact And.intro rfl rfl

theorem accepted_placement_phase (s : Opening) (e : Event) :
    match openingStep s e with
    | none => True
    | some n =>
      if isPlacement e then openingPhase n = afterPlacement (openingPhase s) (openingPly n)
      else True := by
  cases s <;> cases e <;> first | exact True.intro | rfl | exact And.intro rfl rfl

theorem accepted_choice_color (s : Opening) (e : Event) :
    match openingStep s e, eventChoice e with
    | some n, some c =>
      openingFirstColor n = chooseColor (openingPhase s) c ∧ openingNextColor n = some 2
    | _, _ => True := by
  cases s <;> cases e <;> first | exact True.intro | rfl | exact And.intro rfl rfl

theorem playing_is_terminal (s : Opening) (e : Event) :
    openingPhase s = 4 → openingStep s e = none := by
  cases s <;> cases e <;> intro h <;> first | rfl | contradiction

#guard openingStep .firstX .place1O == none
#guard openingStep .chooseSecond .firstChooseX == none
#guard openingStep .addO .place2X == none
#guard openingStep .chooseFirst .requestPair == none
#guard openingStep .chooseSecond .secondChooseX == some .play3O
#guard openingStep .chooseFirst .firstChooseX == some .play5X

end CaroVerify.Swap2
