import Lean

set_option warningAsError true

namespace CaroVerify.Minimax

/-- A finite binary game tree. Internal nodes have exactly two legal
    actions; leaf utilities are exact mathematical integers. -/
inductive SearchTree where
  | leaf (utility : Int)
  | maximize (left right : SearchTree)
  | minimize (left right : SearchTree)
  deriving DecidableEq, Repr

def maxValue (a b : Int) : Int := if a < b then b else a

def minValue (a b : Int) : Int := if b < a then b else a

def treeValue : SearchTree → Int
  | .leaf v => v
  | .maximize l r => maxValue (treeValue l) (treeValue r)
  | .minimize l r => minValue (treeValue l) (treeValue r)

/-- False = left, true = right. Ties deterministically select left. -/
def rootChoice : SearchTree → Option Bool
  | .leaf _ => none
  | .maximize l r => if treeValue l < treeValue r then some true else some false
  | .minimize l r => if treeValue r < treeValue l then some true else some false

def child : SearchTree → Bool → Option SearchTree
  | .leaf _, _ => none
  | .maximize l _, false => some l
  | .maximize _ r, true => some r
  | .minimize l _, false => some l
  | .minimize _ r, true => some r

def selectedValue (t : SearchTree) : Option Int :=
  (rootChoice t).bind fun action => (child t action).map treeValue

/-- Independent game semantics: the maximizer can ensure a lower bound
    by selecting one action at max nodes, regardless of min choices. -/
def canForceAtLeast : SearchTree → Int → Prop
  | .leaf v, bound => bound ≤ v
  | .maximize l r, bound => canForceAtLeast l bound ∨ canForceAtLeast r bound
  | .minimize l r, bound => canForceAtLeast l bound ∧ canForceAtLeast r bound

/-- Dual guarantee for the minimizer. -/
def canForceAtMost : SearchTree → Int → Prop
  | .leaf v, bound => v ≤ bound
  | .maximize l r, bound => canForceAtMost l bound ∧ canForceAtMost r bound
  | .minimize l r, bound => canForceAtMost l bound ∨ canForceAtMost r bound

theorem force_at_least_iff (t : SearchTree) (bound : Int) :
    canForceAtLeast t bound ↔ bound ≤ treeValue t := by
  induction t with
  | leaf v => rfl
  | maximize l r ihl ihr =>
    simp only [canForceAtLeast, treeValue, ihl, ihr, maxValue]
    split
    · constructor
      · intro h
        rcases h with h | h <;> omega
      · intro h
        exact Or.inr h
    · constructor
      · intro h
        rcases h with h | h <;> omega
      · intro h
        exact Or.inl h
  | minimize l r ihl ihr =>
    simp only [canForceAtLeast, treeValue, ihl, ihr, minValue]
    split
    · constructor
      · intro h
        exact h.2
      · intro h
        exact ⟨by omega, h⟩
    · constructor
      · intro h
        exact h.1
      · intro h
        exact ⟨h, by omega⟩

theorem force_at_most_iff (t : SearchTree) (bound : Int) :
    canForceAtMost t bound ↔ treeValue t ≤ bound := by
  induction t with
  | leaf v => rfl
  | maximize l r ihl ihr =>
    simp only [canForceAtMost, treeValue, ihl, ihr, maxValue]
    split
    · constructor
      · intro h
        exact h.2
      · intro h
        exact ⟨by omega, h⟩
    · constructor
      · intro h
        exact h.1
      · intro h
        exact ⟨h, by omega⟩
  | minimize l r ihl ihr =>
    simp only [canForceAtMost, treeValue, ihl, ihr, minValue]
    split
    · constructor
      · intro h
        rcases h with h | h <;> omega
      · intro h
        exact Or.inr h
    · constructor
      · intro h
        rcases h with h | h <;> omega
      · intro h
        exact Or.inl h

theorem minimax_guarantees (t : SearchTree) :
    canForceAtLeast t (treeValue t) ∧ canForceAtMost t (treeValue t) :=
  ⟨(force_at_least_iff t _).2 (Int.le_refl _),
   (force_at_most_iff t _).2 (Int.le_refl _)⟩

theorem minimax_unique (t : SearchTree) (v : Int)
    (lower : canForceAtLeast t v) (upper : canForceAtMost t v) :
    treeValue t = v := by
  have hl := (force_at_least_iff t v).1 lower
  have hu := (force_at_most_iff t v).1 upper
  omega

