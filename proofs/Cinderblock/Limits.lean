import Cinderblock.Items

/-! # What no algorithm can do better -/

namespace Cinderblock

variable {α : Type}

/-! ## Time without loops

Counting does one step for each item that becomes void and one for each time a
basis uses such an item. Any database that stores what is valid has to change
each such item and each basis that breaks. -/

section Work
variable [DecidableEq α]

/-- The bases that break when `F` becomes void. -/
def broken (G : List (Basis α)) (F : List α) : List (Basis α) :=
  G.filter fun r => r.inputs.any (· ∈ F)

/-- How often a basis uses an item in `F`: the steps of counting. -/
def uses (G : List (Basis α)) (F : List α) : Nat :=
  (G.map fun r => (r.inputs.filter (· ∈ F)).length).sum

/-- If no basis has more than `k` inputs, counting takes at most `k` times the steps
that it takes to write down the result. -/
theorem counting_is_near_optimal {k : Nat} (F : List α) : ∀ G : List (Basis α),
    (∀ r, r ∈ G → r.inputs.length ≤ k) →
    (broken G F).length ≤ uses G F ∧ uses G F ≤ k * (broken G F).length
  | [], _ => by simp [uses, broken]
  | r :: G, small => by
    have ih := counting_is_near_optimal F G fun r h => small r (.tail _ h)
    have hr := small r (.head _)
    have le := List.length_filter_le (fun p => decide (p ∈ F)) r.inputs
    simp only [uses, broken, List.map_cons, List.sum_cons, List.filter_cons] at ih ⊢
    by_cases h : r.inputs.any (fun p => decide (p ∈ F)) = true
    · obtain ⟨p, hp, hF⟩ := List.any_eq_true.1 h
      have pos : 0 < (r.inputs.filter fun p => decide (p ∈ F)).length :=
        List.length_pos_of_mem (List.mem_filter.2 ⟨hp, hF⟩)
      rw [if_pos h, List.length_cons, Nat.mul_succ]
      omega
    · have none : r.inputs.filter (fun p => decide (p ∈ F)) = [] :=
        List.filter_eq_nil_iff.2 fun p hp hF => h (List.any_eq_true.2 ⟨p, hp, by simpa using hF⟩)
      rw [if_neg h, none]
      simpa using ih

end Work

/-! ## Memory

Another way to answer is to store, for each item, the sets of sources that suffice for
it, and forget how it came about. An item then survives if one of its sets does. -/

/-- Whether an item with these sets of sources survives the loss of the sources `D`. -/
def Survives (sets : List (List α)) (D : α → Prop) : Prop :=
  ∃ s, s ∈ sets ∧ ∀ p, p ∈ s → ¬ D p

/-- No set can be left out unless another one is part of it: there is always a
removal for which the answer would be wrong. -/
theorem no_set_can_be_dropped {sets kept : List (List α)} {s : List α} (hs : s ∈ sets)
    (dropped : ∀ t, t ∈ kept → ¬ t ⊆ s) : ∃ D, Survives sets D ∧ ¬ Survives kept D := by
  refine ⟨fun p => p ∉ s, ⟨s, hs, fun p hp h => h hp⟩, ?_⟩
  rintro ⟨t, ht, all⟩
  exact dropped t ht fun p hp => Classical.byContradiction fun h => all p hp h

