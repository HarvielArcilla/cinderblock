import Cinderblock.Limits

/-! # The engine

The complete algorithm in memory, as a program: bases are added and removed in any
order, also in loops.

Each valid item has a place: the time at which it became valid. A basis is early if its
inputs are valid and have earlier places than its item. Only early bases are counted. As
places cannot decrease all the way around a loop, items in a loop cannot keep each other
valid, and counting is safe.

An update has two passes. `sink` voids what has no early basis left. `rise` makes valid
what has a basis whose inputs are all valid. -/

namespace Cinderblock

set_option linter.unusedVariables false

variable {α : Type} [DecidableEq α]

structure State (α : Type) where
  /-- The valid items. -/
  up : List α
  /-- When each of them became valid, or 0 for never. Void items keep theirs. -/
  place : α → Nat
  clock : Nat

/-- All inputs of `b` are valid. -/
def State.intact (s : State α) (b : Basis α) : Bool := b.inputs.all (· ∈ s.up)

/-- All inputs of `b` are valid, and were so before its item. -/
def State.early (s : State α) (b : Basis α) : Bool :=
  b.inputs.all fun p => p ∈ s.up && s.place p < s.place b.item

/-- The number of early bases of `x`. The engine stores it. -/
def State.count (s : State α) (G : List (Basis α)) (x : α) : Nat :=
  (G.filter fun b => b.item = x && s.early b).length

/-- The items with a basis that uses `x`, once for each such basis. -/
def users (G : List (Basis α)) (x : α) : List α :=
  (G.filter fun b => b.inputs.contains x).map (·.item)

def State.drop (s : State α) (x : α) : State α := { s with up := s.up.filter (· ≠ x) }

/-- An item that comes back gets its old place if it has an early basis there. Otherwise it
gets a new one. -/
def State.raise (s : State α) (G : List (Basis α)) (x : α) : State α where
  up := x :: s.up
  place y := if y = x ∧ (s.place x = 0 ∨ s.count G x = 0) then s.clock else s.place y
  clock := s.clock + 1

theorem drop_shorter {s : State α} {x : α} (h : x ∈ s.up) :
    (s.drop x).up.length < s.up.length := by
  refine Nat.lt_of_le_of_ne (List.length_filter_le _ _) fun e => ?_
  have := List.length_filter_eq_length_iff.1 e x h
  simp at this

/-- Voids everything that has no early basis left, starting from the items in a list.
Returns what became void as well. -/
def sink (G : List (Basis α)) : List α → State α → State α × List α
  | [], s => (s, [])
  | x :: q, s =>
    if h : x ∈ s.up ∧ s.count G x = 0 then
      let r := sink G (users G x ++ q) (s.drop x)
      (r.1, x :: r.2)
    else sink G q s
termination_by q s => (s.up.length, q.length)
decreasing_by
  · exact .left _ _ (drop_shorter h.1)
  · exact .right _ (Nat.lt_succ_self _)

/-- The items that have a basis at all, but are not valid. -/
def waiting (G : List (Basis α)) (s : State α) : List α :=
  (G.map (·.item)).filter (· ∉ s.up)

theorem waiting_shorter {G : List (Basis α)} {s : State α} {x : α}
    (h : x ∉ s.up ∧ ∃ b, b ∈ G ∧ b.item = x ∧ s.intact b = true) :
    (waiting G (s.raise G x)).length < (waiting G s).length := by
  obtain ⟨no, b, hb, e, -⟩ := h
  have sub : waiting G (s.raise G x) = (waiting G s).filter (· ≠ x) := by
    simp only [waiting, State.raise, List.filter_filter]
    congr 1
    funext y
    simp [not_or]
  rw [sub]
  refine Nat.lt_of_le_of_ne (List.length_filter_le _ _) fun len => ?_
  have := List.length_filter_eq_length_iff.1 len x
    (List.mem_filter.2 ⟨List.mem_map.2 ⟨b, hb, e⟩, by simpa using no⟩)
  simp at this

