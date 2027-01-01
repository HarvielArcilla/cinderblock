/-! # Copies of the log on other servers

A follower copies the log of a leader. Both can fail, logs can lose their ends, and a follower can
become a leader. So two logs can go different ways, and a server that comes back has to find out
whether its log is still the beginning of another one.

Each server that starts to write first puts a mark with a new number into its log. This file shows
that it is enough to compare one mark: if the last marks before the end of the shorter log are the
same, then all before that is the same. -/

namespace Cinderblock.Replication

/-- What is in a log. -/
inductive Entry (δ : Type) where
  | mark : Nat → Entry δ
  | data : δ → Entry δ

variable {δ σ : Type}

/-- The last mark of a log. -/
def last : List (Entry δ) → Option Nat
  | [] => none
  | e :: l => match last l, e with
    | some n, _ => some n
    | none, .mark n => some n
    | none, .data _ => none

theorem last_append_data (l : List (Entry δ)) (d : δ) : last (l ++ [.data d]) = last l := by
  induction l with
  | nil => rfl
  | cons e l ih => simp only [List.cons_append, last, ih]

theorem last_append_mark (l : List (Entry δ)) (n : Nat) : last (l ++ [.mark n]) = some n := by
  induction l with
  | nil => rfl
  | cons e l ih => simp only [List.cons_append, last, ih]

/-- All servers. `truth n` is the log of the one server that writes after mark `n`, as long as it
ever was. Nobody knows it. -/
structure World (δ : Type) where
  log : Nat → List (Entry δ)
  /-- The mark after which a server writes now. -/
  writes : Nat → Option Nat
  truth : Nat → Option (List (Entry δ))

/-- Every beginning of a log is a beginning of what was written after its last mark. -/
def Fits (truth : Nat → Option (List (Entry δ))) (l : List (Entry δ)) : Prop :=
  ∀ q, q <+: l → ∀ n, last q = some n → ∃ t, truth n = some t ∧ q <+: t

def put {β : Type} (f : Nat → β) (k : Nat) (v : β) : Nat → β := fun i => if i = k then v else f i

/-- What a leader checks when a follower asks to go on after its log `f`: that its own log is at
least as long, and has the same last mark there. -/
def Accepts (l f : List (Entry δ)) : Prop :=
  f.length ≤ l.length ∧ last f ≠ none ∧ last (l.take f.length) = last f

/-- Everything that can happen, in any order. -/
inductive Step : World δ → World δ → Prop
  /-- A server starts to write, with a mark that is new. -/
  | start (w : World δ) (s n : Nat) (new : w.truth n = none) :
      Step w ⟨put w.log s (w.log s ++ [.mark n]), put w.writes s (some n),
        put w.truth n (some (w.log s ++ [.mark n]))⟩
  | write (w : World δ) (s n : Nat) (d : δ) (h : w.writes s = some n) :
      Step w ⟨put w.log s (w.log s ++ [.data d]), w.writes,
        put w.truth n (some (w.log s ++ [.data d]))⟩
  /-- A server stops, and loses any part of the end of its log. -/
  | crash (w : World δ) (s : Nat) (l : List (Entry δ)) (h : l <+: w.log s) :
      Step w ⟨put w.log s l, put w.writes s none, w.truth⟩
  /-- A follower goes on where its log ends. The leader has checked only one mark. -/
  | follow (w : World δ) (s t k : Nat) (h : Accepts (w.log t) (w.log s)) :
      Step w ⟨put w.log s (w.log s ++ ((w.log t).drop (w.log s).length).take k),
        put w.writes s none, w.truth⟩
  /-- A follower starts anew with any beginning of the log of a leader. -/
  | copy (w : World δ) (s t k : Nat) :
      Step w ⟨put w.log s ((w.log t).take k), put w.writes s none, w.truth⟩
  /-- A server replaces its log by a shorter one that starts with a new mark. -/
  | compact (w : World δ) (s n : Nat) (l : List δ) (new : w.truth n = none) :
      Step w ⟨put w.log s (.mark n :: l.map .data), put w.writes s (some n),
        put w.truth n (some (.mark n :: l.map .data))⟩

structure Good (w : World δ) : Prop where
  fits : ∀ s, Fits w.truth (w.log s)
  whole : ∀ s n, w.writes s = some n → w.truth n = some (w.log s) ∧ last (w.log s) = some n
  /-- Nobody else writes after the same mark. -/
  one : ∀ s t n, w.writes s = some n → w.writes t = some n → s = t

