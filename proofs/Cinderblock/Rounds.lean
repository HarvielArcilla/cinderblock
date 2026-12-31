import Cinderblock.Engine

/-! # Rounds: many cores, and no pauses

A large change is planned in rounds. In each round, every item whose turn it is can be
handled at the same time, on any number of cores. The plan is made beside the graph, on the
state of one moment. Reads and other changes go on meanwhile. Then the plan is repaired for
what these changes touched, takes effect in one step, and is copied to the graph little by
little.

This file proves that each of these is safe. -/

namespace Cinderblock

set_option linter.unusedVariables false

variable {α : Type} [DecidableEq α]

/-! ## Any order gives the same result -/

/-- Some items with no early basis left are voided, one after another in any order. -/
inductive Drops (G : List (Basis α)) : State α → State α → Prop
  | done (s : State α) : Drops G s s
  | step {s t : State α} (x : α) : x ∈ s.up → s.count G x = 0 → Drops G (s.drop x) t → Drops G s t

/-- Nothing is left to void. -/
def Settled (G : List (Basis α)) (s : State α) : Prop := ∀ x, x ∈ s.up → s.count G x ≠ 0

theorem mem_drop {s : State α} {x y : α} : y ∈ (s.drop x).up ↔ y ∈ s.up ∧ y ≠ x := by
  simp [State.drop]

theorem Drops.frame {G : List (Basis α)} {s t : State α} (d : Drops G s t) :
    t.place = s.place ∧ t.clock = s.clock ∧ ∀ x, x ∈ t.up → x ∈ s.up := by
  induction d with
  | done s => exact ⟨rfl, rfl, fun _ h => h⟩
  | step x _ _ _ ih => exact ⟨ih.1, ih.2.1, fun y h => (mem_drop.1 (ih.2.2 y h)).1⟩

/-- A core can work with old news. If an item has no early basis left as far as one core
has heard, then it has none left at all, as items only become void meanwhile. -/
theorem old_news_is_safe {G : List (Basis α)} {s t : State α} (pl : t.place = s.place)
    (sub : ∀ x, x ∈ t.up → x ∈ s.up) {x : α} (h : s.count G x = 0) : t.count G x = 0 :=
  count_zero.2 fun b hb e => Bool.eq_false_iff.2 fun he => by
    have := early_mono pl sub he
    rw [count_zero.1 h b hb e] at this
    cases this

/-- Items that support each other with early bases are never voided. -/
theorem Drops.keeps {G : List (Basis α)} {s t : State α} (d : Drops G s t) (up : α → Prop)
    (sub : ∀ x, up x → x ∈ s.up)
    (based : ∀ x, up x → ∃ b, b ∈ G ∧ b.item = x ∧ ∀ p, p ∈ b.inputs → up p ∧ s.place p < s.place x) :
    ∀ x, up x → x ∈ t.up := by
  induction d with
  | done s => exact sub
  | step x hx zero _ ih =>
    refine ih (fun y hy => mem_drop.2 ⟨sub y hy, fun e => ?_⟩) based
    subst e
    obtain ⟨b, hb, e, all⟩ := based y hy
    have := count_zero.1 zero b hb e
    rw [early_iff.2 fun p hp => ⟨sub p (all p hp).1, e ▸ (all p hp).2⟩] at this
    cases this

/-- Whatever the order, and however many cores: once nothing is left to void, the same items
are valid. -/
theorem any_order_will_do {G : List (Basis α)} {s t u : State α} (dt : Drops G s t)
    (du : Drops G s u) (et : Settled G t) (eu : Settled G u) (x : α) : x ∈ t.up ↔ x ∈ u.up := by
  have one : ∀ {t u : State α}, Drops G s t → Drops G s u → Settled G t → x ∈ t.up → x ∈ u.up := by
    intro t u dt du et hx
    refine du.keeps (· ∈ t.up) dt.frame.2.2 (fun y hy => ?_) x hx
    refine Classical.byContradiction fun none => et y hy (count_zero.2 fun b hb e => ?_)
    refine Bool.eq_false_iff.2 fun he => none ⟨b, hb, e, fun p hp => ?_⟩
    rw [← dt.frame.1, ← e]
    exact early_iff.1 he p hp
  exact ⟨one dt du et, one du dt eu⟩

