import CaroVerify.Transposition

set_option warningAsError true

namespace CaroVerify.PackedTable

open CaroVerify.Transposition

/-- Little-endian base-four digits model nonoverlapping two-bit fields. -/
def encodeDigits : List Nat → Nat
  | [] => 0
  | x :: xs => x + 4 * encodeDigits xs

def decodeDigits : Nat → Nat → List Nat
  | 0, _ => []
  | n + 1, word => word % 4 :: decodeDigits n (word / 4)

theorem digits_roundtrip (cells : List Nat) (h : ∀ x ∈ cells, x < 4) :
    decodeDigits cells.length (encodeDigits cells) = cells := by
  induction cells with
  | nil => rfl
  | cons x xs ih =>
    have hx := h x (by simp)
    have ht : ∀ y ∈ xs, y < 4 := fun y hy =>
      h y (List.mem_cons_of_mem _ hy)
    have hm : (x + 4 * encodeDigits xs) % 4 = x := by omega
    have hd : (x + 4 * encodeDigits xs) / 4 = encodeDigits xs := by omega
    simp [encodeDigits, decodeDigits, hm, hd, ih ht]

theorem digits_fit (cells : List Nat) (h : ∀ x ∈ cells, x < 4) :
    encodeDigits cells < 4 ^ cells.length := by
  induction cells with
  | nil => decide
  | cons x xs ih =>
    have hx := h x (by simp)
    have ht := ih (fun y hy => h y (List.mem_cons_of_mem _ hy))
    simp only [encodeDigits, List.length_cons, Nat.pow_succ]
    omega

def wordSizes : List Nat := [32,32,32,32,32,32,32,1]

def packChunks : List Nat → List Nat → List Nat
  | [], _ => []
  | n :: ns, cells => encodeDigits (cells.take n) :: packChunks ns (cells.drop n)

def unpackChunks : List Nat → List Nat → List Nat
  | n :: ns, w :: ws => decodeDigits n w ++ unpackChunks ns ws
  | _, _ => []

theorem chunk_roundtrip (sizes cells : List Nat)
    (hn : cells.length = sizes.sum) (hv : ∀ x ∈ cells, x < 4) :
    unpackChunks sizes (packChunks sizes cells) = cells := by
  induction sizes generalizing cells with
  | nil =>
    have he : cells = [] := List.length_eq_zero_iff.mp (by simpa using hn)
    subst cells
    rfl
  | cons n ns ih =>
    have hl : cells.length = n + ns.sum := by simpa using hn
    have htake : (cells.take n).length = n :=
      List.length_take_of_le (by omega)
    have hdrop : (cells.drop n).length = ns.sum := by
      rw [List.length_drop]
      omega
    have ht : ∀ x ∈ cells.take n, x < 4 := by
      intro x hx
      apply hv x
      rw [← List.take_append_drop n cells]
      exact List.mem_append.mpr (Or.inl hx)
    have hd : ∀ x ∈ cells.drop n, x < 4 := by
      intro x hx
      apply hv x
      rw [← List.take_append_drop n cells]
      exact List.mem_append.mpr (Or.inr hx)
    have hr := digits_roundtrip (cells.take n) ht
    rw [htake] at hr
    simp only [packChunks, unpackChunks, hr, ih _ hdrop hd]
    exact List.take_append_drop n cells

def validCells (cells : List Nat) : Bool :=
  (cells.length == 225) && cells.all (fun x => decide (x < 3))

def packBoard (cells : List Nat) : Option (List Nat) :=
  if validCells cells then some (packChunks wordSizes cells) else none

def unpackBoard (words : List Nat) : List Nat := unpackChunks wordSizes words

