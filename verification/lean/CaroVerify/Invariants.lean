import CaroVerify.Renju

set_option warningAsError true

namespace CaroVerify

/-- The termination measure counts empty cells rather than all cells. -/
def emptyCount (b : Board) : Nat := b.toList.count 0

theorem basic_legal_empty (b : Board) (p : Nat) (nc : Bool)
    (h : basicLegal b p nc = true) : b[p]? = some 0 := by
  by_cases he : b[p]? = some 0
  · exact he
  · simp [basicLegal, he] at h

private theorem count_zero_set (xs : List Nat) (p : Nat)
    (h : xs[p]? = some 0) :
    (xs.set p 1).count 0 + 1 = xs.count 0 := by
  induction xs generalizing p with
  | nil => simp at h
  | cons a xs ih =>
    cases p with
    | zero =>
      have ha : a = 0 := by simpa using h
      subst a
      simp
    | succ p =>
      have hp : xs[p]? = some 0 := by simpa using h
      have hs := ih p hp
      simp only [List.set_cons_succ, List.count_cons]
      omega

theorem empty_count_decreases (b : Board) (p : Nat)
    (h : basicLegal b p false = true) :
    emptyCount (b.setIfInBounds p 1) + 1 = emptyCount b := by
  have he : b.toList[p]? = some 0 := by
    simpa only [Array.getElem?_toList] using basic_legal_empty b p false h
  unfold emptyCount
  rw [Array.toList_setIfInBounds]
  exact count_zero_set b.toList p he

theorem empty_count_bound (b : Board) (h : b.size = 225) :
    emptyCount b ≤ 225 := by
  simpa [emptyCount, h] using
    (List.count_le_length (a := (0 : Nat)) (l := b.toList))

/-- Once fuel covers every empty cell, supplying additional fuel cannot
    change the result of the recursive black-legality model. -/
theorem black_fuel_stable (fuel : Nat) (b : Board) (p extra : Nat)
    (h : emptyCount b ≤ fuel) :
    blackLegalFuel (fuel + extra) b p = blackLegalFuel fuel b p := by
  induction fuel generalizing b p with
  | zero =>
    have hf : basicLegal b p false = false := by
      cases hl : basicLegal b p false with
      | false => rfl
      | true =>
        have hd := empty_count_decreases b p hl
        omega
    cases extra <;> simp [blackLegalFuel, hf]
  | succ fuel ih =>
    rw [Nat.succ_add]
    by_cases hl : basicLegal b p false = true
    · have hd := empty_count_decreases b p hl
      have hsmall : emptyCount (b.setIfInBounds p 1) ≤ fuel := by omega
      have hrec (entry : List Nat × Nat) :
          blackLegalFuel (fuel + extra) (b.setIfInBounds p 1) entry.2 =
          blackLegalFuel fuel (b.setIfInBounds p 1) entry.2 :=
        ih _ _ hsmall
      simp [blackLegalFuel, hl, hrec]
    · simp [blackLegalFuel, hl]

theorem fuel_225_sufficient (b : Board) (p extra : Nat) (h : b.size = 225) :
    blackLegalFuel (225 + extra) b p = blackLegalFuel 225 b p :=
  black_fuel_stable 225 b p extra (empty_count_bound b h)

theorem renju_legal_implies_basic (b : Board) (p side : Nat) (nc : Bool)
    (h : renjuLegal b p side nc = true) : basicLegal b p nc = true := by
  by_cases hx : side = 1
  · subst side
    simp [renjuLegal] at h
    exact h.1
  · by_cases ho : side = 2
    · subst side
      simpa [renjuLegal] using h
    · simp [renjuLegal, hx, ho] at h

theorem renju_legal_side (b : Board) (p side : Nat) (nc : Bool)
    (h : renjuLegal b p side nc = true) : side = 1 ∨ side = 2 := by
  by_cases hx : side = 1
  · exact Or.inl hx
  · by_cases ho : side = 2
    · exact Or.inr ho
    · simp [renjuLegal, hx, ho] at h

theorem black_double_three_rejected (fuel : Nat) (b : Board) (p : Nat)
    (hl : basicLegal b p false = true)
    (hw : winsAt (b.setIfInBounds p 1) p .x .renju = false)
    (ho : overlineAt (b.setIfInBounds p 1) p = false)
    (ht : 2 ≤ (distinctStones
      (((threeCandidates (b.setIfInBounds p 1) p).filter fun entry =>
        blackLegalFuel fuel (b.setIfInBounds p 1) entry.2).map Prod.fst)).length) :
    blackLegalFuel (fuel + 1) b p = false := by
  simp [blackLegalFuel, hl, hw, ho, ht]

end CaroVerify