/-! ## Voiding in rounds -/

def State.dropAll (s : State α) (l : List α) : State α := { s with up := s.up.filter (· ∉ l) }

/-- What the items in a list pass on, for the next round. -/
def next (G : List (Basis α)) (l : List α) : List α := l.flatMap (users G)

/-- All items of a list that have to become void now, each once. -/
def falling (G : List (Basis α)) (q : List α) (s : State α) : List α :=
  (q.filter fun x => x ∈ s.up && s.count G x == 0).eraseDups

theorem nodup_once : ∀ (n : Nat) (l : List α), l.length ≤ n → l.eraseDups.Nodup
  | _, [], _ => by simp
  | n + 1, x :: l, h => by
    rw [List.eraseDups_cons, List.nodup_cons]
    refine ⟨by simp, nodup_once n _ ?_⟩
    have := List.length_filter_le (fun b => !b == x) l
    simp only [List.length_cons] at h
    omega

theorem mem_falling {G : List (Basis α)} {q : List α} {s : State α} {x : α} :
    x ∈ falling G q s ↔ x ∈ q ∧ x ∈ s.up ∧ s.count G x = 0 := by
  simp [falling]

theorem dropAll_shorter {G : List (Basis α)} {q : List α} {s : State α}
    (h : falling G q s ≠ []) : (s.dropAll (falling G q s)).up.length < s.up.length := by
  obtain ⟨x, hx⟩ := List.exists_mem_of_ne_nil _ h
  refine Nat.lt_of_le_of_ne (List.length_filter_le _ _) fun e => ?_
  have := List.length_filter_eq_length_iff.1 e x (mem_falling.1 hx).2.1
  simp only [decide_not, Bool.not_eq_eq_eq_not, Bool.not_true, decide_eq_false_iff_not] at this
  exact this hx

/-- `sink`, in rounds. Returns what became void in each. -/
def sinkRounds (G : List (Basis α)) (q : List α) (s : State α) : State α × List (List α) :=
  if h : falling G q s = [] then (s, [])
  else
    let r := sinkRounds G (next G (falling G q s)) (s.dropAll (falling G q s))
    (r.1, falling G q s :: r.2)
termination_by s.up.length
decreasing_by exact dropAll_shorter h

theorem mem_dropAll {s : State α} {l : List α} {y : α} :
    y ∈ (s.dropAll l).up ↔ y ∈ s.up ∧ y ∉ l := by
  simp [State.dropAll]

/-- A round is the same as one item after another. -/
theorem round_is_drops {G : List (Basis α)} : ∀ (l : List α) (s t : State α),
    (∀ x, x ∈ l → s.count G x = 0) → Drops G (s.dropAll l) t → Drops G s t
  | [], s, t, _, d => by
    have : s.dropAll [] = s := by
      cases s
      simp only [State.dropAll, State.mk.injEq, and_true]
      exact List.filter_eq_self.2 fun _ _ => by simp
    rwa [this] at d
  | x :: l, s, t, zero, d => by
    by_cases hx : x ∈ s.up
    · refine .step x hx (zero x (.head _)) (round_is_drops l _ _ (fun y hy => ?_) ?_)
      · exact old_news_is_safe (s := s) (t := s.drop x) rfl (fun z hz => (mem_drop.1 hz).1) (zero y (.tail _ hy))
      · have : (s.drop x).dropAll l = s.dropAll (x :: l) := by
          simp only [State.dropAll, State.drop, List.filter_filter]
          congr 1
          refine List.filter_congr fun y _ => ?_
          simp [Bool.and_comm, not_or]
        rwa [this]
    · refine round_is_drops l _ _ (fun y hy => zero y (.tail _ hy)) ?_
      have : s.dropAll (x :: l) = s.dropAll l := by
        simp only [State.dropAll]
        congr 1
        refine List.filter_congr fun y hy => ?_
        have : y ≠ x := fun e => hx (e ▸ hy)
        simp [this]
      rwa [this] at d