theorem pack_board_roundtrip (cells : List Nat) (h : validCells cells = true) :
    (packBoard cells).map unpackBoard = some cells := by
  have hh : cells.length = 225 ∧ ∀ x ∈ cells, x < 3 := by
    simpa [validCells, List.all_eq_true] using h
  have hr := chunk_roundtrip wordSizes cells
    (by simpa [wordSizes] using hh.1)
    (fun x hx => Nat.lt_trans (hh.2 x hx) (by decide))
  simp [packBoard, h, unpackBoard, hr]

theorem pack_board_injective (a b : List Nat)
    (ha : validCells a = true) (hb : validCells b = true)
    (he : packBoard a = packBoard b) : a = b := by
  have h1 := pack_board_roundtrip a ha
  have h2 := pack_board_roundtrip b hb
  rw [he] at h1
  exact Option.some.inj (h1.symm.trans h2)

theorem invalid_board_rejected (cells : List Nat) (h : validCells cells = false) :
    packBoard cells = none := by simp [packBoard, h]

def singletonBoard (p colour : Nat) : List Nat :=
  (List.range 225).map fun i => if i = p then colour else 0

structure Payload where
  words : List Nat
  side : Nat
  depth : Nat
  value : Int
  bound : TTBound
  best : Nat
  deriving DecidableEq, Repr

abbrev Slot := Option (Nat × Payload)

/-- Search the cyclic traversal sequence; stop at first empty or equal key.
    The list length bounds the number of probes. -/
def scan (key : Nat) : List Slot → Option (Nat × Slot)
  | [] => none
  | none :: _ => some (0, none)
  | some (k,e) :: tail =>
    if key = k then some (0, some (k,e))
    else (scan key tail).map fun (i,s) => (i+1,s)

/-- A returned slot exists and is either empty or has the requested key. -/
theorem scan_sound (key : Nat) (slots : List Slot) (i : Nat) (slot : Slot)
    (h : scan key slots = some (i,slot)) :
    slots[i]? = some slot ∧ (slot = none ∨ ∃ e, slot = some (key,e)) := by
  induction slots generalizing i slot with
  | nil => simp [scan] at h
  | cons hd tl ih =>
    cases hd with
    | none =>
      have he : (0, (none : Slot)) = (i,slot) :=
        Option.some.inj (by simpa only [scan] using h)
      cases he
      simp
    | some pair =>
      rcases pair with ⟨k,e⟩
      by_cases hk : key = k
      · subst k
        have he : (0, (some (key,e) : Slot)) = (i,slot) :=
          Option.some.inj (by simpa only [scan, if_pos rfl] using h)
        cases he
        simp
      · cases hs : scan key tl with
        | none => simp [scan, hk, hs] at h
        | some pair =>
          rcases pair with ⟨j,v⟩
          have he : (j+1,v) = (i,slot) := Option.some.inj
            (by simpa only [scan, if_neg hk, hs, Option.map] using h)
          cases he
          have hh := ih j v hs
          exact ⟨by simpa using hh.1, hh.2⟩

/-- Conditional lookup completeness: a key reachable through only occupied
    different-key slots is found at its exact offset. No empty-hole assumption
    is hidden in the theorem. -/
theorem scan_reaches (key : Nat) (prefix suffix : List Slot) (e : Payload)
    (h : ∀ s ∈ prefix, ∃ k v, s = some (k,v) ∧ key ≠ k) :
    scan key (prefix ++ some (key,e) :: suffix) =
      some (prefix.length, some (key,e)) := by
  induction prefix with
  | nil => simp [scan]
  | cons s ss ih =>
    obtain ⟨k,v,he,hk⟩ := h s (by simp)
    subst s
    have ht := ih (fun q hq => h q (List.mem_cons_of_mem _ hq))
    simp [scan, hk, ht, Nat.succ_eq_add_one]

def rotateSlots (key : Nat) (slots : List Slot) : List Slot :=
  let start := key % slots.length
  slots.drop start ++ slots.take start

def locateSlots (slots : List Slot) (key : Nat) : Option (Nat × Slot) :=
  (scan key (rotateSlots key slots)).map fun (offset, slot) =>
    ((key % slots.length + offset) % slots.length, slot)