/-- Makes everything valid that has an intact basis, starting from the items in a list.
Returns what became valid as well. The order is first come, first served, which keeps places
close to the number of steps from sources. The proofs do not depend on it. -/
def rise (G : List (Basis α)) : List α → State α → State α × List α
  | [], s => (s, [])
  | x :: q, s =>
    if h : x ∉ s.up ∧ ∃ b, b ∈ G ∧ b.item = x ∧ s.intact b = true then
      let r := rise G (q ++ users G x) (s.raise G x)
      (r.1, x :: r.2)
    else rise G q s
termination_by q s => ((waiting G s).length, q.length)
decreasing_by
  · exact .left _ _ (waiting_shorter h)
  · exact .right _ (Nat.lt_succ_self _)

/-- One update: the bases become `G`. `removed` are the items that lost one, `added`
those that got one. -/
def update (G : List (Basis α)) (removed added : List α) (s : State α) : State α :=
  let r := sink G removed s
  (rise G (r.2 ++ added) r.1).1

/-! ## It is right -/

/-- What is true between updates. -/
structure Good (G : List (Basis α)) (s : State α) : Prop where
  based : ∀ x, x ∈ s.up → ∃ b, b ∈ G ∧ b.item = x ∧ s.early b = true
  closed : ∀ b, b ∈ G → s.intact b = true → b.item ∈ s.up
  past : ∀ x, s.place x < s.clock

theorem early_iff {s : State α} {b : Basis α} :
    s.early b = true ↔ ∀ p, p ∈ b.inputs → p ∈ s.up ∧ s.place p < s.place b.item := by
  simp [State.early]

theorem intact_iff {s : State α} {b : Basis α} :
    s.intact b = true ↔ ∀ p, p ∈ b.inputs → p ∈ s.up := by
  simp [State.intact]

/-- Every valid item in a good state is valid by definition, and the other way around. -/
theorem Good.exact {G : List (Basis α)} {s : State α} (g : Good G s) (x : α) :
    x ∈ s.up ↔ Valid (· ∈ G) x := by
  constructor
  · suffices h : ∀ n x, s.place x < n → x ∈ s.up → Valid (· ∈ G) x from h _ x (Nat.lt_succ_self _)
    intro n
    induction n with
    | zero => intro x h; omega
    | succ n ih =>
      intro x hn hx
      obtain ⟨b, hb, rfl, e⟩ := g.based x hx
      refine .derived b hb fun p hp => ?_
      have := early_iff.1 e p hp
      exact ih p (by omega) this.1
  · exact Closed.up (up := (· ∈ s.up)) fun b hb all => g.closed b hb (intact_iff.2 all)

theorem count_zero {G : List (Basis α)} {s : State α} {x : α} :
    s.count G x = 0 ↔ ∀ b, b ∈ G → b.item = x → s.early b = false := by
  simp [State.count, List.filter_eq_nil_iff]

theorem mem_users {G : List (Basis α)} {x y : α} :
    y ∈ users G x ↔ ∃ b, b ∈ G ∧ x ∈ b.inputs ∧ b.item = y := by
  simp [users, and_assoc]

/-- What `sink` leaves behind. -/
structure Sunk (G : List (Basis α)) (s : State α) (r : State α × List α) : Prop where
  place : r.1.place = s.place
  clock : r.1.clock = s.clock
  up : ∀ x, x ∈ s.up ↔ x ∈ r.1.up ∨ x ∈ r.2
  apart : ∀ x, x ∈ r.2 → x ∉ r.1.up
  based : ∀ x, x ∈ r.1.up → ∃ b, b ∈ G ∧ b.item = x ∧ r.1.early b = true
  lost : ∀ x, x ∈ r.2 → ∀ b, b ∈ G → b.item = x → r.1.early b = false
  once : r.2.Nodup

theorem early_mono {s t : State α} (pl : t.place = s.place) (sub : ∀ x, x ∈ t.up → x ∈ s.up)
    {b : Basis α} (h : t.early b = true) : s.early b = true :=
  early_iff.2 fun p hp => ⟨sub p (early_iff.1 h p hp).1, pl ▸ (early_iff.1 h p hp).2⟩