theorem Fits.shorter {truth : Nat → Option (List (Entry δ))} {l k : List (Entry δ)}
    (h : Fits truth l) (p : k <+: l) : Fits truth k :=
  fun q hq => h q (hq.trans p)

/-- The one check is enough: what the leader accepts is a beginning of its log. -/
theorem one_mark_is_enough {truth : Nat → Option (List (Entry δ))} {l f : List (Entry δ)}
    (hl : Fits truth l) (hf : Fits truth f) (h : Accepts l f) : f <+: l := by
  obtain ⟨len, some, same⟩ := h
  obtain ⟨n, hn⟩ := Option.ne_none_iff_exists'.1 some
  obtain ⟨t, ht, a⟩ := hf f (List.prefix_refl f) n hn
  obtain ⟨t', ht', b⟩ := hl _ (List.take_prefix f.length l) n (same.trans hn)
  rw [ht] at ht'
  cases ht'
  have : f = l.take f.length := by
    have a := List.prefix_iff_eq_take.1 a
    have b := List.prefix_iff_eq_take.1 b
    rw [List.length_take, Nat.min_eq_left len] at b
    exact a.trans b.symm
  rw [this]
  exact List.take_prefix _ _

theorem Fits.grow {truth : Nat → Option (List (Entry δ))} {l : List (Entry δ)} (h : Fits truth l)
    {n : Nat} {new : List (Entry δ)} (more : ∀ t, truth n = some t → t <+: new) :
    Fits (put truth n (some new)) l := by
  intro q hq m hm
  obtain ⟨t, ht, p⟩ := h q hq m hm
  by_cases e : m = n
  · subst e
    exact ⟨new, by simp [put], p.trans (more t ht)⟩
  · exact ⟨t, by simpa [put, e] using ht, p⟩

/-- A log that got one more entry, and is now all that was written after its last mark. -/
theorem Fits.append {truth : Nat → Option (List (Entry δ))} {l : List (Entry δ)} {e : Entry δ}
    {n : Nat} (h : Fits truth l) (hn : last (l ++ [e]) = some n)
    (ht : truth n = some (l ++ [e])) : Fits truth (l ++ [e]) := by
  intro q hq m hm
  rcases List.prefix_concat_iff.1 hq with rfl | hq
  · rw [hn] at hm
    cases hm
    exact ⟨_, ht, List.prefix_refl _⟩
  · exact h q hq m hm

theorem last_data (l : List δ) : last (l.map Entry.data) = none := by
  induction l with
  | nil => rfl
  | cons d l ih => simp only [List.map_cons, last, ih]

