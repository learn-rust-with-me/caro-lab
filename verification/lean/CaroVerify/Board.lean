import CaroVerify.Rules

set_option warningAsError true

namespace CaroVerify

abbrev Board := Array Nat

def boardOf (stones : List (Nat × Nat)) : Board :=
  ((List.range 225).map fun p =>
    ((stones.find? (fun entry => entry.1 == p)).map Prod.snd).getD 0).toArray

def cellAt (b : Board) (x y : Int) : Option Nat :=
  if x < 0 ∨ y < 0 ∨ 15 ≤ x ∨ 15 ≤ y then none
  else b[y.toNat * 15 + x.toNat]?

def countDir (b : Board) (s : Side) (x y dx dy : Int) : Nat → Nat
  | 0 => 0
  | fuel + 1 =>
    if cellAt b (x + dx) (y + dy) == some s.code then
      1 + countDir b s (x + dx) (y + dy) dx dy fuel
    else 0

def directions : List (Int × Int) := [(1, 0), (0, 1), (1, 1), (1, -1)]

def winsDirection (b : Board) (s : Side) (r : Rule)
    (x y dx dy : Int) : Bool :=
  let left := countDir b s x y (-dx) (-dy) 14
  let right := countDir b s x y dx dy 14
  let l := Int.ofNat (left + 1)
  let k := Int.ofNat (right + 1)
  runWins r s (left + right + 1)
    (cellAt b (x - l * dx) (y - l * dy) == some s.opponent)
    (cellAt b (x + k * dx) (y + k * dy) == some s.opponent)

def winsAt (b : Board) (p : Nat) (s : Side) (r : Rule) : Bool :=
  if b.size ≠ 225 ∨ 225 ≤ p then false
  else if b[p]? = some s.code then
    directions.any fun d =>
      winsDirection b s r (Int.ofNat (p % 15)) (Int.ofNat (p / 15)) d.1 d.2
  else false

def basicLegal (b : Board) (p : Nat) (noCenter : Bool) : Bool :=
  if b.size ≠ 225 ∨ 225 ≤ p then false
  else if b[p]? = some 0 then
    !(noCenter && (p == 112) && b.toList.all (· == 0))
  else false

theorem out_of_bounds_illegal (b : Board) (p : Nat) (nc : Bool)
    (h : 225 ≤ p) : basicLegal b p nc = false := by
  simp [basicLegal, h]

theorem occupied_illegal (b : Board) (p stone : Nat) (nc : Bool)
    (h : b[p]? = some stone) (hs : stone ≠ 0) :
    basicLegal b p nc = false := by
  simp [basicLegal, h, hs]

theorem out_of_bounds_not_win (b : Board) (p : Nat) (s : Side) (r : Rule)
    (h : 225 ≤ p) : winsAt b p s r = false := by
  simp [winsAt, h]

-- Boundary and first-move expectations, independent of Rust output.
#guard basicLegal (boardOf []) 112 false
#guard !(basicLegal (boardOf []) 112 true)
#guard basicLegal (boardOf [(0, 1)]) 112 true
#guard !(basicLegal (boardOf [(112, 1)]) 112 false)
#guard winsAt (boardOf [(0, 1), (1, 1), (2, 1), (3, 1), (4, 1), (5, 2)]) 2 .x .blocked
#guard !(winsAt (boardOf [(0, 2), (1, 1), (2, 1), (3, 1), (4, 1), (5, 1), (6, 2)]) 3 .x .blocked)

end CaroVerify
