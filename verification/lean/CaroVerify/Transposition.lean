import CaroVerify.AlphaBeta
import Init.Data.BitVec.Lemmas

set_option warningAsError true

namespace CaroVerify.Transposition

open CaroVerify.Minimax CaroVerify.AlphaBeta

/-- SplitMix64 finalizer with exactly the wrapping arithmetic used in Rust. -/
def mix64 (x : BitVec 64) : BitVec 64 :=
  let a := x + 0x9e3779b97f4a7c15
  let b := (a ^^^ (a >>> 30)) * 0xbf58476d1ce4e5b9
  let c := (b ^^^ (b >>> 27)) * 0x94d049bb133111eb
  c ^^^ (c >>> 31)

def sideSalt (side : Nat) : BitVec 64 :=
  mix64 (BitVec.ofNat 64 (1000 + side))

def stoneSalt (p side : Nat) : BitVec 64 :=
  mix64 (BitVec.ofNat 64 (3 * p + side))

def stoneSalts (stones : List (Nat × Nat)) : List (BitVec 64) :=
  stones.map fun e => stoneSalt e.1 e.2

def xorFold (xs : List (BitVec 64)) (base : BitVec 64) : BitVec 64 :=
  xs.foldl (fun h v => h ^^^ v) base

/-- Canonical sparse list of occupied cells; callers supply unique indices.
    The algebraic statements below do not assert hash injectivity. -/
def hashBoard (stones : List (Nat × Nat)) (side : Nat) : BitVec 64 :=
  xorFold (stoneSalts stones) (sideSalt side)

def hashDelta (p side : Nat) : BitVec 64 :=
  sideSalt side ^^^ sideSalt (3 - side) ^^^ stoneSalt p side

def nextHash (key : BitVec 64) (p side : Nat) : BitVec 64 :=
  key ^^^ hashDelta p side

theorem xor_fold_seed (xs : List (BitVec 64)) (a b : BitVec 64) :
    xorFold xs (a ^^^ b) = a ^^^ xorFold xs b := by
  induction xs generalizing a b with
  | nil => rfl
  | cons x xs ih =>
    change xorFold xs ((a ^^^ b) ^^^ x) = a ^^^ xorFold xs (b ^^^ x)
    rw [BitVec.xor_assoc, ih]

theorem xor_fold_factor (xs : List (BitVec 64)) (a : BitVec 64) :
    xorFold xs a = a ^^^ xorFold xs 0 := by
  simpa using xor_fold_seed xs a (0 : BitVec 64)

theorem xor_fold_append_one (xs : List (BitVec 64)) (v base : BitVec 64) :
    xorFold (xs ++ [v]) base = xorFold xs base ^^^ v := by
  simp [xorFold, List.foldl_append]

/-- Adding one stone to the sparse sequence and changing turn agrees with
    the incremental hash, for every sequence and salt. For actual play,
    the move must also be legal and the cell previously empty. -/
theorem hash_append_stone (stones : List (Nat × Nat)) (p side : Nat) :
    hashBoard (stones ++ [(p, side)]) (3 - side) =
      nextHash (hashBoard stones side) p side := by
  have hm : stoneSalts (stones ++ [(p, side)]) =
      stoneSalts stones ++ [stoneSalt p side] := by simp [stoneSalts]
  unfold hashBoard
  rw [hm, xor_fold_append_one,
    xor_fold_factor (stoneSalts stones) (sideSalt (3 - side)),
    xor_fold_factor (stoneSalts stones) (sideSalt side)]
  unfold nextHash hashDelta
  calc
    _ = (sideSalt side ^^^ sideSalt side) ^^^
        ((sideSalt (3 - side) ^^^ xorFold (stoneSalts stones) 0) ^^^
          stoneSalt p side) := by simp
    _ = _ := by ac_rfl

/-- Apply exactly the same move delta again when undoing the placement. -/
theorem next_hash_involutive (key : BitVec 64) (p side : Nat) :
    nextHash (nextHash key p side) p side = key := by
  simp [nextHash, BitVec.xor_assoc]

inductive TTBound where
  | exact | lower | upper
  deriving DecidableEq, Repr

/-- Truth is the value of the same depth-limited tree in the same search
    context (root, rule, evaluator/profile, width and seed). -/
def boundValid (kind : TTBound) (stored truth : Int) : Prop :=
  match kind with
  | .exact => stored = truth
  | .lower => stored ≤ truth
  | .upper => truth ≤ stored

/-- Production search returns a fail-soft cached value, not a clipped
    endpoint. Non-cutting bounds must not be returned as exact values. -/
def probeBound (kind : TTBound) (stored a b : Int) : Option Int :=
  match kind with
  | .exact => some stored
  | .lower => if b ≤ stored then some stored else none
  | .upper => if stored ≤ a then some stored else none

structure ProbeKey where
  hash : BitVec 64
  stones : List (Nat × Nat)
  side : Nat
  depth : Nat
  deriving DecidableEq

/-- The actual table is root-local, so the search context is a precondition.
    Matching the 64-bit key alone is never sufficient for a cache hit. -/
def probe (stored query : ProbeKey) (kind : TTBound)
    (value a b : Int) : Option Int :=
  if stored = query then probeBound kind value a b else none