/-- Whatever happens, no log contradicts what was written. -/
theorem step_good {w v : World δ} (h : Step w v) (g : Good w) : Good v := by
  have quiet : ∀ (s : Nat) (l : List (Entry δ)), Fits w.truth l →
      Good ⟨put w.log s l, put w.writes s none, w.truth⟩ := by
    intro s l hl
    refine ⟨fun r => ?_, fun r n hr => ?_, fun r t n hr ht => ?_⟩
    · by_cases e : r = s
      · simpa [put, e] using hl
      · simpa [put, e] using g.fits r
    · by_cases e : r = s
      · simp [put, e] at hr
      · simp only [put, e, if_false] at hr ⊢
        exact g.whole r n hr
    · by_cases e : r = s
      · simp [put, e] at hr
      · by_cases k : t = s
        · simp [put, k] at ht
        · simp only [put, e, k, if_false] at hr ht
          exact g.one r t n hr ht
  -- A server that writes after a new mark `n`, with the log `l`.
  have fresh : ∀ (s n : Nat) (l : List (Entry δ)), w.truth n = none → last l = some n →
      Fits (put w.truth n (some l)) l →
      Good ⟨put w.log s l, put w.writes s (some n), put w.truth n (some l)⟩ := by
    intro s n l new hl fit
    have other : ∀ r m, w.writes r = some m → m ≠ n := by
      intro r m hr e
      have := (g.whole r m hr).1
      rw [e, new] at this
      cases this
    refine ⟨fun r => ?_, fun r m hr => ?_, fun r t m hr ht => ?_⟩
    · by_cases e : r = s
      · simpa [put, e] using fit
      · simpa [put, e] using (g.fits r).grow (fun t ht => by rw [new] at ht; cases ht)
    · by_cases e : r = s
      · simp only [put, e, if_true, Option.some.injEq] at hr ⊢
        subst hr
        simpa using hl
      · simp only [put, e, if_false] at hr ⊢
        simpa [other r m hr] using g.whole r m hr
    · by_cases e : r = s <;> by_cases k : t = s
      · rw [e, k]
      · simp only [put, e, k, if_true, if_false, Option.some.injEq] at hr ht
        exact absurd hr.symm (other t m ht)
      · simp only [put, e, k, if_true, if_false, Option.some.injEq] at hr ht
        exact absurd ht.symm (other r m hr)
      · simp only [put, e, k, if_false] at hr ht
        exact g.one r t m hr ht
  cases h with
  | start s n new =>
    refine fresh s n _ new (last_append_mark _ n) ?_
    exact Fits.append ((g.fits s).grow fun t ht => by rw [new] at ht; cases ht)
      (last_append_mark _ n) (by simp [put])
  | write s n d h =>
    obtain ⟨ht, hl⟩ := g.whole s n h
    have more : ∀ t, w.truth n = some t → t <+: w.log s ++ [.data d] := by
      intro t e
      rw [ht] at e
      cases e
      exact List.prefix_append _ _
    have hl' : last (w.log s ++ [.data d]) = some n := by rw [last_append_data, hl]
    refine ⟨fun r => ?_, fun r m hr => ?_, g.one⟩
    · by_cases e : r = s
      · simp only [put, e, if_true]
        exact Fits.append ((g.fits s).grow more) hl' (by simp [put])
      · simpa only [put, e, if_false] using (g.fits r).grow more
    · by_cases e : r = s
      · subst e
        rw [h] at hr
        cases hr
        simpa [put] using hl'
      · have ne : m ≠ n := fun k => e (g.one r s n (k ▸ hr) h)
        simpa [put, e, ne] using g.whole r m hr
  | crash s l h => exact quiet s l ((g.fits s).shorter h)
  | follow s t k h =>
    refine quiet s _ ((g.fits t).shorter ?_)
    obtain ⟨r, e⟩ := one_mark_is_enough (g.fits t) (g.fits s) h
    rw [← e, List.drop_left]
    exact (List.prefix_append_right_inj _).2 (List.take_prefix _ _)
  | copy s t k => exact quiet s _ ((g.fits t).shorter (List.take_prefix _ _))
  | compact s n l new =>
    have hl : last (.mark n :: l.map Entry.data) = some n := by simp only [last, last_data]
    refine fresh s n _ new hl fun q hq m hm => ?_
    refine ⟨_, ?_, hq⟩
    have : m = n := by
      match q, hq, hm with
      | [], _, hm => cases hm
      | e :: q, hq, hm =>
        obtain ⟨rfl, _⟩ := List.cons_prefix_cons.1 hq
        have only : ∃ k : List δ, q = k.map Entry.data := by
          have hq := (List.cons_prefix_cons.1 ‹_ :: q <+: _›).2
          refine ⟨l.take q.length, ?_⟩
          rw [List.map_take]
          exact List.prefix_iff_eq_take.1 hq
        obtain ⟨k, rfl⟩ := only
        simp only [last, last_data] at hm
        exact (Option.some.inj hm).symm
    simp [put, this]

/-- After any history that starts with empty logs. -/
inductive Reached : World δ → Prop
  | empty : Reached ⟨fun _ => [], fun _ => none, fun _ => none⟩
  | step {w v : World δ} : Reached w → Step w v → Reached v

theorem reached_good {w : World δ} (h : Reached w) : Good w := by
  induction h with
  | empty =>
    constructor
    · intro s q hq n hn
      rw [List.prefix_nil.1 hq] at hn
      cases hn
    · intro s n h
      cases h
    · intro s t n h
      cases h
  | step _ s ih => exact step_good s ih

/-- A server that comes back is only allowed to go on if the leader has all of its log. Otherwise
there is something that the leader does not have, and the server starts anew. -/
theorem follower_is_a_beginning {w : World δ} (h : Reached w) {leader follower : Nat}
    (a : Accepts (w.log leader) (w.log follower)) : w.log follower <+: w.log leader :=
  one_mark_is_enough ((reached_good h).fits _) ((reached_good h).fits _) a

