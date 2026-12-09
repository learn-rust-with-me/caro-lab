import Aeneas
import CaroPrimitives

open Aeneas Aeneas.Std Result

set_option warningAsError true
set_option maxHeartbeats 2000000

namespace CaroAeneas

-- These theorems mention the generated Rust functions, not a Lean rewrite.
-- Scalar comparisons are the Aeneas ordered scalar operations.
theorem valid_side_spec (s : U8) :
    caro_primitives.valid_side s = ok (decide (s = 1#u8 ∨ s = 2#u8)) := by
  by_cases h1 : s = 1#u8 <;> by_cases h2 : s = 2#u8 <;>
    simp [caro_primitives.valid_side, *]

theorem board_in_bounds_spec (x y : I32) :
    caro_primitives.board_in_bounds x y =
      ok (decide (0#i32 ≤ x ∧ 0#i32 ≤ y ∧ x < 15#i32 ∧ y < 15#i32)) := by
  by_cases hx : 0#i32 ≤ x <;> by_cases hy : 0#i32 ≤ y <;>
    by_cases hxx : x < 15#i32 <;> by_cases hyy : y < 15#i32 <;>
    simp [caro_primitives.board_in_bounds, *]

theorem valid_index_spec (p : Usize) :
    caro_primitives.valid_index p = ok (decide (p < 225#usize)) := by
  first | rfl | simp [caro_primitives.valid_index]

theorem empty_cell_spec (c : U8) :
    caro_primitives.empty_cell c = ok (decide (c = 0#u8)) := by
  first | rfl | simp [caro_primitives.empty_cell]

theorem opening_center_spec (restricted : Bool) (p : Usize) :
    caro_primitives.opening_center restricted p =
      ok (restricted && decide (p = 112#usize)) := by
  cases restricted <;> simp [caro_primitives.opening_center]

theorem free_run_wins_spec (n : Usize) :
    caro_primitives.free_run_wins n = ok (decide (5#usize ≤ n)) := by
  first | rfl | simp [caro_primitives.free_run_wins]

theorem exact_run_wins_spec (n : Usize) :
    caro_primitives.exact_run_wins n = ok (decide (n = 5#usize)) := by
  first | rfl | simp [caro_primitives.exact_run_wins]

theorem blocked_run_wins_spec (n : Usize) (blocked : Bool) :
    caro_primitives.blocked_run_wins n blocked =
      ok (decide (n = 5#usize) && !blocked) := by
  by_cases h : n = 5#usize <;> cases blocked <;>
    simp [caro_primitives.blocked_run_wins, *]

theorem boardkey_cell_valid_spec (c : U8) :
    caro_primitives.boardkey_cell_valid c = ok (decide (c ≤ 2#u8)) := by
  first | rfl | simp [caro_primitives.boardkey_cell_valid]

theorem boardkey_word_index_spec (p : Usize) (h : p.val < 225) :
    caro_primitives.boardkey_word_index p ⦃ v =>
      v.val = p.val / 32 ∧ v.val < 8 ⦄ := by
  unfold caro_primitives.boardkey_word_index
  step* <;> scalar_tac

theorem boardkey_shift_spec (p : Usize) :
    caro_primitives.boardkey_shift p ⦃ v =>
      v.val = 2 * (p.val % 32) ∧ v.val ≤ 62 ⦄ := by
  unfold caro_primitives.boardkey_shift
  step* <;> scalar_tac

end CaroAeneas

#print axioms CaroAeneas.valid_side_spec
#print axioms CaroAeneas.board_in_bounds_spec
#print axioms CaroAeneas.valid_index_spec
#print axioms CaroAeneas.empty_cell_spec
#print axioms CaroAeneas.opening_center_spec
#print axioms CaroAeneas.free_run_wins_spec
#print axioms CaroAeneas.exact_run_wins_spec
#print axioms CaroAeneas.blocked_run_wins_spec
#print axioms CaroAeneas.boardkey_cell_valid_spec
#print axioms CaroAeneas.boardkey_word_index_spec
#print axioms CaroAeneas.boardkey_shift_spec
