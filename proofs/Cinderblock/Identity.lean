import Cinderblock.Items

/-! # Names for the same thing

Learning that two names mean the same thing merges what is known about them, and that
can turn out to be wrong. Both are ordinary inputs: an item about `a` and "`a` is
the same as `b`" give a basis of the item about `b`. As this goes both ways, it is full
of loops, which are hard in general. These loops are not. -/

namespace Cinderblock

/-- Names that are joined by links, in whatever direction. -/
inductive Joined {β : Type} (same : β → β → Prop) : β → β → Prop
  | refl (a) : Joined same a a
  | step {a b c} : Joined same a b → same b c ∨ same c b → Joined same a c

/-- What is said about each name itself, and what follows for the others. -/
inductive Shared {β π : Type} (own : β → π → Prop) (same : β → β → Prop) : Graph (β × π)
  | own (a : β) (q : π) : own a q → Shared own same ⟨(a, q), []⟩
  | same (a b : β) (q : π) : same a b ∨ same b a → Shared own same ⟨(b, q), [(a, q)]⟩

/-- Something is valid for a name exactly if it was said about some name joined to it. So this
part of the problem is connectivity in an undirected graph, where links can be taken
back in polylogarithmic time. -/
theorem shared_is_connectivity {β π : Type} (own : β → π → Prop) (same : β → β → Prop)
    (b : β) (q : π) : Valid (Shared own same) (b, q) ↔ ∃ a, Joined same a b ∧ own a q := by
  constructor
  · suffices h : ∀ x, Valid (Shared own same) x → ∃ a, Joined same a x.1 ∧ own a x.2 from h (b, q)
    intro x h
    induction h with
    | derived r on _ ih =>
      cases on with
      | own a q h => exact ⟨a, .refl a, h⟩
      | same a b q link =>
        obtain ⟨c, j, h⟩ := ih (a, q) (.head _)
        exact ⟨c, j.step link, h⟩
  · rintro ⟨a, j, h⟩
    induction j with
    | refl => exact valid_iff.2 ⟨_, .own _ q h, rfl, by simp⟩
    | @step b c _ link ih =>
      refine valid_iff.2 ⟨_, .same b c q link, rfl, fun p hp => ?_⟩
      obtain rfl : p = (b, q) := by simpa using hp
      exact ih

end Cinderblock
