import CaroVerify.Board

set_option warningAsError true

namespace CaroVerify

-- A finite board model. A window is a contiguous segment containing the move.
def offsetIndex (p : Nat) (d : Int × Int) (k : Int) : Option Nat :=
  let x := Int.ofNat (p % 15) + k * d.1
  let y := Int.ofNat (p / 15) + k * d.2
  if x < 0 ∨ y < 0 ∨ 15 ≤ x ∨ 15 ≤ y then none
  else some (y.toNat * 15 + x.toNat)

def windowsThrough (p : Nat) (d : Int × Int) (n : Nat) : List (List Nat) :=
  (List.range n).filterMap fun start =>
    let cells := (List.range n).filterMap fun k =>
      offsetIndex p d (Int.ofNat k - Int.ofNat start)
    if cells.length == n then some cells else none

def runAt (b : Board) (p : Nat) (d : Int × Int) : Nat :=
  let x := Int.ofNat (p % 15)
  let y := Int.ofNat (p / 15)
  1 + countDir b .x x y d.1 d.2 14 + countDir b .x x y (-d.1) (-d.2) 14

def overlineAt (b : Board) (p : Nat) : Bool :=
  directions.any fun d => decide (5 < runAt b p d)

-- Each pattern records the black stones and a single empty extension.
def pattern (b : Board) (n : Nat) (cells : List Nat) : Option (List Nat × Nat) :=
  let stones := cells.filter fun p => b[p]? == some 1
  let empty := cells.filter fun p => b[p]? == some 0
  match empty with
  | [q] => if stones.length == n then some (stones, q) else none
  | _ => none

def sameStones (a b : List Nat) : Bool :=
  a.length == b.length && a.all (fun p => b.contains p)

def distinctStones (xs : List (List Nat)) : List (List Nat) :=
  xs.foldl (fun acc s => if acc.any (sameStones s) then acc else s :: acc) []

def fourPatterns (b : Board) (p : Nat) (d : Int × Int) : List (List Nat × Nat) :=
  ((windowsThrough p d 5).filterMap (pattern b 4)).filter fun entry =>
    runAt (b.setIfInBounds entry.2 1) p d == 5

def fourCount (b : Board) (p : Nat) : Nat :=
  (distinctStones (directions.flatMap fun d =>
    (fourPatterns b p d).map Prod.fst)).length

-- For a contiguous four through p, a winning extension belongs to a unique
-- maximal five-window through p. Two different endpoints make a straight four.
def threeCandidates (b : Board) (p : Nat) : List (List Nat × Nat) :=
  directions.flatMap fun d =>
    ((windowsThrough p d 4).filterMap (pattern b 3)).filter fun entry =>
      let c := b.setIfInBounds entry.2 1
      !(winsAt c entry.2 .x .renju) &&
      runAt c p d == 4 &&
      decide (2 ≤ (fourPatterns c p d).length)

-- Structural fuel is a defensive bound. Each recursive candidate fills one
-- previously empty square. No claim of a proved fuel-completeness theorem yet.
def blackLegalFuel : Nat → Board → Nat → Bool
  | 0, _, _ => false
  | fuel + 1, b, p =>
    if !(basicLegal b p false) then false
    else
      let c := b.setIfInBounds p 1
      if winsAt c p .x .renju then true
      else if overlineAt c p then false
      else if 2 ≤ fourCount c p then false
      else
        let real := (threeCandidates c p).filter fun entry =>
          blackLegalFuel fuel c entry.2
        decide ((distinctStones (real.map Prod.fst)).length < 2)

def renjuLegal (b : Board) (p side : Nat) (nc : Bool) : Bool :=
  if side == 1 then basicLegal b p nc && blackLegalFuel 225 b p
  else if side == 2 then basicLegal b p nc
  else false

theorem renju_white_basic (b : Board) (p : Nat) (nc : Bool) :
    renjuLegal b p 2 nc = basicLegal b p nc := by
  simp [renjuLegal]

theorem renju_zero_invalid (b : Board) (p : Nat) (nc : Bool) :
    renjuLegal b p 0 nc = false := by
  simp [renjuLegal]

theorem black_exact_priority (fuel : Nat) (b : Board) (p : Nat)
    (hl : basicLegal b p false = true)
    (hw : winsAt (b.setIfInBounds p 1) p .x .renju = true) :
    blackLegalFuel (fuel + 1) b p = true := by
  simp [blackLegalFuel, hl, hw]

theorem black_overline_rejected (fuel : Nat) (b : Board) (p : Nat)
    (hl : basicLegal b p false = true)
    (hw : winsAt (b.setIfInBounds p 1) p .x .renju = false)
    (ho : overlineAt (b.setIfInBounds p 1) p = true) :
    blackLegalFuel (fuel + 1) b p = false := by
  simp [blackLegalFuel, hl, hw, ho]

theorem black_double_four_rejected (fuel : Nat) (b : Board) (p : Nat)
    (hl : basicLegal b p false = true)
    (hw : winsAt (b.setIfInBounds p 1) p .x .renju = false)
    (ho : overlineAt (b.setIfInBounds p 1) p = false)
    (hf : 2 ≤ fourCount (b.setIfInBounds p 1) p) :
    blackLegalFuel (fuel + 1) b p = false := by
  simp [blackLegalFuel, hl, hw, ho, hf]

def blackBoard (xs : List Nat) (os : List Nat := []) : Board :=
  boardOf ((xs.map fun p => (p, 1)) ++ (os.map fun p => (p, 2)))

-- Independent expected outcomes, not generated from Rust.
-- Exact-five precedence over a crossing overline.
#guard renjuLegal (blackBoard [108,109,110,111,37,52,67,82,97]) 112 1 false
#guard !(renjuLegal (blackBoard [107,108,109,110,111]) 112 1 false)
#guard !(renjuLegal (blackBoard [109,110,111,67,82,97]) 112 1 false)
#guard renjuLegal (blackBoard [109,110,111,67,82,97]) 112 2 false
#guard !(renjuLegal (blackBoard [111,113,97,127]) 112 1 false)
#guard !(renjuLegal (blackBoard [109,111,113,115]) 112 1 false)
#guard renjuLegal (blackBoard [109,110,111]) 112 1 false
-- Fake three: neither horizontal extension can make a straight four.
#guard renjuLegal (blackBoard [111,113,97,127] [109,115]) 112 1 false
-- Fake four: the horizontal extensions make six, not five.
#guard renjuLegal (blackBoard [107,109,110,111,114,67,82,97]) 112 1 false
#guard !(renjuLegal (blackBoard [112]) 112 1 false)
#guard !(renjuLegal (blackBoard []) 112 1 true)
#guard !(renjuLegal (blackBoard []) 225 1 false)

end CaroVerify