theorem sink_spec (G : List (Basis α)) (q : List α) (s : State α)
    (todo : ∀ x, x ∈ s.up → x ∈ q ∨ ∃ b, b ∈ G ∧ b.item = x ∧ s.early b = true) :
    Sunk G s (sink G q s) := by
  fun_induction sink G q s with
  | case1 s =>
    exact ⟨rfl, rfl, by simp, by simp, fun x hx => (todo x hx).resolve_left (by simp),
      by simp, by simp⟩
  | case2 x q s h r ih =>
    have mem : ∀ y, y ∈ (s.drop x).up ↔ y ∈ s.up ∧ y ≠ x := by simp [State.drop]
    have w := ih fun y hy => by
      obtain ⟨hy, ne⟩ := (mem y).1 hy
      rcases todo y hy with hq | ⟨b, hb, e, he⟩
      · exact .inl (List.mem_append_right _ ((List.mem_cons.1 hq).resolve_left ne))
      · by_cases u : x ∈ b.inputs
        · exact .inl (List.mem_append_left _ (mem_users.2 ⟨b, hb, u, e⟩))
        · exact .inr ⟨b, hb, e, early_iff.2 fun p hp =>
            ⟨(mem p).2 ⟨(early_iff.1 he p hp).1, fun ep => u (ep ▸ hp)⟩, (early_iff.1 he p hp).2⟩⟩
    have less : ∀ y, y ∈ r.1.up → y ∈ s.up ∧ y ≠ x := fun y hy =>
      (mem y).1 ((w.up y).2 (.inl hy))
    refine ⟨w.place, w.clock, fun y => ?_, fun y hy => ?_, w.based, fun y hy => ?_, ?_⟩
    · have := w.up y
      rw [mem] at this
      by_cases e : y = x
      · simp [e, h.1]
      · simpa [e] using this
    · rcases List.mem_cons.1 hy with rfl | hy
      · exact fun hu => (less _ hu).2 rfl
      · exact w.apart y hy
    · rcases List.mem_cons.1 hy with rfl | hy
      · intro b hb e
        refine Bool.eq_false_iff.2 fun he => ?_
        have := early_mono (s := s) w.place (fun z hz => (less z hz).1) he
        rw [count_zero.1 h.2 b hb e] at this
        cases this
      · exact w.lost y hy
    · exact List.nodup_cons.2 ⟨fun hx => ((mem x).1 ((w.up x).2 (.inr hx))).2 rfl, w.once⟩
  | case3 x q s h ih =>
    refine ih fun y hy => (todo y hy).elim (fun hq => ?_) .inr
    rcases List.mem_cons.1 hq with rfl | hq
    · refine .inr (Classical.byContradiction fun none => h ⟨hy, count_zero.2 fun b hb e => ?_⟩)
      exact Bool.eq_false_iff.2 fun he => none ⟨b, hb, e, he⟩
    · exact .inl hq

