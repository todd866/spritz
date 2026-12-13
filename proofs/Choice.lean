namespace Choice
-- A prediction only. Each recogniser casts no vote when it is late.
-- The original remains the default when any timely recogniser disagrees.
def change (hasName onTime support conflict : Bool) : Bool :=
  hasName && onTime && support && !conflict

theorem conflict_keeps_original (n t s : Bool) : change n t s true = false := by simp [change]
theorem no_wait (n s c : Bool) : change n false s c = false := by simp [change]
theorem requires_evidence (n t s c : Bool) : change n t s c = true →
    n = true ∧ t = true ∧ s = true ∧ c = false := by simp [change, and_assoc]
end Choice

def main : IO Unit := do
  for a in [false,true] do
    for b in [false,true] do
      for c in [false,true] do
        for d in [false,true] do
          IO.println s!"{a} {b} {c} {d} {Choice.change a b c d}"
