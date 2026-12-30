import Cinderblock.Items

/-! # Removal on disk

For graphs that do not fit in memory. They are in blocks on disk, and the cost is the number
of blocks read. Items are numbered in the order in which they were recorded, so
every basis uses only items with lower numbers.

The algorithm is a sweep: it goes through the affected items by number and never back.
The end of this file proves that no correct algorithm reads fewer blocks. -/

namespace Cinderblock.OnDisk

/-- The bases of each item. A number without bases is not in use. -/
abbrev Disk := Nat → List (List Nat)

/-- All `n` items on disk are valid, with all their bases. Void ones are removed. -/
structure WellFormed (n : Nat) (D : Disk) : Prop where
  size : ∀ x, n ≤ x → D x = []
  earlier : ∀ x r p, r ∈ D x → p ∈ r → p < x
  present : ∀ x r p, r ∈ D x → p ∈ r → D p ≠ []

/-- What is left of the graph when the items `asked` are removed. -/
def left (D : Disk) (asked : List Nat) : Graph Nat :=
  fun r => r.item ∉ asked ∧ r.inputs ∈ D r.item

/-- What the removal has to report. -/
def Voided (D : Disk) (asked : List Nat) (x : Nat) : Prop := D x ≠ [] ∧ ¬ Valid (left D asked) x

/-- Whether some basis of `x` uses `p`. The entry of `p` lists all such `x`. -/
def uses (D : Disk) (p x : Nat) : Bool := (D x).any (·.contains p)

theorem uses_iff {D : Disk} {p x : Nat} : uses D p x = true ↔ ∃ r, r ∈ D x ∧ p ∈ r := by
  simp [uses]

/-- An item that was not asked for, but loses a basis. -/
def Touched (D : Disk) (asked : List Nat) (x : Nat) : Prop :=
  x ∉ asked ∧ ∃ p, Voided D asked p ∧ uses D p x = true

theorem left_valid {D : Disk} {asked : List Nat} {x : Nat} : Valid (left D asked) x ↔
    x ∉ asked ∧ ∃ r, r ∈ D x ∧ ∀ p, p ∈ r → Valid (left D asked) p := by
  rw [valid_iff]
  constructor
  · rintro ⟨r, ⟨no, on⟩, rfl, all⟩
    exact ⟨no, r.inputs, on, all⟩
  · rintro ⟨no, r, on, all⟩
    exact ⟨⟨x, r⟩, ⟨no, on⟩, rfl, all⟩

/-! ## The sweep -/

/-- Whether an item that became void lists `x` as using it. -/
def pending (D : Disk) (void : List Nat) (x : Nat) : Bool := void.any fun p => uses D p x

/-- What becomes void among the items below a number. Item by
item, in order: one that was asked for becomes void. So does one that is pending, if each
of its bases uses a void item. Any other is not looked at. -/
def sweep (D : Disk) (asked : List Nat) : Nat → List Nat
  | 0 => []
  | x + 1 =>
    let void := sweep D asked x
    if x ∈ asked then
      if D x = [] then void else x :: void
    else if pending D void x && (D x).all (·.any (· ∈ void)) then x :: void
    else void

/-- The items that the sweep looks at, in this order. -/
def visits (D : Disk) (asked : List Nat) : Nat → List Nat
  | 0 => []
  | x + 1 => visits D asked x ++
      if x ∈ asked ∨ pending D (sweep D asked x) x = true then [x] else []