theorem rise_spec (G : List (Basis α)) (q : List α) (s : State α)
    (based : ∀ x, x ∈ s.up → ∃ b, b ∈ G ∧ b.item = x ∧ s.early b = true)
    (past : ∀ x, s.place x < s.clock)
    (todo : ∀ b, b ∈ G → s.intact b = true → b.item ∈ s.up ∨ b.item ∈ q) :
    Good G (rise G q s).1 ∧ (∀ x, x ∈ (rise G q s).1.up ↔ x ∈ s.up ∨ x ∈ (rise G q s).2) ∧
      (∀ x, x ∈ (rise G q s).2 → x ∉ s.up) ∧ (rise G q s).2.Nodup := by
  fun_induction rise G q s with
  | case1 s =>
    exact ⟨⟨based, fun b hb i => (todo b hb i).resolve_right (by simp), past⟩,
      by simp, by simp, by simp⟩
  | case2 x q s h r ih =>
    obtain ⟨no, b₀, hb₀, e₀, i₀⟩ := h
    have pl : ∀ y, y ∈ s.up → (s.raise G x).place y = s.place y := fun y hy => by
      simp [State.raise, show y ≠ x from fun e => no (e ▸ hy)]
    have mem : ∀ y, y ∈ (s.raise G x).up ↔ y = x ∨ y ∈ s.up := by simp [State.raise]
    obtain ⟨g, u, a, n⟩ := ih
      (fun y hy => by
        rcases (mem y).1 hy with rfl | hy
        · by_cases new : s.place y = 0 ∨ s.count G y = 0
          · have top : (s.raise G y).place y = s.clock := by simp [State.raise, new]
            refine ⟨b₀, hb₀, e₀, early_iff.2 fun p hp => ?_⟩
            have hp := intact_iff.1 i₀ p hp
            exact ⟨(mem p).2 (.inr hp), by rw [e₀, top, pl p hp]; exact past p⟩
          · have top : (s.raise G y).place y = s.place y := by simp [State.raise, new]
            obtain ⟨b, hb, e, he⟩ : ∃ b, b ∈ G ∧ b.item = y ∧ s.early b = true :=
              Classical.byContradiction fun none => new (.inr (count_zero.2 fun b hb e =>
                Bool.eq_false_iff.2 fun he => none ⟨b, hb, e, he⟩))
            refine ⟨b, hb, e, early_iff.2 fun p hp => ?_⟩
            have := early_iff.1 he p hp
            exact ⟨(mem p).2 (.inr this.1), by rw [pl p this.1, e, top]; exact e ▸ this.2⟩
        · obtain ⟨b, hb, e, he⟩ := based y hy
          refine ⟨b, hb, e, early_iff.2 fun p hp => ?_⟩
          have := early_iff.1 he p hp
          exact ⟨(mem p).2 (.inr this.1), by rw [pl p this.1, e, pl y hy]; exact e ▸ this.2⟩)
      (fun y => by
        have := past y
        simp only [State.raise]
        split <;> omega)
      (fun b hb i => by
        by_cases use : x ∈ b.inputs
        · exact .inr (List.mem_append_right _ (mem_users.2 ⟨b, hb, use, rfl⟩))
        · have : s.intact b = true := intact_iff.2 fun p hp =>
            ((mem p).1 (intact_iff.1 i p hp)).resolve_left fun e => use (e ▸ hp)
          rcases todo b hb this with hu | hq
          · exact .inl ((mem _).2 (.inr hu))
          · rcases List.mem_cons.1 hq with e | hq
            · exact .inl ((mem _).2 (.inl e))
            · exact .inr (List.mem_append_left _ hq))
    refine ⟨g, fun y => ?_, fun y hy => ?_, ?_⟩
    · rw [u y, mem, List.mem_cons]
      constructor
      · rintro ((h | h) | h)
        · exact .inr (.inl h)
        · exact .inl h
        · exact .inr (.inr h)
      · rintro (h | h | h)
        · exact .inl (.inr h)
        · exact .inl (.inl h)
        · exact .inr h
    · rcases List.mem_cons.1 hy with rfl | hy
      · exact no
      · exact fun hu => a y hy ((mem y).2 (.inr hu))
    · exact List.nodup_cons.2 ⟨fun hx => a x hx ((mem x).2 (.inl rfl)), n⟩
  | case3 x q s h ih =>
    refine ih based past fun b hb i => (todo b hb i).elim .inl fun hq => ?_
    rcases List.mem_cons.1 hq with e | hq
    · exact .inl (Classical.byContradiction fun no => h ⟨e ▸ no, b, hb, e, i⟩)
    · exact .inr hq

/-- Before anything is stored. -/
theorem good_start : Good ([] : List (Basis α)) ⟨[], fun _ => 0, 1⟩ :=
  ⟨by simp, by simp, by simp⟩