theorem sinkRounds_spec (G : List (Basis α)) (q : List α) (s : State α)
    (todo : ∀ x, x ∈ s.up → x ∈ q ∨ ∃ b, b ∈ G ∧ b.item = x ∧ s.early b = true) :
    Drops G s (sinkRounds G q s).1 ∧ Settled G (sinkRounds G q s).1 := by
  fun_induction sinkRounds G q s with
  | case1 q s h =>
    refine ⟨.done s, fun x hx zero => ?_⟩
    rcases todo x hx with hq | ⟨b, hb, e, he⟩
    · have := mem_falling.2 ⟨hq, hx, zero⟩
      rw [h] at this
      cases this
    · rw [count_zero.1 zero b hb e] at he
      cases he
  | case2 q s h r ih =>
    have ih := ih fun x hx => by
      obtain ⟨hx, stays⟩ := mem_dropAll.1 hx
      by_cases zero : s.count G x = 0
      · rcases todo x hx with hq | ⟨b, hb, e, he⟩
        · exact (stays (mem_falling.2 ⟨hq, hx, zero⟩)).elim
        · rw [count_zero.1 zero b hb e] at he
          cases he
      · obtain ⟨b, hb, e, he⟩ : ∃ b, b ∈ G ∧ b.item = x ∧ s.early b = true :=
          Classical.byContradiction fun none => zero (count_zero.2 fun b hb e =>
            Bool.eq_false_iff.2 fun he => none ⟨b, hb, e, he⟩)
        by_cases u : ∃ p, p ∈ b.inputs ∧ p ∈ falling G q s
        · obtain ⟨p, hp, hf⟩ := u
          exact .inl (List.mem_flatMap.2 ⟨p, hf, mem_users.2 ⟨b, hb, hp, e⟩⟩)
        · exact .inr ⟨b, hb, e, early_iff.2 fun p hp =>
            ⟨mem_dropAll.2 ⟨(early_iff.1 he p hp).1, fun f => u ⟨p, hp, f⟩⟩,
              (early_iff.1 he p hp).2⟩⟩
    exact ⟨round_is_drops _ _ _ (fun x hx => (mem_falling.1 hx).2.2) ih.1, ih.2⟩

/-- Rounds void exactly what the engine voids one by one. -/
theorem rounds_agree {G : List (Basis α)} {q : List α} {s : State α}
    (todo : ∀ x, x ∈ s.up → x ∈ q ∨ ∃ b, b ∈ G ∧ b.item = x ∧ s.early b = true) (x : α) :
    x ∈ (sinkRounds G q s).1.up ↔ x ∈ (sink G q s).1.up := by
  have w := sink_spec G q s todo
  have r := sinkRounds_spec G q s todo
  have drops : ∀ (q : List α) (s : State α), Drops G s (sink G q s).1 := by
    intro q s
    fun_induction sink G q s with
    | case1 s => exact .done s
    | case2 x q s h r ih => exact .step x h.1 h.2 ih
    | case3 x q s h ih => exact ih
  refine any_order_will_do r.1 (drops q s) r.2 (fun x hx zero => ?_) x
  obtain ⟨b, hb, e, he⟩ := w.based x hx
  rw [count_zero.1 zero b hb e] at he
  cases he

