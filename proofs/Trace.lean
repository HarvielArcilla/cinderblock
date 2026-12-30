import Cinderblock
open Cinderblock
/-! Runs the proved engine on random updates with loops, and prints them with the valid
items after each. The Rust engine has to get the same: `tests/graph.rs`. -/

def main : IO Unit := do
  for seed in [0:200] do
    IO.setRandSeed seed
    let n ← IO.rand 3 16
    IO.println s!"new {n}"
    let mut all : List (Basis Nat) := []
    let mut gone : List Nat := []
    let mut s : State Nat := ⟨[], fun _ => 0, 1⟩
    let graph := fun (all : List (Basis Nat)) (gone : List Nat) => all.filter fun b => !(b.item ∈ gone)
    for _ in [0:60] do
      let kind ← IO.rand 0 9
      let x ← IO.rand 0 (n-1)
      if kind < 5 then
        let k ← if kind == 0 then pure 0 else IO.rand 1 3
        let mut l := []
        for _ in [0:k] do l := (← IO.rand 0 (n-1)) :: l
        IO.println s!"add {x} {" ".intercalate (l.map toString)}"
        all := ⟨x, l⟩ :: all
        s := update (graph all gone) [] [x] s
      else if kind < 8 then
        let y ← IO.rand 0 (n-1)
        IO.println s!"remove {x} {y}"
        gone := x :: y :: gone
        s := update (graph all gone) [x, y] [] s
      else
        IO.println s!"restore {x}"
        gone := gone.filter (· ≠ x)
        s := update (graph all gone) [] [x] s
      IO.println s!"valid {" ".intercalate ((List.range n).filter (· ∈ s.up) |>.map toString)}"

#eval main