theorem probe_identity (stored query : ProbeKey) (kind : TTBound)
    (value a b returned : Int)
    (h : probe stored query kind value a b = some returned) :
    stored = query := by
  by_cases he : stored = query
  · exact he
  · simp [probe, he] at h

theorem collision_miss (stored query : ProbeKey) (kind : TTBound)
    (value a b : Int) (h : stored.stones ≠ query.stones) :
    probe stored query kind value a b = none := by
  have he : stored ≠ query := fun eq => h (congrArg ProbeKey.stones eq)
  simp [probe, he]

theorem side_miss (stored query : ProbeKey) (kind : TTBound)
    (value a b : Int) (h : stored.side ≠ query.side) :
    probe stored query kind value a b = none := by
  have he : stored ≠ query := fun eq => h (congrArg ProbeKey.side eq)
  simp [probe, he]

theorem depth_miss (stored query : ProbeKey) (kind : TTBound)
    (value a b : Int) (h : stored.depth ≠ query.depth) :
    probe stored query kind value a b = none := by
  have he : stored ≠ query := fun eq => h (congrArg ProbeKey.depth eq)
  simp [probe, he]

/-- A correctly classified fail-soft cache hit is observationally equal to
    exact evaluation after clipping to the requested ordered window. -/
theorem probe_bound_clip (kind : TTBound) (stored truth a b returned : Int)
    (hw : a ≤ b) (hv : boundValid kind stored truth)
    (hp : probeBound kind stored a b = some returned) :
    clip a b returned = clip a b truth := by
  cases kind with
  | exact =>
    change stored = truth at hv
    have he : stored = returned := by simpa [probeBound] using hp
    rw [← he, hv]
  | lower =>
    change stored ≤ truth at hv
    by_cases hc : b ≤ stored
    · have he : stored = returned := by simpa [probeBound, hc] using hp
      rw [← he, clip_high a b stored hw hc,
        clip_high a b truth hw (by omega)]
    · simp [probeBound, hc] at hp
  | upper =>
    change truth ≤ stored at hv
    by_cases hc : stored ≤ a
    · have he : stored = returned := by simpa [probeBound, hc] using hp
      rw [← he, clip_low a b stored hc, clip_low a b truth (by omega)]
    · simp [probeBound, hc] at hp

theorem cache_hit_correct (stored query : ProbeKey) (kind : TTBound)
    (value truth a b returned : Int)
    (hw : a ≤ b) (hv : boundValid kind value truth)
    (hp : probe stored query kind value a b = some returned) :
    stored = query ∧ clip a b returned = clip a b truth := by
  have he := probe_identity stored query kind value a b returned hp
  have hb : probeBound kind value a b = some returned := by
    simpa [probe, he] using hp
  exact ⟨he, probe_bound_clip kind value truth a b returned hw hv hb⟩

/-- Store classification uses the original window, with fail-low checked
    first exactly as in the existing Rust engine. Equal/reversed windows
    are not in the classification soundness theorem. -/
def classifyBound (a b value : Int) : TTBound :=
  if value ≤ a then .upper else if b ≤ value then .lower else .exact

theorem classify_reference_sound (t : SearchTree) (a b : Int) (hw : a < b) :
    boundValid (classifyBound a b (alphaBeta t a b).1)
      (alphaBeta t a b).1 (treeValue t) := by
  have hr := alpha_beta_range t a b (by omega)
  unfold classifyBound
  split
  · rename_i hl
    change treeValue t ≤ (alphaBeta t a b).1
    have he : (alphaBeta t a b).1 = a := by omega
    rw [he]
    exact (fail_low_iff t a b hw).1 he
  · rename_i hl
    split
    · rename_i hh
      change (alphaBeta t a b).1 ≤ treeValue t
      have he : (alphaBeta t a b).1 = b := by omega
      rw [he]
      exact (fail_high_iff t a b hw).1 he
    · rename_i hh
      change (alphaBeta t a b).1 = treeValue t
      exact interior_is_exact t a b (by omega) (by omega)

theorem reference_cache_reuse (t : SearchTree) (a b a' b' returned : Int)
    (hw : a < b) (hw' : a' ≤ b')
    (hp : probeBound (classifyBound a b (alphaBeta t a b).1)
      (alphaBeta t a b).1 a' b' = some returned) :
    clip a' b' returned = (alphaBeta t a' b').1 := by
  rw [alpha_beta_clip t a' b' hw']
  exact probe_bound_clip _ _ _ _ _ _ hw'
    (classify_reference_sound t a b hw) hp

#guard nextHash (nextHash (hashBoard [] 1) 112 1) 112 1 == hashBoard [] 1
#guard hashBoard [(112, 1)] 2 == nextHash (hashBoard [] 1) 112 1
#guard probeBound .lower 5 (-3) 5 == some 5
#guard probeBound .upper (-3) (-3) 5 == some (-3)
#guard probeBound .lower 4 (-3) 5 == none
#guard probe (⟨7, [(0,1)], 1, 2⟩ : ProbeKey)
  ⟨7, [(0,2)], 1, 2⟩ .exact 10 (-20) 20 == none

end CaroVerify.Transposition