/-- Every item is handled in one round only. So rounds take no more steps in total than one by
one, and `n` steps in `r` rounds take at most about `n / cores + r` turns. -/
theorem each_once (G : List (Basis α)) (q : List α) (s : State α) :
    (sinkRounds G q s).2.flatten.Nodup ∧
      ∀ x, x ∈ (sinkRounds G q s).2.flatten ↔ x ∈ s.up ∧ x ∉ (sinkRounds G q s).1.up := by
  fun_induction sinkRounds G q s with
  | case1 q s h => simp
  | case2 q s h r ih =>
    have less : ∀ x, x ∈ r.1.up → x ∈ (s.dropAll (falling G q s)).up := by
      suffices ∀ (q : List α) (s : State α) x, x ∈ (sinkRounds G q s).1.up → x ∈ s.up from this _ _
      intro q s
      fun_induction sinkRounds G q s with
      | case1 q s h => exact fun _ h => h
      | case2 q s h r ih => exact fun x hx => (mem_dropAll.1 (ih x hx)).1
    constructor
    · rw [List.flatten_cons, List.nodup_append]
      refine ⟨nodup_once _ _ (Nat.le_refl _), ih.1, fun x hx y hy e => ?_⟩
      subst e
      exact (mem_dropAll.1 ((ih.2 x).1 hy).1).2 hx
    · intro x
      rw [List.flatten_cons, List.mem_append, ih.2, mem_dropAll]
      constructor
      · rintro (hx | ⟨⟨hx, _⟩, no⟩)
        · exact ⟨(mem_falling.1 hx).2.1, fun hu => (mem_dropAll.1 (less x hu)).2 hx⟩
        · exact ⟨hx, no⟩
      · rintro ⟨hx, no⟩
        by_cases f : x ∈ falling G q s
        · exact .inl f
        · exact .inr ⟨⟨hx, f⟩, no⟩

/-! ## Bringing back in rounds -/

/-- All items of a list that can become valid now, each once. -/
def rising (G : List (Basis α)) (q : List α) (s : State α) : List α :=
  (q.filter fun x => x ∉ s.up && G.any fun b => b.item = x && s.intact b).eraseDups

theorem mem_rising {G : List (Basis α)} {q : List α} {s : State α} {x : α} :
    x ∈ rising G q s ↔ x ∈ q ∧ x ∉ s.up ∧ ∃ b, b ∈ G ∧ b.item = x ∧ s.intact b = true := by
  simp [rising]

/-- Items of a round that need a new place get one each, in any order. All of these are later than
every place before. So of two items in a round, one can count as earlier than the other. This makes
fewer bases late than if they had the same place. -/
def State.raiseAll (s : State α) (G : List (Basis α)) (l : List α) : State α where
  up := l ++ s.up
  place y := if y ∈ l ∧ (s.place y = 0 ∨ s.count G y = 0) then s.clock + l.idxOf y else s.place y
  clock := s.clock + l.length + 1

theorem raiseAll_shorter {G : List (Basis α)} {q : List α} {s : State α}
    (h : rising G q s ≠ []) :
    (waiting G (s.raiseAll G (rising G q s))).length < (waiting G s).length := by
  obtain ⟨x, hx⟩ := List.exists_mem_of_ne_nil _ h
  obtain ⟨_, no, b, hb, e, _⟩ := mem_rising.1 hx
  have sub : waiting G (s.raiseAll G (rising G q s)) =
      (waiting G s).filter (· ∉ rising G q s) := by
    simp only [waiting, State.raiseAll, List.filter_filter]
    congr 1
    funext y
    simp [not_or]
  rw [sub]
  refine Nat.lt_of_le_of_ne (List.length_filter_le _ _) fun len => ?_
  have := List.length_filter_eq_length_iff.1 len x
    (List.mem_filter.2 ⟨List.mem_map.2 ⟨b, hb, e⟩, by simpa using no⟩)
  simp only [decide_not, Bool.not_eq_eq_eq_not, Bool.not_true, decide_eq_false_iff_not] at this
  exact this hx

/-- `rise`, in rounds. -/
def riseRounds (G : List (Basis α)) (q : List α) (s : State α) : State α :=
  if h : rising G q s = [] then s
  else riseRounds G (next G (rising G q s)) (s.raiseAll G (rising G q s))
termination_by (waiting G s).length
decreasing_by exact raiseAll_shorter h

