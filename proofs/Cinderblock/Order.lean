import Cinderblock.Rounds

/-! # Places are only compared

The engine keeps a place as a number of 32 bits, and its time apart from it, as updates only
compare places. When the numbers run out, they are given anew in the same order. This file shows that
nothing notices, and that a group of changes can be made as one update. -/

namespace Cinderblock

variable {α : Type} [DecidableEq α]

/-- Two states with the same valid items, and places in the same order. Zero stays zero, as it stands
for never. -/
structure Alike (s t : State α) : Prop where
  up : t.up = s.up
  order : ∀ x y, t.place x < t.place y ↔ s.place x < s.place y
  never : ∀ x, t.place x = 0 ↔ s.place x = 0

theorem Alike.early {s t : State α} (a : Alike s t) (b : Basis α) : t.early b = s.early b := by
  rw [Bool.eq_iff_iff, early_iff, early_iff, a.up]
  exact forall_congr' fun p => imp_congr_right fun _ => and_congr_right fun _ => a.order p b.item

/-- All counts stay as they are. -/
theorem Alike.count {s t : State α} (a : Alike s t) (G : List (Basis α)) (x : α) :
    t.count G x = s.count G x := by
  simp only [State.count, a.early]

theorem Alike.intact {s t : State α} (a : Alike s t) (b : Basis α) : t.intact b = s.intact b := by
  simp only [State.intact, a.up]

/-- Giving new numbers in the same order keeps a state good, if the clock is later than all. -/
theorem Alike.good {G : List (Basis α)} {s t : State α} (a : Alike s t) (g : Good G s)
    (past : ∀ x, t.place x < t.clock) : Good G t where
  based x hx := by
    obtain ⟨b, hb, e, h⟩ := g.based x (a.up ▸ hx)
    exact ⟨b, hb, e, (a.early b).trans h⟩
  closed b hb h := a.up ▸ g.closed b hb ((a.intact b).symm.trans h)
  past := past

theorem Alike.drop {s t : State α} (a : Alike s t) (x : α) : Alike (s.drop x) (t.drop x) :=
  ⟨by simp [State.drop, a.up], a.order, a.never⟩