def locateIndex (slots : List Slot) (key : Nat) : Option Nat :=
  (locateSlots slots key).map Prod.fst

def matchPayload (e : Payload) (words : List Nat) (side : Nat) : Option Payload :=
  if e.words = words ∧ e.side = side then some e else none

theorem payload_identity (e returned : Payload) (words : List Nat) (side : Nat)
    (h : matchPayload e words side = some returned) :
    returned = e ∧ returned.words = words ∧ returned.side = side := by
  by_cases hm : e.words = words ∧ e.side = side
  · have he : e = returned := by simpa [matchPayload, hm] using h
    subst returned
    exact ⟨rfl, hm⟩
  · simp [matchPayload, hm] at h

structure PackedTable where
  slots : List Slot
  limit : Nat
  len : Nat
  deriving DecidableEq

def slotCount (requested : Nat) : Nat :=
  let limit := min requested 32768
  if limit = 0 then 0 else 2 ^ (Nat.log2 (2 * limit - 1) + 1)

def emptyTable (requested : Nat) : PackedTable :=
  ⟨List.replicate (slotCount requested) none, min requested 32768, 0⟩

def getEntry (t : PackedTable) (key : Nat) (words : List Nat) (side : Nat) :
    Option Payload :=
  match locateSlots t.slots key with
  | some (_, some (_,e)) => matchPayload e words side
  | _ => none

def tableInsert (t : PackedTable) (key : Nat) (entry : Option Payload) : PackedTable :=
  if t.limit ≤ t.len then t
  else match entry, locateSlots t.slots key with
    | some e, some (i, old) =>
      ⟨t.slots.set i (some (key,e)), t.limit, t.len + (if old.isNone then 1 else 0)⟩
    | _, _ => t

theorem saturation_freezes (t : PackedTable) (key : Nat) (entry : Option Payload)
    (h : t.limit ≤ t.len) : tableInsert t key entry = t := by
  simp [tableInsert, h]

theorem invalid_entry_noop (t : PackedTable) (key : Nat) :
    tableInsert t key none = t := by
  by_cases h : t.limit ≤ t.len <;> simp [tableInsert, h]

theorem entry_count_bounded (t : PackedTable) (key : Nat) (entry : Option Payload)
    (h : t.len ≤ t.limit) : (tableInsert t key entry).len ≤ t.limit := by
  by_cases hf : t.limit ≤ t.len
  · simpa [tableInsert, hf] using h
  · cases entry with
    | none => simpa [tableInsert, hf] using h
    | some e =>
      cases hl : locateSlots t.slots key with
      | none => simpa [tableInsert, hf, hl] using h
      | some pair =>
        rcases pair with ⟨i,old⟩
        cases old <;> simp [tableInsert, hf, hl] <;> omega

def memoryAdmitted (capacity slotBytes : Nat) : Bool :=
  decide (capacity * slotBytes ≤ 8388608)

theorem admitted_memory_bound (capacity slotBytes : Nat)
    (h : memoryAdmitted capacity slotBytes = true) :
    capacity * slotBytes ≤ 8388608 := by
  simpa [memoryAdmitted] using h

def samplePayload : Payload := ⟨[1,0,0,0,0,0,0,0],1,3,10,.exact,112⟩

#guard packBoard (singletonBoard 31 2) == some [9223372036854775808,0,0,0,0,0,0,0]
#guard (packBoard (singletonBoard 224 3)).isNone
#guard slotCount 32768 == 65536
#guard slotCount 32769 == 65536
#guard locateIndex [none,none,none,some (7,samplePayload)] 11 == some 0
#guard decide (tableInsert (tableInsert (emptyTable 1) 0 (some samplePayload))
  2 (some samplePayload) = tableInsert (emptyTable 1) 0 (some samplePayload))

end CaroVerify.PackedTable
