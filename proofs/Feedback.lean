namespace Feedback

def save (native current fresh confirmed : Bool) : Bool :=
  native && current && fresh && confirmed

theorem save_iff (n c f y : Bool) :
    save n c f y = true ↔ n = true ∧ c = true ∧ f = true ∧ y = true := by
  simp [save, and_assoc]

def main : IO Unit := do
  for n in [false,true] do
    for c in [false,true] do
      for f in [false,true] do
        for y in [false,true] do
          IO.println s!"{n} {c} {f} {y} {save n c f y}"
end Feedback
def main := Feedback.main
