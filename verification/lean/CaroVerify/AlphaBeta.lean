import CaroVerify.Minimax

set_option warningAsError true

namespace CaroVerify.AlphaBeta

open CaroVerify.Minimax

/-- Fail-hard clipping. The correctness contract requires alpha ≤ beta. -/
def clip (a b v : Int) : Int :=
  if v ≤ a then a else if b ≤ v then b else v

theorem clip_range (a b v : Int) (h : a ≤ b) :
    a ≤ clip a b v ∧ clip a b v ≤ b := by
  unfold clip
  split
  · omega
  · split <;> omega

theorem clip_low (a b v : Int) (h : v ≤ a) : clip a b v = a := by
  simp [clip, h]

theorem clip_high (a b v : Int) (h : a ≤ b) (hv : b ≤ v) :
    clip a b v = b := by
  unfold clip
  split
  · omega
  · rw [if_pos hv]

theorem clip_exact (a b v : Int) (hl : a ≤ v) (hh : v ≤ b) :
    clip a b v = v := by
  unfold clip
  split
  · omega
  · split <;> omega

theorem clip_same (a v : Int) : clip a a v = a := by
  have h := clip_range a a v (by omega)
  omega

private theorem max_step (a b l r : Int) (h : a ≤ b) :
    (if b ≤ clip a b l then b else clip (clip a b l) b r) =
      clip a b (maxValue l r) := by
  by_cases he : a = b
  · subst b
    simp [clip_same]
  · by_cases hl : l ≤ a
    · rw [clip_low a b l hl, if_neg (show ¬ b ≤ a from by omega)]
      unfold maxValue
      split
      · rfl
      · rw [clip_low a b r (by omega), clip_low a b l hl]
    · by_cases hh : b ≤ l
      · rw [clip_high a b l h hh, if_pos (show b ≤ b from by omega)]
        have hm : b ≤ maxValue l r := by
          unfold maxValue
          split <;> omega
        exact (clip_high a b (maxValue l r) h hm).symm
      · have hm : clip a b l = l := clip_exact a b l (by omega) (by omega)
        rw [hm, if_neg hh]
        unfold maxValue
        split
        · unfold clip
          rw [if_neg (show ¬ r ≤ l from by omega),
            if_neg (show ¬ r ≤ a from by omega)]
        · rw [clip_low l b r (by omega), hm]

private theorem min_step (a b l r : Int) (h : a ≤ b) :
    (if clip a b l ≤ a then a else clip a (clip a b l) r) =
      clip a b (minValue l r) := by
  by_cases he : a = b
  · subst b
    simp [clip_same]
  · by_cases hl : l ≤ a
    · rw [clip_low a b l hl, if_pos (show a ≤ a from by omega)]
      have hm : minValue l r ≤ a := by
        unfold minValue
        split <;> omega
      exact (clip_low a b (minValue l r) hm).symm
    · by_cases hh : b ≤ l
      · rw [clip_high a b l h hh, if_neg (show ¬ b ≤ a from by omega)]
        unfold minValue
        split
        · rfl
        · rw [clip_high a b r h (by omega), clip_high a b l h hh]
      · have hm : clip a b l = l := clip_exact a b l (by omega) (by omega)
        rw [hm, if_neg hl]
        unfold minValue
        split
        · unfold clip
          rw [if_neg (show ¬ l ≤ r from by omega),
            if_neg (show ¬ b ≤ r from by omega)]
        · rw [clip_high a l r (by omega) (by omega), hm]

/-- Fail-hard value and actual leaf visits; a cutoff skips the right call. -/
def alphaBeta : SearchTree → Int → Int → Int × Nat
  | .leaf v, a, b => (clip a b v, 1)
  | .maximize l r, a, b =>
    let first := alphaBeta l a b
    if b ≤ first.1 then (b, first.2)
    else
      let next := alphaBeta r first.1 b
      (next.1, first.2 + next.2)
  | .minimize l r, a, b =>
    let first := alphaBeta l a b
    if first.1 ≤ a then (a, first.2)
    else
      let next := alphaBeta r a first.1
      (next.1, first.2 + next.2)

/-- Refinement: every finite binary tree, every ordered window. -/
theorem alpha_beta_clip (t : SearchTree) (a b : Int) (h : a ≤ b) :
    (alphaBeta t a b).1 = clip a b (treeValue t) := by
  induction t generalizing a b with
  | leaf v => rfl
  | maximize l r ihl ihr =>
    have hl := ihl a b h
    have hr := ihr (clip a b (treeValue l)) b (clip_range a b (treeValue l) h).2
    have hs := max_step a b (treeValue l) (treeValue r) h
    by_cases hc : b ≤ clip a b (treeValue l)
    · simpa only [alphaBeta, treeValue, hl, hc, if_true] using hs
    · simpa only [alphaBeta, treeValue, hl, hc, if_false, hr] using hs
  | minimize l r ihl ihr =>
    have hl := ihl a b h
    have hr := ihr a (clip a b (treeValue l)) (clip_range a b (treeValue l) h).1
    have hs := min_step a b (treeValue l) (treeValue r) h
    by_cases hc : clip a b (treeValue l) ≤ a
    · simpa only [alphaBeta, treeValue, hl, hc, if_true] using hs
    · simpa only [alphaBeta, treeValue, hl, hc, if_false, hr] using hs

theorem alpha_beta_range (t : SearchTree) (a b : Int) (h : a ≤ b) :
    a ≤ (alphaBeta t a b).1 ∧ (alphaBeta t a b).1 ≤ b := by
  rw [alpha_beta_clip t a b h]
  exact clip_range a b (treeValue t) h