/-- The sweep reports exactly what becomes void. -/
theorem sweep_is_exact {n : Nat} {D : Disk} (v : WellFormed n D) (asked : List Nat) :
    ∀ k x, x ∈ sweep D asked k ↔ x < k ∧ Voided D asked x
  | 0, x => by simp [sweep]
  | k + 1, x => by
    have ih := sweep_is_exact v asked k
    have others : x ≠ k → (x < k + 1 ↔ x < k) := by omega
    -- Whether item `k` itself becomes void.
    have self : k ∈ sweep D asked (k + 1) ↔ Voided D asked k := by
      have fresh : k ∉ sweep D asked k := fun h => Nat.lt_irrefl k ((ih k).1 h).1
      simp only [sweep]
      by_cases ha : k ∈ asked
      · have down : ¬ Valid (left D asked) k := fun h => (left_valid.1 h).1 ha
        by_cases e : D k = [] <;> simp [ha, e, fresh, Voided, down]
      · simp only [ha, if_false]
        have low : ∀ r, r ∈ D k → ∀ p, p ∈ r →
            (p ∈ sweep D asked k ↔ ¬ Valid (left D asked) p) := fun r hr p hp =>
          ⟨fun h => ((ih p).1 h).2.2, fun h => (ih p).2 ⟨v.earlier k r p hr hp,
            v.present k r p hr hp, h⟩⟩
        have all_iff : ((D k).all (·.any (· ∈ sweep D asked k)) = true) ↔
            ¬ Valid (left D asked) k := by
          rw [left_valid]
          simp only [List.all_eq_true, List.any_eq_true, decide_eq_true_eq, not_and, not_exists]
          constructor
          · intro h _ r hr all
            obtain ⟨p, hp, hF⟩ := h r hr
            exact (low r hr p hp).1 hF (all p hp)
          · intro h r hr
            refine Classical.byContradiction fun none => h ha r hr fun p hp => ?_
            exact Classical.byContradiction fun hh => none ⟨p, hp, (low r hr p hp).2 hh⟩
        by_cases c : (pending D (sweep D asked k) k &&
            (D k).all (·.any (· ∈ sweep D asked k))) = true
        · rw [if_pos c]
          rw [Bool.and_eq_true] at c
          obtain ⟨p, -, hp⟩ := List.any_eq_true.1 c.1
          obtain ⟨r, hr, -⟩ := uses_iff.1 hp
          exact ⟨fun _ => ⟨List.ne_nil_of_mem hr, all_iff.1 c.2⟩, fun _ => .head _⟩
        · rw [if_neg c]
          refine ⟨fun h => (fresh h).elim, fun ⟨full, down⟩ => (c ?_).elim⟩
          rw [Bool.and_eq_true]
          refine ⟨?_, all_iff.2 down⟩
          obtain ⟨r, hr⟩ := List.exists_mem_of_ne_nil _ full
          obtain ⟨p, hp, hF⟩ := List.any_eq_true.1 (List.all_eq_true.1 (all_iff.2 down) r hr)
          exact List.any_eq_true.2 ⟨p, by simpa using hF, uses_iff.2 ⟨r, hr, hp⟩⟩
    by_cases e : x = k
    · subst e
      rw [self]
      exact ⟨fun h => ⟨Nat.lt_succ_self _, h⟩, fun h => h.2⟩
    · rw [others e, ← ih x]
      simp only [sweep]
      split
      · split <;> simp [e]
      · split <;> simp [e]

/-- It looks at the items asked for and those that lose a basis, and at no others. -/
theorem visits_iff {n : Nat} {D : Disk} (v : WellFormed n D) (asked : List Nat) :
    ∀ k x, x ∈ visits D asked k ↔ x < k ∧ (x ∈ asked ∨ Touched D asked x)
  | 0, x => by simp [visits]
  | k + 1, x => by
    have pend : pending D (sweep D asked k) k = true ↔
        ∃ p, Voided D asked p ∧ uses D p k = true := by
      simp only [pending, List.any_eq_true]
      constructor
      · rintro ⟨p, hp, hu⟩
        exact ⟨p, ((sweep_is_exact v asked k p).1 hp).2, hu⟩
      · rintro ⟨p, hp, hu⟩
        obtain ⟨r, hr, hpr⟩ := uses_iff.1 hu
        exact ⟨p, (sweep_is_exact v asked k p).2 ⟨v.earlier k r p hr hpr, hp⟩, hu⟩
    rw [visits, List.mem_append, visits_iff v asked k x]
    by_cases e : x = k
    · subst e
      by_cases a : x ∈ asked
      · simp [a]
      · by_cases t : pending D (sweep D asked x) x = true
        · simp [a, t, Touched, pend.1 t]
        · have none : ¬ ∃ p, Voided D asked p ∧ uses D p x = true := fun h => t (pend.2 h)
          simp only [a, t, Touched, none]
          simp
    · have : x < k + 1 ↔ x < k := by omega
      rw [this]
      split <;> simp [e]

