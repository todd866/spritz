namespace Context

-- The secondary stream is evidence only. A delayed or disputed result
-- never gains permission to change the destination.
def recommend (safe current supported unambiguous timely : Bool) : Bool :=
  safe && current && supported && unambiguous && timely

theorem recommend_iff (s c p u t : Bool) :
    recommend s c p u t = true ↔ s = true ∧ c = true ∧ p = true ∧ u = true ∧ t = true := by
  simp [recommend, and_assoc]

def advance (prior : Nat) (valid same : Bool) : Nat :=
  if valid then if same then prior + 1 else 1 else 0

theorem interrupted (n : Nat) (same : Bool) : advance n false same = 0 := rfl
theorem changed (n : Nat) : advance n true false = 1 := rfl

end Context

def main : IO Unit := do
  for s in [false,true] do
    for c in [false,true] do
      for p in [false,true] do
        for u in [false,true] do
          for t in [false,true] do
            IO.println s!"{s} {c} {p} {u} {t} {Context.recommend s c p u t}"
      for n in [0,1,2] do
        IO.println s!"{n} {s} {c} {Context.advance n s c}"
