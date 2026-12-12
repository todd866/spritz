namespace Spelling

-- Confirmation alone never persists words. A separate action and a unique,
-- supported replacement are required even for names and technical terms.
def allow (topic single safe requested : Bool) : Bool :=
  topic && single && safe && requested

theorem private_by_default (t s v : Bool) : allow t s v false = false := by
  simp [allow]

theorem requirements (t s v r : Bool) :
    allow t s v r = true ↔ t = true ∧ s = true ∧ v = true ∧ r = true := by
  simp [allow, and_assoc]

end Spelling

def main : IO Unit := do
  for t in [false, true] do
    for s in [false, true] do
      for v in [false, true] do
        for r in [false, true] do
          IO.println s!"{t} {s} {v} {r} {Spelling.allow t s v r}"