theorem visits_in_order (D : Disk) (asked : List Nat) :
    ∀ k, (visits D asked k).Pairwise (· < ·) ∧ ∀ x, x ∈ visits D asked k → x < k
  | 0 => by simp [visits]
  | k + 1 => by
    have ih := visits_in_order D asked k
    rw [visits]
    split
    · refine ⟨List.pairwise_append.2 ⟨ih.1, by simp, ?_⟩, ?_⟩
      · intro a ha b hb
        rw [List.mem_singleton.1 hb]
        exact ih.2 a ha
      · intro x hx
        rcases List.mem_append.1 hx with h | h
        · exact Nat.lt_succ_of_lt (ih.2 x h)
        · rw [List.mem_singleton.1 h]; exact Nat.lt_succ_self k
    · simpa using ⟨ih.1, fun x h => Nat.lt_succ_of_lt (ih.2 x h)⟩

theorem visits_grow (D : Disk) (asked : List Nat) {k n : Nat} (h : k ≤ n) :
    ∀ i, i ∈ visits D asked k → i ∈ visits D asked n := by
  induction h with
  | refl => exact fun _ h => h
  | step _ ih => exact fun i h => by rw [visits]; exact List.mem_append.2 (.inl (ih i h))

/-! ## Blocks -/

/-- The blocks loaded for a sequence of accesses if memory holds a single block. -/
def loads : List Nat → List Nat
  | [] => []
  | [b] => [b]
  | b :: c :: l => if b = c then loads (c :: l) else b :: loads (c :: l)

theorem mem_loads {b : Nat} : ∀ {l : List Nat}, b ∈ loads l ↔ b ∈ l
  | [] => by simp [loads]
  | [c] => by simp [loads]
  | c :: d :: l => by
    rw [loads]
    split
    · next e => rw [mem_loads, e]; simp
    · rw [List.mem_cons, mem_loads, ← List.mem_cons]

/-- In order, each block is loaded once, although memory holds only one. -/
theorem loads_once : ∀ {l : List Nat}, l.Pairwise (· ≤ ·) → (loads l).Nodup
  | [], _ => by simp [loads]
  | [c], _ => by simp [loads]
  | c :: d :: l, h => by
    rw [List.pairwise_cons] at h
    rw [loads]
    split
    · exact loads_once h.2
    · next ne =>
      refine List.nodup_cons.2 ⟨fun m => ?_, loads_once h.2⟩
      have m := mem_loads.1 m
      have cd := h.1 d (.head _)
      rcases List.mem_cons.1 m with e | m
      · exact ne e
      · have := (List.pairwise_cons.1 h.2).1 c m
        omega

/-- The blocks that the sweep reads. `home` tells the block of each item. -/
def reads (home : Nat → Nat) (D : Disk) (asked : List Nat) (n : Nat) : List Nat :=
  loads ((visits D asked n).map home)

/-- In any other order it can be a load for each item. Here, items alternate between
two blocks. In order, there would be two loads. -/
def zigzag : Nat → List Nat
  | 0 => []
  | m + 1 => 0 :: 1 :: zigzag m

