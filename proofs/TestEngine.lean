import Cinderblock
open Cinderblock
-- run on random graphs with loops, against a plain fixpoint; also undone removals
def truth (G : List (Basis Nat)) (n : Nat) : List Nat := Id.run do
  let mut v : List Nat := []
  for _ in [0:n+1] do
    for b in G do
      if b.inputs.all (· ∈ v) && !(b.item ∈ v) then v := b.item :: v
  return v
def same (a b : List Nat) := a.all (· ∈ b) && b.all (· ∈ a)
def main : IO Unit := do
  let mut ok := 0; let mut maxv := 0; let mut undone := 0
  for seed in [0:150] do
    IO.setRandSeed seed
    let n := 14
    let mut G : List (Basis Nat) := []
    let mut s : State Nat := ⟨[], fun _ => 0, 1⟩
    for _ in [0:40] do
      let mut rem : List (Basis Nat) := []
      let mut add : List (Basis Nat) := []
      for b in G do if (← IO.rand 0 5) == 0 then rem := b :: rem
      for _ in [0:(← IO.rand 0 5)] do
        let k ← IO.rand 0 3
        let mut l := []
        for _ in [0:k] do l := (← IO.rand 0 (n-1)) :: l
        add := ⟨← IO.rand 0 (n-1), l⟩ :: add
      let H := (G.filter fun b => !(rem.any fun c => c.item == b.item && c.inputs == b.inputs)) ++ add
      let old := s
      s := update H (rem.map (·.item)) (add.map (·.item)) s
      unless same s.up (truth H n) do throw (IO.userError "wrong")
      let back := update G (add.map (·.item)) (rem.map (·.item)) s
      unless same back.up old.up do throw (IO.userError "undo wrong")
      undone := undone+1; ok := ok+1; maxv := max maxv s.up.length; G := H
  IO.println s!"{ok} updates right, {undone} undone, up to {maxv} valid"
#eval main
#print axioms update_is_exact
#print axioms no_wasted_work
#print axioms removal_is_near_optimal
#print axioms rise_cost
#print axioms count_is_kept
#print axioms sharing_changes_nothing
#print axioms history_does_not_matter
#print axioms order_lasts