theorem alpha_beta_exact (t : SearchTree) (a b : Int)
    (hl : a ≤ treeValue t) (hh : treeValue t ≤ b) :
    (alphaBeta t a b).1 = treeValue t := by
  rw [alpha_beta_clip t a b (by omega)]
  exact clip_exact a b (treeValue t) hl hh

/-- Endpoint results are bounds for strictly ordered windows only. -/
theorem fail_low_iff (t : SearchTree) (a b : Int) (h : a < b) :
    (alphaBeta t a b).1 = a ↔ treeValue t ≤ a := by
  rw [alpha_beta_clip t a b (by omega)]
  unfold clip
  split
  · omega
  · split <;> omega

theorem fail_high_iff (t : SearchTree) (a b : Int) (h : a < b) :
    (alphaBeta t a b).1 = b ↔ b ≤ treeValue t := by
  rw [alpha_beta_clip t a b (by omega)]
  unfold clip
  split
  · omega
  · split <;> omega

theorem interior_is_exact (t : SearchTree) (a b : Int)
    (hl : a < (alphaBeta t a b).1) (hh : (alphaBeta t a b).1 < b) :
    (alphaBeta t a b).1 = treeValue t := by
  have h : a ≤ b := by omega
  rw [alpha_beta_clip t a b h] at hl hh ⊢
  by_cases low : treeValue t ≤ a
  · rw [clip_low a b (treeValue t) low] at hl
    omega
  · by_cases high : b ≤ treeValue t
    · rw [clip_high a b (treeValue t) h high] at hh
      omega
    · exact clip_exact a b (treeValue t) (by omega) (by omega)

theorem alpha_beta_mirror_value (t : SearchTree) (a b : Int) (h : a ≤ b) :
    (alphaBeta (mirror t) a b).1 = (alphaBeta t a b).1 := by
  rw [alpha_beta_clip (mirror t) a b h, alpha_beta_clip t a b h, mirror_value]

def leafCount : SearchTree → Nat
  | .leaf _ => 1
  | .maximize l r => leafCount l + leafCount r
  | .minimize l r => leafCount l + leafCount r

/-- Actual leaf visits never exceed full evaluation, even on invalid windows. -/
theorem leaf_visit_bound (t : SearchTree) (a b : Int) :
    1 ≤ (alphaBeta t a b).2 ∧ (alphaBeta t a b).2 ≤ leafCount t := by
  induction t generalizing a b with
  | leaf v => simp [alphaBeta, leafCount]
  | maximize l r ihl ihr =>
    rcases ihl a b with ⟨hl1, hl2⟩
    rcases ihr (alphaBeta l a b).1 b with ⟨hr1, hr2⟩
    by_cases hc : b ≤ (alphaBeta l a b).1
    · simp only [alphaBeta, hc, if_true, leafCount]
      constructor <;> omega
    · simp only [alphaBeta, hc, if_false, leafCount]
      constructor <;> omega
  | minimize l r ihl ihr =>
    rcases ihl a b with ⟨hl1, hl2⟩
    rcases ihr a (alphaBeta l a b).1 with ⟨hr1, hr2⟩
    by_cases hc : (alphaBeta l a b).1 ≤ a
    · simp only [alphaBeta, hc, if_true, leafCount]
      constructor <;> omega
    · simp only [alphaBeta, hc, if_false, leafCount]
      constructor <;> omega

theorem max_cutoff_skips_right (l r : SearchTree) (a b : Int)
    (hc : b ≤ (alphaBeta l a b).1) :
    (alphaBeta (.maximize l r) a b).2 = (alphaBeta l a b).2 := by
  simp [alphaBeta, hc]

theorem min_cutoff_skips_right (l r : SearchTree) (a b : Int)
    (hc : (alphaBeta l a b).1 ≤ a) :
    (alphaBeta (.minimize l r) a b).2 = (alphaBeta l a b).2 := by
  simp [alphaBeta, hc]

theorem max_cutoff_sound (l r : SearchTree) (a b : Int) (h : a < b)
    (hc : b ≤ (alphaBeta l a b).1) : b ≤ treeValue (.maximize l r) := by
  have hr := (alpha_beta_range l a b (by omega)).2
  have he : (alphaBeta l a b).1 = b := by omega
  have hv := (fail_high_iff l a b h).1 he
  simp only [treeValue, maxValue]
  split <;> omega

theorem min_cutoff_sound (l r : SearchTree) (a b : Int) (h : a < b)
    (hc : (alphaBeta l a b).1 ≤ a) : treeValue (.minimize l r) ≤ a := by
  have hr := (alpha_beta_range l a b (by omega)).1
  have he : (alphaBeta l a b).1 = a := by omega
  have hv := (fail_low_iff l a b h).1 he
  simp only [treeValue, minValue]
  split <;> omega

#guard alphaBeta (.maximize (.leaf 9) (.leaf 100)) (-5) 5 == (5, 1)
#guard alphaBeta (.minimize (.leaf (-9)) (.leaf (-100))) (-5) 5 == (-5, 1)
#guard alphaBeta (.maximize (.leaf 5) (.minimize (.leaf 3) (.leaf 100))) (-100) 100 == (5, 2)
#guard alphaBeta (.leaf 9) 0 0 == (0, 1)
#guard alphaBeta (.leaf (-9)) (-4) 4 == (-4, 1)

end CaroVerify.AlphaBeta