/-- So a follower is what the leader was some time ago: the leader gets to where it is now from there
by the rest of its log. `apply` is whatever an entry does. -/
theorem follower_was_the_leader (apply : σ → Entry δ → σ) (s : σ) {f l : List (Entry δ)}
    (h : f <+: l) : ∃ rest, l = f ++ rest ∧ l.foldl apply s = rest.foldl apply (f.foldl apply s) := by
  obtain ⟨rest, rfl⟩ := h
  exact ⟨rest, rfl, List.foldl_append⟩

/-- A change that a follower has confirmed is in its log at the same place, so it is not lost when this
follower takes over, whatever the old leader has lost. -/
theorem confirmed_is_kept {f l : List (Entry δ)} (h : f <+: l) {i : Nat} (confirmed : i < f.length) :
    f[i]? = l[i]? := by
  obtain ⟨rest, rfl⟩ := h
  rw [List.getElem?_append_left confirmed]

/-- The position alone would not be enough: two logs of the same length can differ. -/
theorem length_is_not_enough (a b : δ) :
    ∃ l f : List (Entry δ), f.length ≤ l.length ∧ last f ≠ none ∧ ¬ f <+: l :=
  ⟨[.mark 1, .data a], [.mark 2, .data b], Nat.le_refl _, by simp [last], by
    simp⟩

/-! ### Entries have a length in bytes

Logs are compared by bytes, and the end of one log can be in the middle of an entry of another one. So it
matters which marks count as before the end: those that *begin* before it. -/

/-- How many bytes a log has. -/
def bytes (size : Entry δ → Nat) : List (Entry δ) → Nat
  | [] => 0
  | x :: l => size x + bytes size l

/-- The entries that begin before byte `e`. -/
def begun (size : Entry δ → Nat) : Nat → List (Entry δ) → List (Entry δ)
  | _, [] => []
  | e, x :: l => if e = 0 then [] else x :: begun size (e - size x) l

/-- The entries that end at byte `e` or before it. -/
def ended (size : Entry δ → Nat) : Nat → List (Entry δ) → List (Entry δ)
  | _, [] => []
  | e, x :: l => if size x ≤ e then x :: ended size (e - size x) l else []

theorem bytes_append (size : Entry δ → Nat) (k l : List (Entry δ)) :
    bytes size (k ++ l) = bytes size k + bytes size l := by
  induction k with
  | nil => simp [bytes]
  | cons x k ih => simp only [List.cons_append, bytes, ih]; omega

theorem begun_is_a_beginning (size : Entry δ → Nat) (e : Nat) (l : List (Entry δ)) :
    begun size e l <+: l := by
  induction l generalizing e with
  | nil => exact List.prefix_refl _
  | cons x l ih =>
    simp only [begun]; split
    · exact List.nil_prefix
    · exact List.cons_prefix_cons.2 ⟨rfl, ih _⟩

theorem begun_reaches (size : Entry δ → Nat) (e : Nat) (l : List (Entry δ)) (h : e ≤ bytes size l) :
    e ≤ bytes size (begun size e l) := by
  induction l generalizing e with
  | nil => exact h
  | cons x l ih =>
    simp only [begun]; split
    · omega
    · have := ih (e - size x) (by simp only [bytes] at h; omega)
      simp only [bytes]; omega

/-- What the leader checks, in bytes. -/
def AcceptsBytes (size : Entry δ → Nat) (l f : List (Entry δ)) : Prop :=
  bytes size f ≤ bytes size l ∧ last f ≠ none ∧ last (begun size (bytes size f) l) = last f

/-- The one check is enough in bytes too, for entries of any length. -/
theorem one_mark_is_enough_in_bytes (size : Entry δ → Nat) (some_ : ∀ x, 0 < size x)
    {truth : Nat → Option (List (Entry δ))} {l f : List (Entry δ)}
    (hl : Fits truth l) (hf : Fits truth f) (h : AcceptsBytes size l f) : f <+: l := by
  obtain ⟨len, some, same⟩ := h
  obtain ⟨n, hn⟩ := Option.ne_none_iff_exists'.1 some
  obtain ⟨t, ht, a⟩ := hf f (List.prefix_refl f) n hn
  have p := begun_is_a_beginning size (bytes size f) l
  obtain ⟨t', ht', b⟩ := hl _ p n (same.trans hn)
  rw [ht] at ht'
  cases ht'
  rcases List.prefix_or_prefix_of_prefix a b with h | h
  · exact h.trans p
  · obtain ⟨rest, e⟩ := h
    have far := begun_reaches size _ l len
    have sum := congrArg (bytes size) e
    rw [bytes_append] at sum
    cases rest with
    | nil => rw [List.append_nil] at e; rw [← e]; exact p
    | cons x rest =>
      have := some_ x
      simp only [bytes] at sum
      omega