/-- Whatever bases are added and removed at once, and whatever loops they form, an update
leads from a good state to a good state. By `Good.exact`, exactly the right items are
valid then. -/
theorem update_is_exact {G H : List (Basis α)} {s : State α} (g : Good G s)
    {removed added : List α} (gone : ∀ b, b ∈ G → b ∉ H → b.item ∈ removed)
    (new : ∀ b, b ∈ H → b ∉ G → b.item ∈ added) : Good H (update H removed added s) := by
  have w := sink_spec H removed s fun x hx => by
    obtain ⟨b, hb, e, he⟩ := g.based x hx
    by_cases h : b ∈ H
    · exact .inr ⟨b, h, e, he⟩
    · exact .inl (e ▸ gone b hb h)
  refine (rise_spec H _ _ w.based (fun x => ?_) fun b hb i => ?_).1
  · rw [w.place, w.clock]
    exact g.past x
  · by_cases h : b ∈ G
    · have i' : s.intact b = true := intact_iff.2 fun p hp =>
        (w.up p).2 (.inl (intact_iff.1 i p hp))
      exact ((w.up _).1 (g.closed b h i')).imp id fun h => List.mem_append_left _ h
    · exact .inr (List.mem_append_right _ (new b hb h))

/-- Two good states for the same bases have the same valid items. So a removal that is
undone leaves no trace, and neither the order of updates nor that of the steps matters. -/
theorem history_does_not_matter {G : List (Basis α)} {s t : State α} (gs : Good G s)
    (gt : Good G t) (x : α) : x ∈ s.up ↔ x ∈ t.up := by
  rw [gs.exact, gt.exact]

/-! ## Explanations -/

/-- Every valid item can be explained by an early basis, whose inputs have earlier places.
So following such bases ends at sources, and never goes in circles. -/
theorem why_ends {G : List (Basis α)} {s : State α} (g : Good G s) {x : α} (h : x ∈ s.up) :
    ∃ b, b ∈ G ∧ b.item = x ∧ ∀ p, p ∈ b.inputs → p ∈ s.up ∧ s.place p < s.place x := by
  obtain ⟨b, hb, rfl, e⟩ := g.based x h
  exact ⟨b, hb, rfl, early_iff.1 e⟩

/-! ## What it costs -/

/-- The number of queue entries that `sink` handles. -/
def sinkSteps (G : List (Basis α)) : List α → State α → Nat
  | [], _ => 0
  | x :: q, s =>
    if x ∈ s.up ∧ s.count G x = 0 then 1 + sinkSteps G (users G x ++ q) (s.drop x)
    else 1 + sinkSteps G q s
termination_by q s => (s.up.length, q.length)
decreasing_by
  · rename_i h
    exact .left _ _ (drop_shorter h.1)
  · exact .right _ (Nat.lt_succ_self _)

/-- One step for each item in the request, and one for each time that a basis uses an item
that became void. Nothing depends on the size of the database. -/
theorem sink_cost (G : List (Basis α)) (q : List α) (s : State α) :
    sinkSteps G q s = q.length + ((sink G q s).2.map fun x => (users G x).length).sum := by
  fun_induction sink G q s with
  | case1 s => simp [sinkSteps]
  | case2 x q s h r ih =>
    rw [sinkSteps, if_pos h, ih]
    simp only [r, List.length_append, List.length_cons, List.map_cons, List.sum_cons]
    omega
  | case3 x q s h ih =>
    rw [sinkSteps, if_neg h, ih, List.length_cons]
    omega

/-- The number of queue entries that `rise` handles. -/
def riseSteps (G : List (Basis α)) : List α → State α → Nat
  | [], _ => 0
  | x :: q, s =>
    if h : x ∉ s.up ∧ ∃ b, b ∈ G ∧ b.item = x ∧ s.intact b = true then
      1 + riseSteps G (q ++ users G x) (s.raise G x)
    else 1 + riseSteps G q s
termination_by q s => ((waiting G s).length, q.length)
decreasing_by
  · exact .left _ _ (waiting_shorter h)
  · exact .right _ (Nat.lt_succ_self _)

/-- The same for what becomes valid. -/
theorem rise_cost (G : List (Basis α)) (q : List α) (s : State α) :
    riseSteps G q s = q.length + ((rise G q s).2.map fun x => (users G x).length).sum := by
  fun_induction rise G q s with
  | case1 s => simp [riseSteps]
  | case2 x q s h r ih =>
    rw [riseSteps, dif_pos h, ih]
    simp only [r, List.length_append, List.length_cons, List.map_cons, List.sum_cons]
    omega
  | case3 x q s h ih =>
    rw [riseSteps, dif_neg h, ih, List.length_cons]
    omega

omit [DecidableEq α] in
theorem split_count (p q : Basis α → Bool) : ∀ G : List (Basis α),
    (G.filter p).length = (G.filter fun b => p b && !q b).length +
      (G.filter fun b => p b && q b).length
  | [] => rfl
  | b :: G => by
    have := split_count p q G
    cases hp : p b <;> cases hq : q b <;> simp [hp, hq] at this ⊢ <;> omega

/-- The stored count stays right if it goes down by one for each early basis that uses the
item that became void. So a step takes constant time, and no basis is searched for. -/
theorem count_is_kept (G : List (Basis α)) (s : State α) (x y : α) :
    s.count G y = (s.drop x).count G y +
      (G.filter fun b => (b.item = y && s.early b) && b.inputs.contains x).length := by
  rw [State.count, split_count _ fun b => b.inputs.contains x, State.count]
  congr 3
  funext b
  have : (s.drop x).early b = (s.early b && !b.inputs.contains x) := by
    rw [Bool.eq_iff_iff, Bool.and_eq_true, early_iff, early_iff]
    simp only [State.drop, List.mem_filter, Bool.not_eq_true', List.contains_eq_mem,
      decide_eq_false_iff_not, decide_eq_true_eq]
    constructor
    · exact fun h => ⟨fun p hp => ⟨(h p hp).1.1, (h p hp).2⟩, fun hx => (h x hx).1.2 rfl⟩
    · exact fun h p hp => ⟨⟨(h.1 p hp).1, fun e => h.2 (e ▸ hp)⟩, (h.1 p hp).2⟩
  rw [this, Bool.and_assoc]

/-- Nothing is voided in vain: if every intact basis is early, `sink` voids exactly the
items that lose their last basis, and `rise` finds nothing to do. This is so as long as no
item gets another basis on inputs that became valid after it. See also `Ordered`. -/
theorem no_wasted_work {G H : List (Basis α)} {s : State α} (g : Good G s)
    (sub : ∀ b, b ∈ H → b ∈ G) {removed : List α}
    (gone : ∀ b, b ∈ G → b ∉ H → b.item ∈ removed)
    (none_late : ∀ b, b ∈ H → s.intact b = true → s.early b = true) (x : α) :
    x ∈ (sink H removed s).2 ↔ x ∈ s.up ∧ ¬ Valid (· ∈ H) x := by
  have w := sink_spec H removed s fun x hx => by
    obtain ⟨b, hb, e, he⟩ := g.based x hx
    by_cases h : b ∈ H
    · exact .inr ⟨b, h, e, he⟩
    · exact .inl (e ▸ gone b hb h)
  have good : Good H (sink H removed s).1 := by
    refine ⟨w.based, fun b hb i => ?_, fun x => ?_⟩
    · have i' : s.intact b = true := intact_iff.2 fun p hp =>
        (w.up p).2 (.inl (intact_iff.1 i p hp))
      have e : (sink H removed s).1.early b = true := early_iff.2 fun p hp =>
        ⟨intact_iff.1 i p hp, w.place ▸ (early_iff.1 (none_late b hb i') p hp).2⟩
      refine ((w.up _).1 (g.closed b (sub b hb) i')).resolve_right fun l => ?_
      rw [w.lost _ l b hb rfl] at e
      cases e
    · rw [w.place, w.clock]
      exact g.past x
  rw [← good.exact, w.up]
  exact ⟨fun h => ⟨.inr h, w.apart x h⟩, fun h => h.1.resolve_left h.2⟩

/-- If each basis uses only items that were first valid before its own, as when a basis is
recorded together with its item, then no basis is ever late, and places never change. This
holds for `no_wasted_work` however often items are removed and brought back. -/
def Ordered (G : List (Basis α)) (s : State α) : Prop :=
  ∀ b, b ∈ G → 0 < s.place b.item ∧ ∀ p, p ∈ b.inputs → s.place p < s.place b.item

theorem Ordered.none_late {G : List (Basis α)} {s : State α} (o : Ordered G s) (b : Basis α)
    (hb : b ∈ G) (i : s.intact b = true) : s.early b = true :=
  early_iff.2 fun p hp => ⟨intact_iff.1 i p hp, (o b hb).2 p hp⟩

theorem rise_keeps_places (G : List (Basis α)) (q : List α) (s : State α) (o : Ordered G s) :
    (rise G q s).1.place = s.place := by
  fun_induction rise G q s with
  | case1 s => rfl
  | case2 x q s h r ih =>
    obtain ⟨no, b, hb, e, i⟩ := h
    have same : (s.raise G x).place = s.place := by
      have : ¬(s.place x = 0 ∨ s.count G x = 0) := by
        rintro (z | z)
        · have := (o b hb).1
          rw [e] at this; omega
        · have := count_zero.1 z b hb e
          rw [o.none_late b hb i] at this
          cases this
      funext y
      simp [State.raise, this]
    exact (ih fun b hb => by rw [same]; exact o b hb).trans same
  | case3 x q s h ih => exact ih o

theorem order_lasts {G H : List (Basis α)} {s : State α} (g : Good G s) (o : Ordered H s)
    {removed added : List α} (gone : ∀ b, b ∈ G → b ∉ H → b.item ∈ removed) :
    (update H removed added s).place = s.place := by
  have w := sink_spec H removed s fun x hx => by
    obtain ⟨b, hb, e, he⟩ := g.based x hx
    by_cases h : b ∈ H
    · exact .inr ⟨b, h, e, he⟩
    · exact .inl (e ▸ gone b hb h)
  exact (rise_keeps_places H _ _ fun b hb => by rw [w.place]; exact o b hb).trans w.place

/-- How often bases use items in `F`, if no basis has more than `k` inputs. -/
theorem uses_of_broken {k : Nat} {F : List α} (nodup : F.Nodup) : ∀ G : List (Basis α),
    (∀ b, b ∈ G → b.inputs.length ≤ k) →
    (F.map fun x => (users G x).length).sum ≤ k * (broken G F).length
  | [], _ => by
    have : ∀ l : List α, (l.map fun x => (users ([] : List (Basis α)) x).length).sum = 0 := by
      intro l
      induction l with
      | nil => rfl
      | cons a l ih => simpa [users] using ih
    simp [this]
  | b :: G, small => by
    have ih := uses_of_broken nodup G fun c h => small c (.tail _ h)
    have split : ∀ l : List α, (l.map fun x => (users (b :: G) x).length).sum =
        (l.filter fun x => b.inputs.contains x).length +
          (l.map fun x => (users G x).length).sum := by
      intro l
      induction l with
      | nil => rfl
      | cons a l ih =>
        rw [List.map_cons, List.sum_cons, ih, List.map_cons, List.sum_cons]
        by_cases h : b.inputs.contains a = true
        · simp only [users, List.filter_cons, h, if_true, List.map_cons, List.length_cons]
          omega
        · simp only [users, List.filter_cons, h, if_false, Bool.false_eq_true]
          omega
    rw [split]
    have le : (F.filter fun x => b.inputs.contains x).length ≤ b.inputs.length :=
      holes_suffice (R := fun x y => x = y)
        (fun x hx => ⟨x, by simpa using (List.mem_filter.1 hx).2, rfl⟩)
        ((nodup.sublist List.filter_sublist).imp fun ne y h => ne (h.1.trans h.2.symm))
    have hb := small b (.head _)
    by_cases h : b.inputs.any (fun p => decide (p ∈ F)) = true
    · rw [broken, List.filter_cons, if_pos h, List.length_cons, Nat.mul_succ]
      rw [broken] at ih
      omega
    · have none : F.filter (fun x => b.inputs.contains x) = [] :=
        List.filter_eq_nil_iff.2 fun x hx hc =>
          h (List.any_eq_true.2 ⟨x, by simpa using hc, by simpa using hx⟩)
      rw [none, broken, List.filter_cons, if_neg h]
      rw [broken] at ih
      simpa using ih

/-- A removal takes at most `k` steps for each basis that breaks, and one for each item in
the request. Any engine that knows which bases are intact has to change the former. If no
basis is late, the broken bases are exactly those that use an item that is lost for good,
by `no_wasted_work`. -/
theorem removal_is_near_optimal {k : Nat} {G : List (Basis α)} {s : State α} {q : List α}
    (small : ∀ b, b ∈ G → b.inputs.length ≤ k)
    (todo : ∀ x, x ∈ s.up → x ∈ q ∨ ∃ b, b ∈ G ∧ b.item = x ∧ s.early b = true) :
    sinkSteps G q s ≤ q.length + k * (broken G (sink G q s).2).length := by
  rw [sink_cost]
  exact Nat.add_le_add_left (uses_of_broken (sink_spec G q s todo).once G small) _

/-! ## Shared sets of inputs

Many items often have the same inputs, such as all parts of one document that were
processed by the same model. The engine stores such a set once, as an item of its own: the
set is based on its members, and each of the items on the set. This is the same kind of
graph, so everything above applies to it. -/

/-- The graph with each set of inputs as an item of its own. -/
inductive SharedSets (G : Graph α) : Graph (α ⊕ List α)
  | set (b : Basis α) : G b → SharedSets G ⟨.inr b.inputs, b.inputs.map .inl⟩
  | item (b : Basis α) : G b → SharedSets G ⟨.inl b.item, [.inr b.inputs]⟩

omit [DecidableEq α] in
/-- The same items are valid. -/
theorem sharing_changes_nothing (G : Graph α) (x : α) :
    Valid (SharedSets G) (.inl x) ↔ Valid G x := by
  constructor
  · suffices h : ∀ y, Valid (SharedSets G) y →
        (∀ x, y = .inl x → Valid G x) ∧ ∀ l, y = .inr l → ∀ p, p ∈ l → Valid G p from
      fun v => (h _ v).1 x rfl
    intro y v
    induction v with
    | derived r on _ ih =>
      cases on with
      | set b hb =>
        refine ⟨fun x e => (by cases e), fun l e p hp => ?_⟩
        cases e
        exact (ih (.inl p) (List.mem_map.2 ⟨p, hp, rfl⟩)).1 p rfl
      | item b hb =>
        refine ⟨fun x e => ?_, fun l e => (by cases e)⟩
        cases e
        exact .derived b hb fun p hp => (ih (.inr b.inputs) (.head _)).2 _ rfl p hp
  · intro v
    induction v with
    | derived b hb _ ih =>
      refine Valid.derived _ (SharedSets.item b hb) fun p hp => ?_
      obtain rfl : p = .inr b.inputs := by simpa using hp
      refine Valid.derived _ (SharedSets.set b hb) fun p hp => ?_
      obtain ⟨i, hi, rfl⟩ := List.mem_map.1 hp
      exact ih i hi

/-- For a set, the engine stores the latest place of its members. That is enough to tell
whether a basis is early. -/
theorem latest_is_enough {β : Type} (place : β → Nat) (n : Nat) : ∀ (members : List β) (first : Nat),
    members.foldl (fun m x => max m (place x)) first < n ↔
      first < n ∧ ∀ x, x ∈ members → place x < n
  | [], first => by simp
  | x :: l, first => by
    rw [List.foldl_cons, latest_is_enough place n l, Nat.max_lt]
    simp [and_assoc]

end Cinderblock
