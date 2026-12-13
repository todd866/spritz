namespace Listening

-- A visible settings window in the background is irrelevant to the event tap.
def listen (ax monitoring paused settingsKey : Bool) : Bool :=
  ax && monitoring && !paused && !settingsKey

theorem resume (a m p : Bool) : listen a m p false = true ↔
    a = true ∧ m = true ∧ p = false := by simp [listen, and_assoc]
theorem permissions (a m p k : Bool) : listen a m p k = true →
    a = true ∧ m = true := by simp [listen]; grind
theorem pause (a m k : Bool) : listen a m true k = false := by simp [listen]

-- 0 skips observation, 1 observes insertion, 2 also allows a user-enabled comparison.
def mode (safe focused helper editable : Bool) : Nat :=
  if safe && focused then if helper && editable then 2 else 1 else 0

theorem comparison (s f h e : Bool) : mode s f h e = 2 ↔
    s = true ∧ f = true ∧ h = true ∧ e = true := by
  cases s <;> cases f <;> cases h <;> cases e <;> decide
theorem excluded (f h e : Bool) : mode false f h e = 0 := by simp [mode]
end Listening

def main : IO Unit := do
  for a in [false,true] do
    for b in [false,true] do
      for c in [false,true] do
        for d in [false,true] do
          IO.println s!"{a} {b} {c} {d} {Listening.listen a b c d} {Listening.mode a b c d}"