/-- To count only the marks that end before it would be wrong: the log of the follower can end in the
middle of a mark that it does not have. -/
theorem end_of_a_mark_is_not_enough (d : δ) : ∃ (size : Entry δ → Nat) (l f : List (Entry δ)),
    (∀ x, 0 < size x) ∧ bytes size f ≤ bytes size l ∧ last f ≠ none ∧
    last (ended size (bytes size f) l) = last f ∧ ¬ f <+: l :=
  ⟨fun | .mark _ => 3 | .data _ => 1, [.mark 1, .mark 2], [.mark 1, .data d],
    fun x => by cases x <;> simp, by simp [bytes], by simp [last], by simp [bytes, ended, last], by simp⟩

/-! ### Who takes over

The leader has failed. Which follower has every change that was confirmed? The longest log is the wrong
answer, as a compaction makes logs shorter. So each start, each compaction and each promotion begins
a new *rank*, which is in the log. The right answer is the highest rank, and the longest log of
that rank. -/

namespace Choice

/-- How far a server is: the rank of its log, and how much of it there is. -/
structure Place where
  rank : Nat
  len : Nat

/-- `p` is not further than `q`. -/
def Place.le (p q : Place) : Prop := p.rank < q.rank ∨ p.rank = q.rank ∧ p.len ≤ q.len

theorem Place.le_trans {p q r : Place} (a : p.le q) (b : q.le r) : p.le r := by
  simp only [Place.le] at *; omega

/-- All that happens: which changes a rank begins with, those that were added to it, the last rank, how
far each server is, and which changes were confirmed by which server. -/
structure State (C S : Type) where
  base : Nat → C → Prop
  log : Nat → List C
  last : Nat
  at_ : S → Place
  confirmed : C → S → Prop

variable {C S : Type}

/-- Whether a server that is at `p` has the change `c`. -/
def State.has (s : State C S) (p : Place) (c : C) : Prop :=
  s.base p.rank c ∨ c ∈ (s.log p.rank).take p.len

/-- What can happen. Nothing is said about when, or about which servers fail. -/
inductive Step [DecidableEq S] : State C S → State C S → Prop
  /-- The leader makes a change. -/
  | write (s : State C S) (c : C) :
    Step s { s with log := fun r => if r = s.last then s.log r ++ [c] else s.log r }
  /-- A server copies more, or gets a full copy. -/
  | copy (s : State C S) (i : S) (p : Place) (on : (s.at_ i).le p) (last : p.rank ≤ s.last)
      (len : p.len ≤ (s.log p.rank).length) :
    Step s { s with at_ := fun j => if j = i then p else s.at_ j }
  /-- A server confirms a change that it has. -/
  | confirm (s : State C S) (c : C) (i : S) (have_ : s.has (s.at_ i) c) (now : (s.at_ i).rank = s.last) :
    Step s { s with confirmed := fun d j => s.confirmed d j ∨ d = c ∧ j = i }
  /-- A new rank, from a log that has what was confirmed: a compaction, a start, or a promotion. -/
  | next (s : State C S) (base : C → Prop) (all : ∀ c i, s.confirmed c i → base c) :
    Step s { s with last := s.last + 1,
                    base := fun r => if r = s.last + 1 then base else s.base r,
                    log := fun r => if r = s.last + 1 then [] else s.log r }

/-- Each server has what it confirmed, and so has every place that is further. -/
structure Good (s : State C S) : Prop where
  known : ∀ i, (s.at_ i).rank ≤ s.last ∧ (s.at_ i).len ≤ (s.log (s.at_ i).rank).length
  kept : ∀ c i, s.confirmed c i → ∀ p : Place, (s.at_ i).le p → p.rank ≤ s.last → s.has p c

