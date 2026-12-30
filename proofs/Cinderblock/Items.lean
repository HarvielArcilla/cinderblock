/-! # Items and bases

What it means that an item is valid, and how to be sure of it. Nothing here is about an
algorithm: this is what every algorithm has to get right. -/

namespace Cinderblock

variable {α : Type}

/-- One basis of an item: it was derived from all of `inputs` together. An item may have
several bases, and any one is enough. A source has a basis without inputs. -/
structure Basis (α : Type) where
  item : α
  inputs : List α

/-- The dependency graph: all bases that are stored. -/
abbrev Graph (α : Type) := Basis α → Prop

/-- An item is valid if some basis for it is made of items that are valid. As this is the least
such notion, items that only derive from each other are not valid. -/
inductive Valid (G : Graph α) : α → Prop
  | derived (r : Basis α) (on : G r) (all : ∀ p, p ∈ r.inputs → Valid G p) : Valid G r.item

/-- More bases never make an item void. -/
theorem Valid.mono {G H : Graph α} (sub : ∀ r, G r → H r) {x : α} (h : Valid G x) :
    Valid H x := by
  induction h with
  | derived r on _ ih => exact .derived r (sub r on) ih

theorem valid_iff {G : Graph α} {x : α} :
    Valid G x ↔ ∃ r, G r ∧ r.item = x ∧ ∀ p, p ∈ r.inputs → Valid G p := by
  constructor
  · rintro ⟨r, on, all⟩
    exact ⟨r, on, rfl, all⟩
  · rintro ⟨r, on, rfl, all⟩
    exact .derived r on all

/-- No basis is complete whose item is not up. -/
def Closed (G : Graph α) (up : α → Prop) : Prop :=
  ∀ r, G r → (∀ p, p ∈ r.inputs → up p) → up r.item

/-- If no such basis exists, everything that is valid is up. -/
theorem Closed.up {G : Graph α} {up : α → Prop} (c : Closed G up) {x : α} (h : Valid G x) :
    up x := by
  induction h with
  | derived r on _ ih => exact c r on ih

/-! ## Counting

The cheapest way is to count the intact bases, and to void an item at zero. -/

/-- What counting makes sure of: an item is up exactly if some basis of it is intact. -/
def Counted (G : Graph α) (up : α → Prop) : Prop :=
  ∀ x, up x ↔ ∃ r, G r ∧ r.item = x ∧ ∀ p, p ∈ r.inputs → up p

/-- Counting is exact if every basis only uses items that are earlier than its own,
as when items are only derived from what is already stored. -/
theorem counting_is_exact {G : Graph α} {up : α → Prop} (at_ : α → Nat)
    (forward : ∀ r, G r → ∀ p, p ∈ r.inputs → at_ p < at_ r.item)
    (c : Counted G up) (x : α) : up x ↔ Valid G x := by
  constructor
  · suffices h : ∀ n x, at_ x < n → up x → Valid G x from h _ x (Nat.lt_succ_self _)
    intro n
    induction n with
    | zero => intro x h; omega
    | succ n ih =>
      intro x hn hx
      obtain ⟨r, on, rfl, all⟩ := (c x).1 hx
      refine .derived r on fun p hp => ih p ?_ (all p hp)
      have := forward r on p hp
      omega
  · exact Closed.up (up := up) fun r on all => (c r.item).2 ⟨r, on, rfl, all⟩

/-- Without that, counting is wrong: two items that derive only from each other keep each
other's count at one, although neither is valid. -/
theorem counting_fails_in_loops :
    ∃ (G : Graph Bool) (up : Bool → Prop), Counted G up ∧ (∀ x, up x) ∧ ∀ x, ¬ Valid G x := by
  let G : Graph Bool := fun r => r.inputs = [!r.item]
  refine ⟨G, fun _ => True, ?_, fun _ => trivial, ?_⟩
  · exact fun x => ⟨fun _ => ⟨⟨x, [!x]⟩, rfl, rfl, fun _ _ => trivial⟩, fun _ => trivial⟩
  · intro x h
    exact Closed.up (up := fun _ => False)
      (fun r (on : r.inputs = [!r.item]) all => all (!r.item) (by simp [on])) h

end Cinderblock