/-- Every item of a round has a basis that held before the round, which is early at any of the new
places. -/
theorem riseRounds_spec (G : List (Basis α)) (q : List α) (s : State α)
    (based : ∀ x, x ∈ s.up → ∃ b, b ∈ G ∧ b.item = x ∧ s.early b = true)
    (past : ∀ x, s.place x < s.clock)
    (todo : ∀ b, b ∈ G → s.intact b = true → b.item ∈ s.up ∨ b.item ∈ q) :
    Good G (riseRounds G q s) := by
  fun_induction riseRounds G q s with
  | case1 q s h =>
    refine ⟨based, fun b hb i => ?_, past⟩
    refine Classical.byContradiction fun no => ?_
    have := mem_rising.2 ⟨(todo b hb i).resolve_left no, no, b, hb, rfl, i⟩
    rw [h] at this
    cases this
  | case2 q s h ih =>
    have mem : ∀ y, y ∈ (s.raiseAll G (rising G q s)).up ↔ y ∈ rising G q s ∨ y ∈ s.up := by
      simp [State.raiseAll]
    have pl : ∀ y, y ∈ s.up → (s.raiseAll G (rising G q s)).place y = s.place y := fun y hy => by
      simp [State.raiseAll, show y ∉ rising G q s from fun f => (mem_rising.1 f).2.1 hy]
    refine ih (fun y hy => ?_) (fun y => ?_) (fun b hb i => ?_)
    · have keep : ∀ b, b ∈ G → b.item = y → s.early b = true →
          (s.raiseAll G (rising G q s)).place y = s.place y →
          ∃ b, b ∈ G ∧ b.item = y ∧ (s.raiseAll G (rising G q s)).early b = true := by
        intro b hb e he same
        refine ⟨b, hb, e, early_iff.2 fun p hp => ?_⟩
        have := early_iff.1 he p hp
        exact ⟨(mem p).2 (.inr this.1), by rw [pl p this.1, e, same]; exact e ▸ this.2⟩
      rcases (mem y).1 hy with hy | hy
      · obtain ⟨_, _, b, hb, e, i⟩ := mem_rising.1 hy
        by_cases new : s.place y = 0 ∨ s.count G y = 0
        · have top : (s.raiseAll G (rising G q s)).place y = s.clock + (rising G q s).idxOf y := by
            simp [State.raiseAll, new, hy]
          refine ⟨b, hb, e, early_iff.2 fun p hp => ?_⟩
          have hp := intact_iff.1 i p hp
          exact ⟨(mem p).2 (.inr hp), by rw [e, top, pl p hp]; exact Nat.lt_add_right _ (past p)⟩
        · obtain ⟨c, hc, ec, he⟩ : ∃ b, b ∈ G ∧ b.item = y ∧ s.early b = true :=
            Classical.byContradiction fun none => new (.inr (count_zero.2 fun b hb e =>
              Bool.eq_false_iff.2 fun he => none ⟨b, hb, e, he⟩))
          exact keep c hc ec he (by simp [State.raiseAll, new])
      · obtain ⟨b, hb, e, he⟩ := based y hy
        exact keep b hb e he (pl y hy)
    · have := past y
      simp only [State.raiseAll]
      split
      · rename_i h
        have := List.idxOf_lt_length_iff.2 h.1
        omega
      · omega
    · by_cases use : ∃ p, p ∈ b.inputs ∧ p ∈ rising G q s
      · obtain ⟨p, hp, hr⟩ := use
        exact .inr (List.mem_flatMap.2 ⟨p, hr, mem_users.2 ⟨b, hb, hp, rfl⟩⟩)
      · have i : s.intact b = true := intact_iff.2 fun p hp =>
          ((mem p).1 (intact_iff.1 i p hp)).resolve_left fun f => use ⟨p, hp, f⟩
        rcases todo b hb i with hu | hq
        · exact .inl ((mem _).2 (.inr hu))
        · by_cases hu : b.item ∈ s.up
          · exact .inl ((mem _).2 (.inr hu))
          · exact .inl ((mem _).2 (.inl (mem_rising.2 ⟨hq, hu, b, hb, rfl, i⟩)))

/-- Items become valid one after another, in any order. Each only needs a basis that holds. -/
inductive Raises (G : List (Basis α)) : State α → State α → Prop
  | done (s : State α) : Raises G s s
  | step {s t : State α} (x : α) : x ∉ s.up → (∃ b, b ∈ G ∧ b.item = x ∧ s.intact b = true) →
      Raises G (s.raise G x) t → Raises G s t