theorem step_good [DecidableEq S] {s t : State C S} (h : Step s t) (g : Good s) : Good t := by
  cases h with
  | write c =>
    refine ⟨fun i => ⟨(g.known i).1, ?_⟩, fun d i hd p hp hr => ?_⟩
    · have := (g.known i).2
      dsimp only; split <;> simp <;> omega
    · rcases g.kept d i hd p hp hr with h | h
      · exact .inl h
      · refine .inr ?_
        dsimp only; split
        · rw [List.take_append]; exact List.mem_append_left _ h
        · exact h
  | copy i p on last len =>
    refine ⟨fun j => ?_, fun d j hd q hq hr => ?_⟩
    · dsimp only; split
      · exact ⟨last, len⟩
      · exact g.known j
    · refine g.kept d j hd q ?_ hr
      dsimp only at hq; split at hq
      · next e => subst e; exact Place.le_trans on hq
      · exact hq
  | confirm c i have_ now =>
    refine ⟨g.known, fun d j hd p hp hr => ?_⟩
    rcases hd with hd | ⟨rfl, rfl⟩
    · exact g.kept d j hd p hp hr
    · have e : p.rank = (s.at_ j).rank ∧ (s.at_ j).len ≤ p.len := by
        simp only [Place.le] at hp; dsimp only at hr; omega
      rcases have_ with h | h
      · exact .inl (e.1 ▸ h)
      · refine .inr ?_
        dsimp only; rw [e.1]
        exact (List.take_subset_take_left _ e.2) h
  | next base all =>
    refine ⟨fun i => ?_, fun d i hd p hp hr => ?_⟩
    · have := g.known i
      have n : (s.at_ i).rank ≠ s.last + 1 := by omega
      dsimp only; rw [if_neg n]; exact ⟨by omega, this.2⟩
    · by_cases n : p.rank = s.last + 1
      · exact .inl (by dsimp only; rw [if_pos n]; exact all d i hd)
      · have := g.kept d i hd p hp (by dsimp only at hr; omega)
        simpa [State.has, n] using this

/-- The state after any number of steps. -/
inductive Reached [DecidableEq S] : State C S → Prop
  | start (at_ : S → Place) (h : ∀ i, at_ i = ⟨0, 0⟩) :
    Reached ⟨fun _ _ => False, fun _ => [], 0, at_, fun _ _ => False⟩
  | step {s t} : Reached s → Step s t → Reached t

theorem reached_good [DecidableEq S] {s : State C S} (h : Reached s) : Good s := by
  induction h with
  | start at_ h => exact ⟨fun i => by simp [h i], fun _ _ h => h.elim⟩
  | step _ h ih => exact step_good h ih

/-- **The choice is right.** Compare some servers, and take one that is furthest. It has every change that
one of the servers in the comparison confirmed. -/
theorem furthest_has_all [DecidableEq S] {s : State C S} (h : Reached s) {among : S → Prop} {best : S}
    (far : ∀ i, among i → (s.at_ i).le (s.at_ best)) {c : C} {i : S} (here : among i)
    (told : s.confirmed c i) : s.has (s.at_ best) c :=
  (reached_good h).kept c i told _ (far i here) ((reached_good h).known best).1

/-- The longest log is not the right choice: after a compaction, a server with an older and longer log does
not have what another one confirmed. -/
theorem longest_is_not_enough : ∃ s : State Nat Bool, Reached s ∧ ∃ c, s.confirmed c true ∧
    (s.at_ true).len < (s.at_ false).len ∧ ¬ s.has (s.at_ false) c := by
  have a := Reached.start (C := Nat) (fun _ : Bool => ⟨0, 0⟩) fun _ => rfl
  have a := a.step (.write _ 1)
  have a := a.step (.write _ 2)
  have a := a.step (.copy _ false ⟨0, 2⟩ (by simp [Place.le]) (by simp) (by simp))
  have a := a.step (.next _ (fun c => c = 1 ∨ c = 2) (by simp))
  have a := a.step (.write _ 3)
  have a := a.step (.copy _ true ⟨1, 1⟩ (by simp [Place.le]) (by simp) (by simp))
  have a := a.step (.confirm _ 3 true (by simp [State.has]) (by simp))
  exact ⟨_, a, 3, by simp, by simp, by simp [State.has]⟩

end Choice

end Cinderblock.Replication
