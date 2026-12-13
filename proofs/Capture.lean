namespace Capture

-- Exact insertion boundaries are checked independently of the observed caret.
-- A still-selected insertion may only be inspected locally.
def access (anchored settled caret selection : Bool) : Nat :=
  if anchored && settled then
    if caret && !selection then 2 else if selection && !caret then 1 else 0
  else 0

theorem writable (a s c r : Bool) : access a s c r = 2 ↔
    a = true ∧ s = true ∧ c = true ∧ r = false := by
  cases a <;> cases s <;> cases c <;> cases r <;> decide

theorem selected_read_only (a s c : Bool) : access a s c true ≠ 2 := by
  cases a <;> cases s <;> cases c <;> decide

def accept (same released fresh first nonempty : Bool) : Bool :=
  same && released && fresh && first && nonempty

theorem stale (r f o n : Bool) : accept false r f o n = false := rfl
theorem duplicate (s r f n : Bool) : accept s r f false n = false := by simp [accept]

end Capture

def main : IO Unit := do
  for a in [false,true] do
    for s in [false,true] do
      for c in [false,true] do
        for r in [false,true] do
          IO.println s!"{a} {s} {c} {r} {Capture.access a s c r}"
          for n in [false,true] do
            IO.println s!"{a} {s} {c} {r} {n} {Capture.accept a s c r n}"
