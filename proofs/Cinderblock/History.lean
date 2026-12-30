import Cinderblock.Engine

/-! # The past

What has to be recorded to answer questions about any time in the past, without running
anything again, and what can be forgotten. -/

namespace Cinderblock

/-! ## Recording changes

For something that has a value at each time, such as whether an item is valid, or its
place, only the changes are recorded. -/

section Record
variable {β : Type} [DecidableEq β]

/-- The changes up to a time, the latest first. -/
def changes (f : Nat → β) : Nat → List (Nat × β)
  | 0 => []
  | n + 1 => if f (n + 1) = f n then changes f n else (n + 1, f (n + 1)) :: changes f n

/-- The value at a time: that of the last change until then, or else the first value. -/
def lookup (first : β) (record : List (Nat × β)) (t : Nat) : β :=
  ((record.find? (·.1 ≤ t)).map (·.2)).getD first

theorem changes_le {f : Nat → β} : ∀ {n : Nat} {e : Nat × β}, e ∈ changes f n → e.1 ≤ n
  | 0, _, h => by simp [changes] at h
  | n + 1, e, h => by
    rw [changes] at h
    split at h
    · exact Nat.le_succ_of_le (changes_le h)
    · rcases List.mem_cons.1 h with rfl | h
      · exact Nat.le_refl _
      · exact Nat.le_succ_of_le (changes_le h)

/-- One record answers for all times until now. -/
theorem lookup_is_exact (f : Nat → β) : ∀ {n t : Nat}, t ≤ n → lookup (f 0) (changes f n) t = f t
  | 0, t, h => by simp [changes, lookup, Nat.le_zero.1 h]
  | n + 1, t, h => by
    rcases Nat.lt_or_ge n t with lt | le
    · obtain rfl : t = n + 1 := by omega
      by_cases e : f (n + 1) = f n
      · -- As nothing changed, the answer is that for the time before.
        have old := lookup_is_exact f (Nat.le_refl n)
        have same : ∀ l : List (Nat × β), (∀ e, e ∈ l → e.1 ≤ n) →
            l.find? (·.1 ≤ n + 1) = l.find? (·.1 ≤ n) := by
          intro l hl
          cases l with
          | nil => rfl
          | cons a l =>
            have := hl a (.head _)
            simp [this, Nat.le_succ_of_le this]
        rw [changes, if_pos e, lookup, same _ fun _ => changes_le, e]
        exact old
      · simp [changes, e, lookup]
    · have ih := lookup_is_exact f le
      rw [changes]
      split
      · exact ih
      · rw [lookup, List.find?_cons_of_neg (by simp; omega)]
        exact ih

omit [DecidableEq β] in
/-- No entry can be left out: at the time of the change, the answer would be the one from
before. So the record is as short as possible for this way of storing it. -/
theorem no_change_can_be_dropped {f : Nat → β} {t : Nat} (change : f (t + 1) ≠ f t) (first : β)
    {record : List (Nat × β)} (dropped : ∀ e, e ∈ record → e.1 ≠ t + 1) :
    ¬ (lookup first record t = f t ∧ lookup first record (t + 1) = f (t + 1)) := by
  rintro ⟨a, b⟩
  have : record.find? (·.1 ≤ t + 1) = record.find? (·.1 ≤ t) := by
    induction record with
    | nil => rfl
    | cons e l ih =>
      have ne := dropped e (.head _)
      have : (e.1 ≤ t + 1) ↔ e.1 ≤ t := by omega
      simp only [List.find?_cons, this]
      split
      · rfl
      · exact ih (fun e h => dropped e (.tail _ h))
          (by simpa [lookup, List.find?_cons, *] using a) (by simpa [lookup, List.find?_cons, *] using b)
  rw [lookup, this, ← lookup, a] at b
  exact change b.symm

end Record

variable {α : Type} [DecidableEq α]

/-! ## What the engine changes

To know a past state, one needs which items were valid, and their places. With these,
`Good.exact` and `why_ends` hold for the past as for the present: explanations are exact
and end at sources. Validity changes only for what `sink` and `rise` return. The same is
true of places. -/

/-- A place can only change when its item becomes valid. So a place is recorded with that
change, and nothing else has to be. -/
theorem places_change_only_on_rise (G : List (Basis α)) (q : List α) (s : State α) (y : α) :
    (rise G q s).1.place y = s.place y ∨ y ∈ (rise G q s).2 := by
  fun_induction rise G q s with
  | case1 s => exact .inl rfl
  | case2 x q s h r ih =>
    rcases ih with e | m
    · by_cases ne : y = x
      · exact .inr (ne ▸ .head _)
      · exact .inl (e.trans (by simp [State.raise, ne]))
    · exact .inr (.tail _ m)
  | case3 x q s h ih => exact ih