/-- If everything in `A` has a hole in `B` and no two share one, `B` is as long. -/
theorem holes_suffice {β γ : Type} {R : β → γ → Prop} : ∀ {A : List β} {B : List γ},
    (∀ a, a ∈ A → ∃ b, b ∈ B ∧ R a b) →
    A.Pairwise (fun a a' => ∀ b, ¬(R a b ∧ R a' b)) → A.length ≤ B.length
  | [], _, _, _ => by simp
  | a :: A, B, has, alone => by
    classical
    obtain ⟨b, hb, r⟩ := has a (.head _)
    rw [List.pairwise_cons] at alone
    have := holes_suffice (A := A) (B := B.erase b) (fun a' ha' => by
      obtain ⟨b', hb', r'⟩ := has a' (.tail _ ha')
      have ne : b' ≠ b := fun e => alone.1 a' ha' b ⟨r, e ▸ r'⟩
      exact ⟨b', (List.mem_erase_of_ne ne).2 hb', r'⟩) alone.2
    rw [List.length_erase_of_mem hb] at this
    have := List.length_pos_of_mem hb
    simp only [List.length_cons]
    omega

/-- The sets for an item derived in `n` steps, each of which has two sources to choose
from: `(i, true)` or `(i, false)`. -/
def choices : Nat → List (List (Nat × Bool))
  | 0 => [[]]
  | n + 1 => (choices n).map ((n, true) :: ·) ++ (choices n).map ((n, false) :: ·)

theorem choices_length : ∀ n, (choices n).length = 2 ^ n
  | 0 => rfl
  | n + 1 => by simp [choices, choices_length n, Nat.pow_succ]; omega

theorem choices_below : ∀ {n : Nat} {s : List (Nat × Bool)}, s ∈ choices n →
    ∀ p, p ∈ s → p.1 < n
  | 0, s, hs, p, hp => by simp [choices] at hs; simp [hs] at hp
  | n + 1, s, hs, p, hp => by
    simp only [choices, List.mem_append, List.mem_map] at hs
    rcases hs with ⟨t, ht, rfl⟩ | ⟨t, ht, rfl⟩ <;>
    · rcases List.mem_cons.1 hp with rfl | hp
      · exact Nat.lt_succ_self _
      · exact Nat.lt_succ_of_lt (choices_below ht p hp)

/-- None of these sets is part of another. -/
theorem choices_apart : ∀ n, (choices n).Pairwise (fun s t => ¬ s ⊆ t ∧ ¬ t ⊆ s)
  | 0 => by simp [choices]
  | n + 1 => by
    have top : ∀ {s} (b : Bool), s ∈ choices n → (n, b) ∉ s := fun b hs h =>
      Nat.lt_irrefl n (choices_below hs _ h)
    have same : ∀ b, ((choices n).map ((n, b) :: ·)).Pairwise
        (fun s t => ¬ s ⊆ t ∧ ¬ t ⊆ s) := by
      intro b
      rw [List.pairwise_map]
      refine (choices_apart n).imp_of_mem fun hs ht h => ⟨fun sub => ?_, fun sub => ?_⟩
      · exact h.1 fun p hp => (List.mem_cons.1 (sub (.tail _ hp))).resolve_left
          fun e => top b hs (e ▸ hp)
      · exact h.2 fun p hp => (List.mem_cons.1 (sub (.tail _ hp))).resolve_left
          fun e => top b ht (e ▸ hp)
    refine List.pairwise_append.2 ⟨same true, same false, fun s hs t ht => ?_⟩
    obtain ⟨s', hs', rfl⟩ := List.mem_map.1 hs
    obtain ⟨t', ht', rfl⟩ := List.mem_map.1 ht
    constructor
    · intro sub
      exact (List.mem_cons.1 (sub (.head _))).elim (by simp) (top true ht')
    · intro sub
      exact (List.mem_cons.1 (sub (.head _))).elim (by simp) (top false hs')

/-- Storing sets of sources can take exponential space: for an item derived in `n` steps
with two sources each, any list of sets with the right answers has at least `2 ^ n`.
By `ladder_has_these_choices`, `4 * n + 1` bases say the same. -/
theorem sets_of_sources_explode {n : Nat} {kept : List (List (Nat × Bool))}
    (right : ∀ D, Survives (choices n) D ↔ Survives kept D) : 2 ^ n ≤ kept.length := by
  rw [← choices_length n]
  -- Each set has one of the same content in `kept`.
  refine holes_suffice (R := fun s t => t ⊆ s ∧ s ⊆ t) (fun s hs => ?_) ?_
  · obtain ⟨t, ht, ts⟩ : ∃ t, t ∈ kept ∧ t ⊆ s := Classical.byContradiction fun none => by
      obtain ⟨D, yes, no⟩ := no_set_can_be_dropped hs fun t ht sub => none ⟨t, ht, sub⟩
      exact no ((right D).1 yes)
    obtain ⟨u, hu, ut⟩ : ∃ u, u ∈ choices n ∧ u ⊆ t := Classical.byContradiction fun none => by
      obtain ⟨D, yes, no⟩ := no_set_can_be_dropped ht fun u hu sub => none ⟨u, hu, sub⟩
      exact no ((right D).2 yes)
    have us : u ⊆ s := fun p hp => ts (ut hp)
    have : u = s := Classical.byContradiction fun ne => by
      have apart : ∀ {l : List (List (Nat × Bool))},
          l.Pairwise (fun s t => ¬ s ⊆ t ∧ ¬ t ⊆ s) → u ∈ l → s ∈ l → False := by
        intro l
        induction l with
        | nil => intro _ h; simp at h
        | cons a l ih =>
          intro p hu hs
          rw [List.pairwise_cons] at p
          rcases List.mem_cons.1 hu with eu | hu' <;> rcases List.mem_cons.1 hs with es | hs'
          · exact ne (eu.trans es.symm)
          · exact (p.1 s hs').1 (eu ▸ us)
          · exact (p.1 u hu').2 (es ▸ us)
          · exact ih p.2 hu' hs'
      exact apart (choices_apart n) hu hs
    exact ⟨t, ht, ts, this ▸ ut⟩
  · exact (choices_apart n).imp fun h t ⟨a, b⟩ => h.1 fun p hp => b.1 (a.2 hp)

/-- The graph behind these sets: one start, `2 * n` sources, and `2 * n` steps. -/
inductive Ladder (D : Nat × Bool → Prop) : Graph (Nat ⊕ Nat × Bool)
  | start : Ladder D ⟨.inl 0, []⟩
  | source (p : Nat × Bool) : ¬ D p → Ladder D ⟨.inr p, []⟩
  | step (i : Nat) (b : Bool) : Ladder D ⟨.inl (i + 1), [.inl i, .inr (i, b)]⟩

theorem ladder_has_these_choices (D : Nat × Bool → Prop) :
    ∀ n, Valid (Ladder D) (.inl n) ↔ Survives (choices n) D
  | 0 => ⟨fun _ => ⟨[], by simp [choices], by simp⟩,
      fun _ => valid_iff.2 ⟨_, .start, rfl, by simp⟩⟩
  | n + 1 => by
    have ih := ladder_has_these_choices D n
    have source : ∀ p, Valid (Ladder D) (.inr p) ↔ ¬ D p := by
      intro p
      constructor
      · intro h
        obtain ⟨r, on, e, -⟩ := valid_iff.1 h
        cases on with
        | source q hq => cases e; exact hq
        | start => cases e
        | step => cases e
      · exact fun h => valid_iff.2 ⟨_, .source p h, rfl, by simp⟩
    constructor
    · intro h
      obtain ⟨r, on, e, all⟩ := valid_iff.1 h
      cases on with
      | start => cases e
      | source => cases e
      | step i b =>
        cases e
        obtain ⟨s, hs, ok⟩ := ih.1 (all _ (.head _))
        have hb := (source _).1 (all _ (.tail _ (.head _)))
        refine ⟨(n, b) :: s, ?_, fun p hp => ?_⟩
        · cases b <;> simp [choices, hs]
        · exact (List.mem_cons.1 hp).elim (· ▸ hb) (ok p)
    · rintro ⟨s, hs, ok⟩
      obtain ⟨b, t, ht, rfl⟩ : ∃ b t, t ∈ choices n ∧ (n, b) :: t = s := by
        simp only [choices, List.mem_append, List.mem_map] at hs
        rcases hs with ⟨t, ht, e⟩ | ⟨t, ht, e⟩
        · exact ⟨true, t, ht, e⟩
        · exact ⟨false, t, ht, e⟩
      refine valid_iff.2 ⟨_, .step n b, rfl, fun p hp => ?_⟩
      simp only [List.mem_cons, List.not_mem_nil, or_false] at hp
      rcases hp with rfl | rfl
      · exact ih.2 ⟨t, ht, fun p hp => ok p (.tail _ hp)⟩
      · exact (source _).2 (ok _ (.head _))

end Cinderblock