/-- The reported choice, if any, resolves to a legal child of exact value. -/
theorem root_choice_sound (t : SearchTree) (action : Bool)
    (h : rootChoice t = some action) :
    ∃ c, child t action = some c ∧ treeValue c = treeValue t := by
  cases t with
  | leaf v => simp [rootChoice] at h
  | maximize l r =>
    by_cases hlt : treeValue l < treeValue r
    · simp [rootChoice, hlt] at h
      subst action
      exact ⟨r, rfl, by simp [treeValue, maxValue, hlt]⟩
    · simp [rootChoice, hlt] at h
      subst action
      exact ⟨l, rfl, by simp [treeValue, maxValue, hlt]⟩
  | minimize l r =>
    by_cases hlt : treeValue r < treeValue l
    · simp [rootChoice, hlt] at h
      subst action
      exact ⟨r, rfl, by simp [treeValue, minValue, hlt]⟩
    · simp [rootChoice, hlt] at h
      subst action
      exact ⟨l, rfl, by simp [treeValue, minValue, hlt]⟩

theorem selected_value_exact (t : SearchTree) :
    selectedValue t = (match t with
      | .leaf _ => none
      | _ => some (treeValue t)) := by
  cases t with
  | leaf v => rfl
  | maximize l r =>
    by_cases h : treeValue l < treeValue r <;>
      simp [selectedValue, rootChoice, child, treeValue, maxValue, h]
  | minimize l r =>
    by_cases h : treeValue r < treeValue l <;>
      simp [selectedValue, rootChoice, child, treeValue, minValue, h]

theorem max_tie_left (l r : SearchTree) (h : treeValue l = treeValue r) :
    rootChoice (.maximize l r) = some false := by
  simp [rootChoice, h]

theorem min_tie_left (l r : SearchTree) (h : treeValue l = treeValue r) :
    rootChoice (.minimize l r) = some false := by
  simp [rootChoice, h]

def hasLeafValue : SearchTree → Int → Prop
  | .leaf v, bound => v = bound
  | .maximize l r, bound => hasLeafValue l bound ∨ hasLeafValue r bound
  | .minimize l r, bound => hasLeafValue l bound ∨ hasLeafValue r bound

theorem minimax_attained_at_leaf (t : SearchTree) :
    hasLeafValue t (treeValue t) := by
  induction t with
  | leaf v => rfl
  | maximize l r ihl ihr =>
    simp only [hasLeafValue, treeValue, maxValue]
    split
    · exact Or.inr ihr
    · exact Or.inl ihl
  | minimize l r ihl ihr =>
    simp only [hasLeafValue, treeValue, minValue]
    split
    · exact Or.inr ihr
    · exact Or.inl ihl

private theorem max_value_comm (a b : Int) : maxValue a b = maxValue b a := by
  unfold maxValue
  split <;> split <;> omega

private theorem min_value_comm (a b : Int) : minValue a b = minValue b a := by
  unfold minValue
  split <;> split <;> omega

/-- Reverse the order at every internal node, not just the root. -/
def mirror : SearchTree → SearchTree
  | .leaf v => .leaf v
  | .maximize l r => .maximize (mirror r) (mirror l)
  | .minimize l r => .minimize (mirror r) (mirror l)

theorem mirror_value (t : SearchTree) : treeValue (mirror t) = treeValue t := by
  induction t with
  | leaf v => rfl
  | maximize l r ihl ihr =>
    simp only [mirror, treeValue, ihl, ihr]
    exact max_value_comm _ _
  | minimize l r ihl ihr =>
    simp only [mirror, treeValue, ihl, ihr]
    exact min_value_comm _ _

#guard treeValue (.maximize (.leaf (-3)) (.minimize (.leaf 5) (.leaf 2))) == 2
#guard rootChoice (.maximize (.leaf 7) (.leaf 7)) == some false
#guard rootChoice (.minimize (.leaf (-2)) (.leaf (-9))) == some true
#guard rootChoice (.leaf 0) == none
#guard selectedValue (.leaf 0) == none
#guard treeValue (mirror (.minimize (.leaf 3) (.leaf 5))) == 3

end CaroVerify.Minimax