/-- The clock may jump ahead at any time. So it can follow real time, and a place then tells
when an item became valid. -/
theorem clock_can_jump {G : List (Basis α)} {s : State α} (g : Good G s) {c : Nat}
    (later : s.clock ≤ c) : Good G { s with clock := c } where
  based := g.based
  closed := g.closed
  past x := Nat.lt_of_lt_of_le (g.past x) later

/-! ## Causes -/

/-- When `sink` voids an item, each basis that was early until then has an input that was
voided before it. So a cause can be found from the order in which items became void, without
storing it. Following it ends at an item that lost a basis in the request itself. -/
theorem cause_is_earlier (G : List (Basis α)) (q : List α) (s : State α) {x : α}
    (h : x ∈ (sink G q s).2) : ∃ before after, (sink G q s).2 = before ++ x :: after ∧
      ∀ b, b ∈ G → b.item = x → s.early b = true → ∃ p, p ∈ b.inputs ∧ p ∈ before := by
  fun_induction sink G q s with
  | case1 s => simp at h
  | case2 y q s c r ih =>
    by_cases e : x = y
    · subst e
      refine ⟨[], r.2, rfl, fun b hb e he => ?_⟩
      rw [count_zero.1 c.2 b hb e] at he
      cases he
    · obtain ⟨before, after, split, all⟩ := ih ((List.mem_cons.1 h).resolve_left e)
      refine ⟨y :: before, after, congrArg (y :: ·) split, fun b hb e he => ?_⟩
      by_cases u : y ∈ b.inputs
      · exact ⟨y, u, .head _⟩
      · have : (s.drop y).early b = true := early_iff.2 fun p hp =>
          ⟨by simpa [State.drop, show p ≠ y from fun e => u (e ▸ hp)] using (early_iff.1 he p hp).1,
            (early_iff.1 he p hp).2⟩
        obtain ⟨p, hp, m⟩ := all b hb e this
        exact ⟨p, hp, .tail _ m⟩
  | case3 y q s c ih => exact ih h

/-- Whatever is lost rests on something whose own basis was taken away in the request. -/
theorem every_loss_has_a_cause {G H : List (Basis α)} {s : State α} (g : Good G s) {x : α}
    (was : x ∈ s.up) (lost : ¬ Valid (· ∈ H) x) :
    ∃ r, r ∈ s.up ∧ ¬ Valid (· ∈ H) r ∧ s.place r ≤ s.place x ∧ ∃ b, b ∈ G ∧ b.item = r ∧ b ∉ H := by
  suffices h : ∀ n x, s.place x < n → x ∈ s.up → ¬ Valid (· ∈ H) x → ∃ r, r ∈ s.up ∧
      ¬ Valid (· ∈ H) r ∧ s.place r ≤ s.place x ∧ ∃ b, b ∈ G ∧ b.item = r ∧ b ∉ H from
    h _ x (Nat.lt_succ_self _) was lost
  intro n
  induction n with
  | zero => intro x h; omega
  | succ n ih =>
    intro x hn was lost
    obtain ⟨b, hb, rfl, e⟩ := g.based x was
    by_cases kept : b ∈ H
    · have : ∃ p, p ∈ b.inputs ∧ ¬ Valid (· ∈ H) p := Classical.byContradiction fun none =>
        lost (.derived b kept fun p hp => Classical.byContradiction fun no => none ⟨p, hp, no⟩)
      obtain ⟨p, hp, no⟩ := this
      have ep := early_iff.1 e p hp
      obtain ⟨r, a, b, c, d⟩ := ih p (by omega) ep.1 no
      exact ⟨r, a, b, by omega, d⟩
    · exact ⟨_, was, lost, Nat.le_refl _, b, hb, rfl, kept⟩

/-! ## Forgetting -/

/-- Items that can never become valid again, as they have been replaced, can be forgotten
together with all bases that use them. No other item is affected, now or after whatever
bases `more` are added later. -/
theorem forgetting_is_safe {γ : Type} {G more : Graph γ} {dead : γ → Prop}
    (never : ∀ b, G b ∨ more b → ¬ dead b.item) (x : γ) :
    Valid (fun b => G b ∨ more b) x ↔
      Valid (fun b => (G b ∧ ∀ p, p ∈ b.inputs → ¬ dead p) ∨ more b) x := by
  constructor
  · intro v
    have alive : ∀ y, Valid (fun b => G b ∨ more b) y → ¬ dead y := by
      rintro _ ⟨b, on, -⟩
      exact never b on
    induction v with
    | derived b on all ih =>
      exact .derived b (on.imp (fun h => ⟨h, fun p hp => alive p (all p hp)⟩) id) ih
  · exact Valid.mono fun b h => h.imp (·.1) id

end Cinderblock