/-- An update voids the same items in the same order. -/
theorem Alike.sink (G : List (Basis α)) (q : List α) (s t : State α) (a : Alike s t) :
    Alike (sink G q s).1 (sink G q t).1 ∧ (sink G q t).2 = (sink G q s).2 := by
  fun_induction Cinderblock.sink G q s generalizing t with
  | case1 s => simpa [Cinderblock.sink] using a
  | case2 x q s h r ih =>
    have h' : x ∈ t.up ∧ t.count G x = 0 := by rwa [a.up, a.count]
    have := ih _ (a.drop x)
    rw [Cinderblock.sink, dif_pos h']
    exact ⟨this.1, by simp only [this.2]; rfl⟩
  | case3 x q s h ih =>
    have h' : ¬(x ∈ t.up ∧ t.count G x = 0) := by rwa [a.up, a.count]
    rw [Cinderblock.sink, dif_neg h']
    exact ih _ a

theorem Alike.raise {G : List (Basis α)} {s t : State α} (a : Alike s t)
    (ps : ∀ x, s.place x < s.clock) (pt : ∀ x, t.place x < t.clock) (x : α) :
    Alike (s.raise G x) (t.raise G x) := by
  have cs : 0 < s.clock := Nat.lt_of_le_of_lt (Nat.zero_le _) (ps x)
  have ct : 0 < t.clock := Nat.lt_of_le_of_lt (Nat.zero_le _) (pt x)
  have new : (t.place x = 0 ∨ t.count G x = 0) ↔ (s.place x = 0 ∨ s.count G x = 0) := by
    rw [a.never, a.count]
  refine ⟨by simp [State.raise, a.up], fun y z => ?_, fun y => ?_⟩
  · simp only [State.raise, new]
    have := a.order y z
    have := ps y; have := ps z; have := pt y; have := pt z
    split <;> split <;> omega
  · simp only [State.raise, new]
    have := a.never y
    split <;> omega

theorem raise_past {G : List (Basis α)} {s : State α} (p : ∀ x, s.place x < s.clock) (x y : α) :
    (s.raise G x).place y < (s.raise G x).clock := by
  simp only [State.raise]
  have := p y
  split <;> omega

/-- And it brings back the same items in the same order, at places in the same order. -/
theorem Alike.rise (G : List (Basis α)) (q : List α) (s t : State α) (a : Alike s t)
    (ps : ∀ x, s.place x < s.clock) (pt : ∀ x, t.place x < t.clock) :
    Alike (rise G q s).1 (rise G q t).1 ∧ (rise G q t).2 = (rise G q s).2 := by
  fun_induction Cinderblock.rise G q s generalizing t with
  | case1 s => simpa [Cinderblock.rise] using a
  | case2 x q s h r ih =>
    have h' : x ∉ t.up ∧ ∃ b, b ∈ G ∧ b.item = x ∧ t.intact b = true := by
      simpa only [a.up, a.intact] using h
    have := ih _ (a.raise ps pt x) (raise_past ps x) (raise_past pt x)
    rw [Cinderblock.rise, dif_pos h']
    exact ⟨this.1, by simp only [this.2]; rfl⟩
  | case3 x q s h ih =>
    have h' : ¬(x ∉ t.up ∧ ∃ b, b ∈ G ∧ b.item = x ∧ t.intact b = true) := by
      simpa only [a.up, a.intact] using h
    rw [Cinderblock.rise, dif_neg h']
    exact ih _ a ps pt

/-- So no update can tell whether the places were given anew. -/
theorem only_order_matters (G : List (Basis α)) (removed added : List α) {s t : State α}
    (a : Alike s t) (ps : ∀ x, s.place x < s.clock) (pt : ∀ x, t.place x < t.clock) :
    Alike (update G removed added s) (update G removed added t) := by
  have down := a.sink G removed s t
  have same : ∀ (q : List α) (u : State α), (sink G q u).1.place = u.place ∧
      (sink G q u).1.clock = u.clock := by
    intro q u
    fun_induction Cinderblock.sink G q u with
    | case1 => exact ⟨rfl, rfl⟩
    | case2 x q s h r ih => exact ih
    | case3 x q s h ih => exact ih
  simp only [update]
  rw [down.2]
  refine (down.1.rise G _ _ _ (fun x => ?_) fun x => ?_).1
  · rw [(same _ _).1, (same _ _).2]; exact ps x
  · rw [(same _ _).1, (same _ _).2]; exact pt x

/-! ## Groups

A group of changes is one update, whose lists hold all that the changes remove and add. -/

/-- One change: the bases afterwards, the items that lost one, and those that got one. -/
structure Change (α : Type) where
  bases : List (Basis α)
  removed : List α
  added : List α

/-- Makes changes one after another. -/
def oneByOne : List (Change α) → State α → State α
  | [], s => s
  | c :: l, s => oneByOne l (update c.bases c.removed c.added s)

/-- Each change tells what differs from the bases before it. -/
def Honest : List (Basis α) → List (Change α) → Prop
  | _, [] => True
  | G, c :: l => (∀ b, b ∈ G → b ∉ c.bases → b.item ∈ c.removed) ∧
      (∀ b, b ∈ c.bases → b ∉ G → b.item ∈ c.added) ∧ Honest c.bases l

/-- The bases after all changes. -/
def final : List (Basis α) → List (Change α) → List (Basis α)
  | G, [] => G
  | _, c :: l => final c.bases l

theorem oneByOne_good : ∀ {l : List (Change α)} {G : List (Basis α)} {s : State α}, Good G s →
    Honest G l → Good (final G l) (oneByOne l s)
  | [], _, _, g, _ => g
  | _ :: l, _, _, g, h => by
    simpa only [final, oneByOne] using oneByOne_good (l := l) (update_is_exact g h.1 h.2.1) h.2.2

omit [DecidableEq α] in
theorem lost_somewhere : ∀ {l : List (Change α)} {G : List (Basis α)}, Honest G l →
    ∀ b, b ∈ G → b ∉ final G l → b.item ∈ l.flatMap (·.removed)
  | [], _, _, _, hb, no => absurd hb no
  | c :: l, G, h, b, hb, no => by
    rw [List.flatMap_cons, List.mem_append]
    by_cases k : b ∈ c.bases
    · exact .inr (lost_somewhere h.2.2 b k no)
    · exact .inl (h.1 b hb k)

omit [DecidableEq α] in
theorem got_somewhere : ∀ {l : List (Change α)} {G : List (Basis α)}, Honest G l →
    ∀ b, b ∈ final G l → b ∉ G → b.item ∈ l.flatMap (·.added)
  | [], _, _, _, hb, no => absurd hb no
  | c :: l, G, h, b, hb, no => by
    rw [List.flatMap_cons, List.mem_append]
    by_cases k : b ∈ c.bases
    · exact .inl (h.2.1 b k no)
    · exact .inr (got_somewhere h.2.2 b hb k)

/-- A group of changes, whatever they are, makes the same items valid as the changes one by one. -/
theorem group_is_exact {G : List (Basis α)} {s : State α} (g : Good G s) {l : List (Change α)}
    (h : Honest G l) (x : α) :
    x ∈ (update (final G l) (l.flatMap (·.removed)) (l.flatMap (·.added)) s).up ↔
      x ∈ (oneByOne l s).up :=
  history_does_not_matter (update_is_exact g (lost_somewhere h) (got_somewhere h))
    (oneByOne_good g h) x

/-- And it voids each item at most once, and brings back each at most once, however many changes
there are. -/
theorem group_visits_once {H : List (Basis α)} {s : State α} {removed added : List α}
    (past : ∀ x, s.place x < s.clock)
    (todo : ∀ x, x ∈ s.up → x ∈ removed ∨ ∃ b, b ∈ H ∧ b.item = x ∧ s.early b = true)
    (rest : ∀ b, b ∈ H → (sink H removed s).1.intact b = true →
      b.item ∈ (sink H removed s).1.up ∨ b.item ∈ (sink H removed s).2 ++ added) :
    (sink H removed s).2.Nodup ∧
      (rise H ((sink H removed s).2 ++ added) (sink H removed s).1).2.Nodup := by
  have w := sink_spec H removed s todo
  exact ⟨w.once, (rise_spec H _ _ w.based (fun x => by rw [w.place, w.clock]; exact past x)
    rest).2.2.2⟩

/-- In a group, an item that got a basis only has to be looked at if that basis holds already.
Otherwise, whatever completes the basis leads to the item. -/
theorem look_only_if_it_holds {G : List (Basis α)} {s : State α} {q : List α} {b : Basis α}
    (hb : b ∈ G) (not : s.intact b = false) {x : α} (last : (s.raise G x).intact b = true) :
    b.item ∈ q ++ users G x := by
  refine List.mem_append_right _ (mem_users.2 ⟨b, hb, ?_, rfl⟩)
  refine Classical.byContradiction fun use => ?_
  have : s.intact b = true := intact_iff.2 fun p hp => by
    have := intact_iff.1 last p hp
    simp only [State.raise, List.mem_cons] at this
    exact this.resolve_left fun e => use (e ▸ hp)
  rw [not] at this
  exact Bool.noConfusion this

/-! ## Patience

An item that needs a new place can wait until all its bases hold. Then none of them is late, so no
later update voids it in vain because of them. Only in loops, some item has to go first. -/

/-- If all bases of an item hold when it gets a new place, all of them are early. -/
theorem patience_leaves_none_late {G : List (Basis α)} {s : State α}
    (past : ∀ x, s.place x < s.clock) {x : α} (no : x ∉ s.up)
    (new : s.place x = 0 ∨ s.count G x = 0)
    (all : ∀ b, b ∈ G → b.item = x → s.intact b = true) :
    ∀ b, b ∈ G → b.item = x → (s.raise G x).early b = true := by
  intro b hb e
  have top : (s.raise G x).place x = s.clock := by simp [State.raise, new]
  refine early_iff.2 fun p hp => ?_
  have up := intact_iff.1 (all b hb e) p hp
  have ne : p ≠ x := fun e => no (e ▸ up)
  exact ⟨by simp [State.raise, up], by rw [e, top]; simpa [State.raise, ne] using past p⟩

/-- Nobody has to wait without need: if no void item has all its bases, but some has one that
holds, then an input of a basis of each such item is void as well. So the wait is for a loop, or for
something that is void for good. -/
theorem waits_for_something {G : List (Basis α)} {s : State α} {x : α}
    (h : ¬ ∀ b, b ∈ G → b.item = x → s.intact b = true) :
    ∃ b, b ∈ G ∧ b.item = x ∧ ∃ p, p ∈ b.inputs ∧ p ∉ s.up := by
  refine Classical.byContradiction fun none => h fun b hb e => intact_iff.2 fun p hp => ?_
  exact Classical.byContradiction fun hu => none ⟨b, hb, e, p, hp, hu⟩

end Cinderblock