theorem order_matters : ∀ m, (loads (zigzag m)).length = 2 * m
  | 0 => rfl
  | 1 => rfl
  | m + 2 => by
    have := order_matters (m + 1)
    simp only [zigzag, loads] at this ⊢
    simp at this ⊢
    omega

/-! ## No algorithm reads less -/

/-- Any deterministic way to answer the removal `asked`. It may choose each block
depending on what it has read. All that is assumed: if two disks do not differ in any
block it reads, it gives the same answer, as it cannot tell them apart. Blocks that are
in memory already count as read. The block of an item has its bases, and the list of
all items that use it. -/
structure Algorithm (n : Nat) (home : Nat → Nat) where
  blocks : Disk → List Nat
  says : Disk → Nat → Prop
  blind : ∀ D D', WellFormed n D → WellFormed n D' →
    (∀ i, home i ∈ blocks D → D i = D' i ∧ ∀ x, uses D i x = uses D' i x) →
    ∀ x, says D x ↔ says D' x

def Algorithm.Correct {n : Nat} {home : Nat → Nat} (A : Algorithm n home)
    (asked : List Nat) : Prop := ∀ D, WellFormed n D → ∀ x, A.says D x ↔ Voided D asked x

/-- Whether an item is valid depends only on what is before it. -/
theorem valid_below {n : Nat} {D D' : Disk} (v : WellFormed n D) {asked : List Nat} {x : Nat}
    (same : ∀ i, i < x → D i = D' i) : ∀ i, i < x →
    Valid (left D asked) i → Valid (left D' asked) i := by
  intro i
  induction i using Nat.strongRecOn with
  | ind i ih =>
    intro hi h
    obtain ⟨no, r, hr, all⟩ := left_valid.1 h
    refine left_valid.2 ⟨no, r, same i hi ▸ hr, fun p hp => ?_⟩
    have lt := v.earlier i r p hr hp
    exact ih p lt (Nat.lt_trans lt hi) (all p hp)

/-- A disk with other bases for one item. -/
def change (D : Disk) (x : Nat) (rs : List (List Nat)) : Disk := fun i => if i = x then rs else D i

/-- Every correct algorithm has to read the block of every item that loses a basis.
Otherwise there is a disk that looks the same to it but has another answer: one with a
further basis if the item becomes void, and if it does not, one where all its
bases are needed together. Neither shows in any other item. -/
theorem must_read {n : Nat} {home : Nat → Nat} {A : Algorithm n home} {asked : List Nat}
    (right : A.Correct asked) {D : Disk} (v : WellFormed n D) {x : Nat}
    (t : Touched D asked x) : home x ∈ A.blocks D := by
  refine Classical.byContradiction fun unread => ?_
  obtain ⟨no, p, fp, up⟩ := t
  obtain ⟨r, hr, hpr⟩ := uses_iff.1 up
  have px : p < x := v.earlier x r p hr hpr
  have xn : x < n := Nat.lt_of_not_le fun h => by rw [v.size x h] at hr; cases hr
  -- What the two disks have in common.
  have trick : ∀ rs : List (List Nat), rs ≠ [] →
      (∀ q, (∃ s, s ∈ rs ∧ q ∈ s) ↔ ∃ s, s ∈ D x ∧ q ∈ s) →
      (Voided (change D x rs) asked x ↔ Voided D asked x) := by
    intro rs some same
    have other : ∀ i, i ≠ x → change D x rs i = D i := fun i h => by simp [change, h]
    have here : change D x rs x = rs := by simp [change]
    have v' : WellFormed n (change D x rs) := by
      refine ⟨fun i hi => ?_, fun i s q hs hq => ?_, fun i s q hs hq => ?_⟩
      · rw [other i (by omega)]; exact v.size i hi
      · by_cases e : i = x
        · subst e
          rw [here] at hs
          obtain ⟨s', hs', hq'⟩ := (same q).1 ⟨s, hs, hq⟩
          exact v.earlier i s' q hs' hq'
        · rw [other i e] at hs; exact v.earlier i s q hs hq
      · have : D q ≠ [] := by
          by_cases e : i = x
          · subst e
            rw [here] at hs
            obtain ⟨s', hs', hq'⟩ := (same q).1 ⟨s, hs, hq⟩
            exact v.present i s' q hs' hq'
          · rw [other i e] at hs; exact v.present i s q hs hq
        by_cases e : q = x
        · rw [e, here]; exact some
        · rw [other q e]; exact this
    have look := A.blind D (change D x rs) v v' (fun i hi => by
      have ne : i ≠ x := fun e => unread (e ▸ hi)
      refine ⟨(other i ne).symm, fun y => ?_⟩
      by_cases e : y = x
      · subst e
        rw [Bool.eq_iff_iff, uses_iff, uses_iff, here]
        exact (same i).symm
      · simp [uses, other y e]) x
    rw [← right _ v' x, ← right D v x]
    exact look.symm
  by_cases lost : Voided D asked x
  · -- It becomes void. With one more basis without inputs, it would not.
    have := (trick ([] :: D x) (by simp) (fun q => by simp)).2 lost
    exact this.2 (left_valid.2 ⟨no, [], by simp [change], by simp⟩)
  · -- It stays valid. If all its bases were one, it would not.
    refine lost ((trick [(D x).flatten] (by simp) (fun q => by simp [List.mem_flatten])).1 ?_)
    refine ⟨by simp [change], fun h => ?_⟩
    obtain ⟨-, s, hs, all⟩ := left_valid.1 h
    simp only [change, if_true, List.mem_singleton] at hs
    have hp := all p (hs ▸ List.mem_flatten.2 ⟨r, hr, hpr⟩)
    refine fp.2 ?_
    -- Below `x`, nothing has changed.
    have back : ∀ i, i < x → Valid (left (change D x [(D x).flatten]) asked) i →
        Valid (left D asked) i := by
      intro i
      induction i using Nat.strongRecOn with
      | ind i ih =>
        intro hi h
        obtain ⟨no, s, hs, all⟩ := left_valid.1 h
        have hs : s ∈ D i := by simpa [change, Nat.ne_of_lt hi] using hs
        refine left_valid.2 ⟨no, s, hs, fun q hq => ?_⟩
        have lt := v.earlier i s q hs hq
        exact ih q lt (Nat.lt_trans lt hi) (all q hq)
    exact back p px hp

theorem nodup_length_le {l m : List Nat} : l.Nodup → (∀ a, a ∈ l → a ∈ m) → l.length ≤ m.length := by
  induction l generalizing m with
  | nil => simp
  | cons a l ih =>
    intro once sub
    rw [List.nodup_cons] at once
    have ha := sub a (.head _)
    have := ih (m := m.erase a) once.2 fun b hb =>
      (List.mem_erase_of_ne (by rintro rfl; exact once.1 hb)).2 (sub b (.tail _ hb))
    rw [List.length_erase_of_mem ha] at this
    have := List.length_pos_of_mem ha
    simp only [List.length_cons]
    omega

/-- The sweep is optimal: on every disk, it reads at most as many blocks as any correct
algorithm, even one made for this disk, plus one for each item in the request. It needs
memory for a single block, and for the numbers of the items still to visit. The blocks
have to follow the order of the items, as they do when items are appended. -/
theorem sweep_is_optimal {n : Nat} {home : Nat → Nat} (ordered : ∀ i j, i ≤ j → home i ≤ home j)
    {A : Algorithm n home} {asked : List Nat} (right : A.Correct asked) {D : Disk}
    (v : WellFormed n D) :
    (reads home D asked n).length ≤ (A.blocks D).length + asked.length := by
  have sorted : ((visits D asked n).map home).Pairwise (· ≤ ·) := by
    rw [List.pairwise_map]
    exact (visits_in_order D asked n).1.imp fun h => ordered _ _ (Nat.le_of_lt h)
  have := nodup_length_le (m := A.blocks D ++ asked.map home) (loads_once sorted) fun b hb => by
    obtain ⟨x, hx, rfl⟩ := List.mem_map.1 (mem_loads.1 hb)
    rcases ((visits_iff v asked n x).1 hx).2 with h | h
    · exact List.mem_append.2 (.inr (List.mem_map.2 ⟨x, h, rfl⟩))
    · exact List.mem_append.2 (.inl (must_read right v h))
  simpa [reads] using this

/-- The sweep is itself such an algorithm, so the bound is about something that exists. -/
def sweepAlgorithm (n : Nat) (home : Nat → Nat) (asked : List Nat) : Algorithm n home where
  blocks D := reads home D asked n
  says D x := x ∈ sweep D asked n
  blind D D' _ _ same x := by
    have seen : ∀ i, i ∈ visits D asked n → D i = D' i ∧ ∀ y, uses D i y = uses D' i y :=
      fun i hi => same i (mem_loads.2 (List.mem_map.2 ⟨i, hi, rfl⟩))
    have grows : ∀ k, k ≤ n → ∀ i, i ∈ visits D asked k → i ∈ visits D asked n :=
      fun _ => visits_grow D asked
    have fell : ∀ k i, i ∈ sweep D asked k → i ∈ visits D asked k := by
      intro k
      induction k with
      | zero => simp [sweep]
      | succ k ih =>
        intro i hi
        rw [visits, List.mem_append]
        simp only [sweep] at hi
        split at hi
        · next a =>
          split at hi
          · exact .inl (ih i hi)
          · rcases List.mem_cons.1 hi with rfl | hi
            · exact .inr (by simp [a])
            · exact .inl (ih i hi)
        · split at hi
          · next c =>
            rw [Bool.and_eq_true] at c
            rcases List.mem_cons.1 hi with rfl | hi
            · exact .inr (by simp [c.1])
            · exact .inl (ih i hi)
          · exact .inl (ih i hi)
    have equal : ∀ k, k ≤ n → sweep D asked k = sweep D' asked k := by
      intro k
      induction k with
      | zero => intro _; rfl
      | succ k ih =>
        intro hk
        have ih := ih (by omega)
        have pend : pending D (sweep D asked k) k = pending D' (sweep D asked k) k := by
          rw [Bool.eq_iff_iff, pending, pending, List.any_eq_true, List.any_eq_true]
          have u : ∀ p, p ∈ sweep D asked k → uses D p k = uses D' p k := fun p hp =>
            (seen p (grows k (by omega) p (fell k p hp))).2 k
          exact ⟨fun ⟨p, hp, h⟩ => ⟨p, hp, u p hp ▸ h⟩, fun ⟨p, hp, h⟩ => ⟨p, hp, (u p hp).symm ▸ h⟩⟩
        have visited : (k ∈ asked ∨ pending D (sweep D asked k) k = true) → D k = D' k :=
          fun h => (seen k (grows (k + 1) hk k (by
            rw [visits, List.mem_append]; exact .inr (by simp [h])))).1
        simp only [sweep, ← ih, ← pend]
        by_cases a : k ∈ asked
        · simp [a, visited (.inl a)]
        · by_cases c : pending D (sweep D asked k) k = true
          · simp [a, c, visited (.inr c)]
          · simp [a, c]
    show x ∈ sweep D asked n ↔ x ∈ sweep D' asked n
    rw [equal n (Nat.le_refl n)]

theorem sweep_is_correct (n : Nat) (home : Nat → Nat) (asked : List Nat) :
    (sweepAlgorithm n home asked).Correct asked := fun D v x => by
  refine (sweep_is_exact v asked n x).trans ⟨fun h => h.2, fun h => ⟨?_, h⟩⟩
  exact Nat.lt_of_not_le fun le => h.1 (v.size x le)

/-! ## Long lists

The list of items that use a popular item may be longer than a block. The rest of it
is in blocks of its own, each of them full. -/

/-- The entries of an item's own entry: the inputs of its bases. -/
def entries (D : Disk) (x : Nat) : Nat := ((D x).map List.length).sum

theorem sum_le_of_sublist {f : Nat → Nat} {l m : List Nat} (h : l.Sublist m) :
    (l.map f).sum ≤ (m.map f).sum := by
  induction h with
  | slnil => simp
  | cons a _ ih => simp only [List.map_cons, List.sum_cons]; omega
  | cons_cons a _ ih => simp only [List.map_cons, List.sum_cons]; omega

/-- If a block has room for `B` entries, items in this many blocks have at most `B`
entries for each of them. -/
theorem entries_fit {home : Nat → Nat} {D : Disk} {B : Nat} : ∀ (blocks l : List Nat),
    (∀ x, x ∈ l → home x ∈ blocks) →
    (∀ b, ((l.filter (home · = b)).map (entries D)).sum ≤ B) →
    (l.map (entries D)).sum ≤ B * blocks.length
  | [], l, inside, _ => by
    cases l with
    | nil => simp
    | cons x l => cases inside x (.head _)
  | b :: blocks, l, inside, room => by
    have split : ∀ l : List Nat, (l.map (entries D)).sum =
        ((l.filter (home · = b)).map (entries D)).sum +
        ((l.filter (fun x => !decide (home x = b))).map (entries D)).sum := by
      intro l
      induction l with
      | nil => simp
      | cons x l ih => by_cases h : home x = b <;> simp [h, ih] <;> omega
    have rest := entries_fit blocks (l.filter fun x => !decide (home x = b))
      (fun x hx => by
        have := List.mem_filter.1 hx
        exact (List.mem_cons.1 (inside x this.1)).resolve_left (by simpa using this.2))
      (fun c => by
        refine Nat.le_trans ?_ (room c)
        exact sum_le_of_sublist (List.filter_sublist.filter _))
    have := room b
    rw [split l, List.length_cons, Nat.mul_succ]
    omega

theorem count_both_ways {u : Nat → Nat → Bool} (F : List Nat) : ∀ V : List Nat,
    (F.map fun p => (V.filter (u p)).length).sum = (V.map fun x => (F.filter (u · x)).length).sum
  | [] => by induction F <;> simp_all
  | x :: V => by
    rw [List.map_cons, List.sum_cons, ← count_both_ways F V]
    induction F with
    | nil => simp
    | cons p F ih =>
      by_cases h : u p x <;> simp [List.filter_cons, h] at ih ⊢ <;> omega

theorem sweep_nodup (D : Disk) (asked : List Nat) :
    ∀ k, (sweep D asked k).Nodup ∧ ∀ x, x ∈ sweep D asked k → x < k
  | 0 => by simp [sweep]
  | k + 1 => by
    have ih := sweep_nodup D asked k
    have keep : (sweep D asked k).Nodup ∧ ∀ x, x ∈ sweep D asked k → x < k + 1 :=
      ⟨ih.1, fun x h => Nat.lt_succ_of_lt (ih.2 x h)⟩
    have add : (k :: sweep D asked k).Nodup ∧ ∀ x, x ∈ k :: sweep D asked k → x < k + 1 :=
      ⟨List.nodup_cons.2 ⟨fun h => Nat.lt_irrefl k (ih.2 k h), ih.1⟩, fun x h =>
        (List.mem_cons.1 h).elim (fun e => e ▸ Nat.lt_succ_self k) (keep.2 x)⟩
    simp only [sweep]
    split
    · split
      · exact keep
      · exact add
    · split
      · exact add
      · exact keep

/-- All entries in the lists of the void items are also entries of items that the
sweep visits. `list p` is the list of the items that use `p`, each once. -/
theorem lists_are_short {n : Nat} {D : Disk} (v : WellFormed n D) (asked : List Nat)
    {list : Nat → List Nat} (once : ∀ p, (list p).Nodup)
    (is : ∀ p x, x ∈ list p ↔ uses D p x = true) :
    ((sweep D asked n).map fun p => (list p).length).sum ≤
      ((visits D asked n).map (entries D)).sum := by
  have mono : ∀ {l : List Nat} {f g : Nat → Nat}, (∀ a, a ∈ l → f a ≤ g a) →
      (l.map f).sum ≤ (l.map g).sum := by
    intro l f g
    induction l with
    | nil => simp
    | cons a l ih =>
      intro h
      have := h a (.head _)
      have := ih fun b hb => h b (.tail _ hb)
      simp only [List.map_cons, List.sum_cons]
      omega
  refine Nat.le_trans (mono (g := fun p => ((visits D asked n).filter (uses D p)).length) ?_) ?_
  · intro p hp
    refine nodup_length_le (once p) fun x hx => ?_
    have hu := (is p x).1 hx
    obtain ⟨r, hr, -⟩ := uses_iff.1 hu
    refine List.mem_filter.2 ⟨(visits_iff v asked n x).2 ⟨?_, ?_⟩, hu⟩
    · exact Nat.lt_of_not_le fun le => by rw [v.size x le] at hr; cases hr
    · by_cases a : x ∈ asked
      · exact .inl a
      · exact .inr ⟨a, p, ((sweep_is_exact v asked n p).1 hp).2, hu⟩
  · rw [count_both_ways]
    refine mono fun x _ => ?_
    have := nodup_length_le (m := (D x).flatten) ((sweep_nodup D asked n).1.filter (uses D · x))
      fun p hp => by
        obtain ⟨r, hr, h⟩ := uses_iff.1 (List.mem_filter.1 hp).2
        exact List.mem_flatten.2 ⟨r, hr, h⟩
    simpa [entries, List.length_flatten] using this

/-- With long lists included, the sweep reads at most twice as many blocks as any
correct algorithm, plus two for each item in the request. `B` is the number of entries
that a block has room for. Whatever part of a list does not fill a block is with the
item itself. -/
theorem sweep_is_optimal_with_lists {n B : Nat} {home : Nat → Nat} (full : 0 < B)
    (ordered : ∀ i j, i ≤ j → home i ≤ home j) {A : Algorithm n home} {asked : List Nat}
    (right : A.Correct asked) {D : Disk} (v : WellFormed n D) {list : Nat → List Nat}
    (once : ∀ p, (list p).Nodup) (is : ∀ p x, x ∈ list p ↔ uses D p x = true)
    (room : ∀ b, (((visits D asked n).filter (home · = b)).map (entries D)).sum ≤ B) :
    (reads home D asked n).length + ((sweep D asked n).map fun p => (list p).length / B).sum ≤
      2 * ((A.blocks D).length + asked.length) := by
  have best := sweep_is_optimal ordered right v
  have short := lists_are_short v asked once is
  have fit := entries_fit (reads home D asked n) (visits D asked n)
    (fun x hx => mem_loads.2 (List.mem_map.2 ⟨x, hx, rfl⟩)) room
  have floors : ∀ l : List Nat, (l.map fun p => (list p).length / B).sum * B ≤
      (l.map fun p => (list p).length).sum := by
    intro l
    induction l with
    | nil => simp
    | cons p l ih =>
      have := Nat.div_mul_le_self (list p).length B
      simp only [List.map_cons, List.sum_cons, Nat.add_mul]
      omega
  have : ((sweep D asked n).map fun p => (list p).length / B).sum ≤ (reads home D asked n).length :=
    Nat.le_of_mul_le_mul_right (Nat.le_trans (floors _) (Nat.le_trans short
      (Nat.mul_comm B _ ▸ fit))) full
  omega

end Cinderblock.OnDisk