/-- Whatever the order: once nothing is left that could become valid, the result is right. So an
item can return at the moment in which it gets back an early basis, while others that need
a new place wait. -/
theorem any_order_returns {G : List (Basis α)} {s t : State α} (r : Raises G s t)
    (based : ∀ x, x ∈ s.up → ∃ b, b ∈ G ∧ b.item = x ∧ s.early b = true)
    (past : ∀ x, s.place x < s.clock)
    (over : ∀ b, b ∈ G → t.intact b = true → b.item ∈ t.up) : Good G t := by
  induction r with
  | done s => exact ⟨based, over, past⟩
  | @step s t x no basis _ ih =>
    have mem : ∀ y, y ∈ (s.raise G x).up ↔ y = x ∨ y ∈ s.up := by simp [State.raise]
    have pl : ∀ y, y ∈ s.up → (s.raise G x).place y = s.place y := fun y hy => by
      simp [State.raise, show y ≠ x from fun e => no (e ▸ hy)]
    refine ih (fun y hy => ?_) (fun y => ?_) over
    · have keep : ∀ b, b ∈ G → b.item = y → s.early b = true →
          (s.raise G x).place y = s.place y →
          ∃ b, b ∈ G ∧ b.item = y ∧ (s.raise G x).early b = true := by
        intro b hb e he same
        refine ⟨b, hb, e, early_iff.2 fun p hp => ?_⟩
        have := early_iff.1 he p hp
        exact ⟨(mem p).2 (.inr this.1), by rw [pl p this.1, e, same]; exact e ▸ this.2⟩
      rcases (mem y).1 hy with rfl | hy
      · obtain ⟨b, hb, e, i⟩ := basis
        by_cases new : s.place y = 0 ∨ s.count G y = 0
        · have top : (s.raise G y).place y = s.clock := by simp [State.raise, new]
          refine ⟨b, hb, e, early_iff.2 fun p hp => ?_⟩
          have hp := intact_iff.1 i p hp
          exact ⟨(mem p).2 (.inr hp), by rw [e, top, pl p hp]; exact past p⟩
        · obtain ⟨c, hc, ec, he⟩ : ∃ b, b ∈ G ∧ b.item = y ∧ s.early b = true :=
            Classical.byContradiction fun none => new (.inr (count_zero.2 fun b hb e =>
              Bool.eq_false_iff.2 fun he => none ⟨b, hb, e, he⟩))
          exact keep c hc ec he (by simp [State.raise, new])
      · obtain ⟨b, hb, e, he⟩ := based y hy
        exact keep b hb e he (pl y hy)
    · have := past y
      simp only [State.raise]
      split <;> omega

/-- An item with an early basis keeps its place. So its return changes no count of others but
through the bases that hold again. -/
theorem returns_to_its_place {G : List (Basis α)} {s : State α} {x : α} {b : Basis α} (hb : b ∈ G)
    (e : b.item = x) (he : s.early b = true) (was : s.place x ≠ 0) :
    (s.raise G x).place = s.place := by
  have : s.count G x ≠ 0 := fun zero => by
    rw [count_zero.1 zero b hb e] at he
    cases he
  funext y
  simp only [State.raise]
  split
  · rename_i h
    rcases h.2 with h | h
    · exact (was h).elim
    · exact (this h).elim
  · rfl

/-- Void items have no early bases between updates. So their count starts at zero. -/
theorem void_counts_are_zero {G : List (Basis α)} {s : State α} (g : Good G s) {x : α}
    (h : x ∉ s.up) : s.count G x = 0 :=
  count_zero.2 fun b hb e => Bool.eq_false_iff.2 fun he =>
    h (e ▸ g.closed b hb (intact_iff.2 fun p hp => (early_iff.1 he p hp).1))

/-- When `x` becomes valid, the count of every other item, valid or void, stays right if it goes up
by one for each basis that uses `x` and is early now. So an item that has got back an early basis
can return to its old place, and its bases do not have to be looked at. -/
theorem count_is_kept_on_return (G : List (Basis α)) (s : State α) {x y : α} (ne : y ≠ x)
    (no : x ∉ s.up) : (s.raise G x).count G y = s.count G y +
      (G.filter fun b => (b.item = y && (s.raise G x).early b) && b.inputs.contains x).length := by
  rw [State.count, split_count _ fun b => b.inputs.contains x, State.count]
  congr 3
  funext b
  by_cases e : b.item = y
  · have py : (s.raise G x).place b.item = s.place b.item := by simp [State.raise, e, ne]
    have : ((s.raise G x).early b && !b.inputs.contains x) = s.early b := by
      rw [Bool.eq_iff_iff, Bool.and_eq_true, early_iff, early_iff, py]
      simp only [Bool.not_eq_true', List.contains_eq_mem, decide_eq_false_iff_not]
      have other : ∀ p, p ≠ x → ((p ∈ (s.raise G x).up ↔ p ∈ s.up) ∧
          (s.raise G x).place p = s.place p) := fun p hp => by simp [State.raise, hp]
      constructor
      · rintro ⟨h, hx⟩ p hp
        have o := other p fun e => hx (e ▸ hp)
        rw [← o.1, ← o.2]
        exact h p hp
      · intro h
        have hx : x ∉ b.inputs := fun hx => no (h x hx).1
        refine ⟨fun p hp => ?_, hx⟩
        have o := other p fun e => hx (e ▸ hp)
        rw [o.1, o.2]
        exact h p hp
    rw [Bool.and_assoc, this]
  · simp [e]

/-- How many bases of an item hold, early or not. -/
def State.holding (s : State α) (G : List (Basis α)) (x : α) : Nat :=
  (G.filter fun b => b.item = x && s.intact b).length

/-- When `x` becomes valid, the number of bases that hold goes up by one for each basis that uses
`x` and holds now. -/
theorem holding_goes_up (G : List (Basis α)) (s : State α) {x : α} (no : x ∉ s.up) (y : α) :
    (s.raise G x).holding G y = s.holding G y +
      (G.filter fun b => (b.item = y && (s.raise G x).intact b) && b.inputs.contains x).length := by
  rw [State.holding, split_count _ fun b => b.inputs.contains x, State.holding]
  congr 3
  funext b
  have mem : ∀ p, p ∈ (s.raise G x).up ↔ p = x ∨ p ∈ s.up := by simp [State.raise]
  have : ((s.raise G x).intact b && !b.inputs.contains x) = s.intact b := by
    rw [Bool.eq_iff_iff, Bool.and_eq_true, intact_iff, intact_iff]
    simp only [Bool.not_eq_true', List.contains_eq_mem, decide_eq_false_iff_not]
    constructor
    · rintro ⟨h, hx⟩ p hp
      exact ((mem p).1 (h p hp)).resolve_left fun e => hx (e ▸ hp)
    · exact fun h => ⟨fun p hp => (mem p).2 (.inr (h p hp)), fun hx => no (h x hx)⟩
  rw [Bool.and_assoc, this]

/-- No basis of a void item holds between updates. So the bases that it gains during an update are
all that it has, and nobody has to look at the others. -/
theorem gained_is_all {G : List (Basis α)} {s : State α} (g : Good G s) {x : α}
    (h : x ∉ s.up) : s.holding G x = 0 := by
  rw [State.holding, List.length_eq_zero_iff, List.filter_eq_nil_iff]
  intro b hb he
  simp only [Bool.and_eq_true, decide_eq_true_eq] at he
  exact h (he.1 ▸ g.closed b hb he.2)

/-- At a new place, all bases that hold are early. So their number is the count of the item. -/
theorem new_place_counts_all {G : List (Basis α)} {s : State α} (past : ∀ x, s.place x < s.clock)
    {x : α} (no : x ∉ s.up) (new : s.place x = 0 ∨ s.count G x = 0) :
    (s.raise G x).count G x = s.holding G x := by
  have top : (s.raise G x).place x = s.clock := by simp [State.raise, new]
  rw [State.count, State.holding]
  congr 2
  funext b
  by_cases e : b.item = x
  · have : (s.raise G x).early b = s.intact b := by
      rw [Bool.eq_iff_iff, early_iff, intact_iff, e, top]
      constructor
      · intro h p hp
        have ne : p ≠ x := fun e => by
          have := (h p hp).2
          rw [e, top] at this
          exact Nat.lt_irrefl _ this
        have := (h p hp).1
        simpa [State.raise, ne] using this
      · intro h p hp
        have ne : p ≠ x := fun e => no (e ▸ h p hp)
        exact ⟨by simp [State.raise, h p hp], by simpa [State.raise, ne] using past p⟩
    rw [this]
  · simp [e]

/-! ## Other changes during a plan -/

/-- A plan does not have to start from the truth. Take any guess of what is valid and of the
places, such as a plan for a graph that has changed since. If `q` has every item that the
guess supports wrongly, and `w` every one that it wrongly leaves void, then the result is
right. So after other changes, only the items that they touched have to be looked at. -/
theorem repair_is_exact {H : List (Basis α)} {guess : State α} {q w : List α}
    (past : ∀ x, guess.place x < guess.clock)
    (unsupported : ∀ x, x ∈ guess.up → x ∈ q ∨ ∃ b, b ∈ H ∧ b.item = x ∧ guess.early b = true)
    (missed : ∀ b, b ∈ H → (sinkRounds H q guess).1.intact b = true →
      b.item ∈ (sinkRounds H q guess).1.up ∨ b.item ∈ w) :
    Good H (riseRounds H w (sinkRounds H q guess).1) := by
  have r := sinkRounds_spec H q guess unsupported
  refine riseRounds_spec H w _ (fun x hx => ?_) (fun x => ?_) missed
  · exact Classical.byContradiction fun none => r.2 x hx (count_zero.2 fun b hb e =>
      Bool.eq_false_iff.2 fun he => none ⟨b, hb, e, he⟩)
  · rw [r.1.frame.1, r.1.frame.2.1]
    exact past x

/-- Only items with a late basis have to be looked at again after `sinkRounds`. If all bases
of an item were early, all are broken once it is void. -/
theorem only_late_bases_return {G : List (Basis α)} {s t : State α} (d : Drops G s t)
    (e : Settled G t) {b : Basis α} (hb : b ∈ G) (i : t.intact b = true) (no : b.item ∉ t.up)
    (was : b.item ∈ s.up) : s.early b = false := by
  refine Bool.eq_false_iff.2 fun he => no ?_
  refine d.keeps (fun x => x ∈ t.up ∨ x = b.item) (fun x hx => ?_) (fun x hx => ?_) _ (.inr rfl)
  · exact hx.elim (d.frame.2.2 x) fun e => e ▸ was
  · rcases hx with hx | rfl
    · obtain ⟨c, hc, ec, hec⟩ : ∃ b, b ∈ G ∧ b.item = x ∧ t.early b = true :=
        Classical.byContradiction fun none => e x hx (count_zero.2 fun b hb e =>
          Bool.eq_false_iff.2 fun he => none ⟨b, hb, e, he⟩)
      refine ⟨c, hc, ec, fun p hp => ?_⟩
      have := early_iff.1 hec p hp
      rw [d.frame.1, ec] at this
      exact ⟨.inl this.1, this.2⟩
    · exact ⟨b, hb, rfl, fun p hp => ⟨.inl (intact_iff.1 i p hp), (early_iff.1 he p hp).2⟩⟩

/-! ## Taking effect at once -/

/-- What is seen of an item: the plan if it says something, otherwise the graph. -/
def seen {β : Type} (graph : α → β) (plan : α → Option β) (x : α) : β := (plan x).getD (graph x)

def put {β : Type} (f : α → β) (x : α) (v : β) : α → β := fun y => if y = x then v else f y

/-- Copying an item from the plan to the graph changes nothing that is seen, in whatever order
that happens. So a plan takes effect when it is attached, and the copying can wait. -/
theorem copying_is_invisible {β : Type} (graph : α → β) (plan : α → Option β) (x : α) :
    seen (put graph x (seen graph plan x)) (put plan x none) = seen graph plan := by
  funext y
  by_cases h : y = x <;> simp [seen, put, h]

end Cinderblock
