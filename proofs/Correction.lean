namespace Correction

-- A candidate may only be offered. Saving still requires explicit confirmation.
def offer (sameField safe anchored localEdit : Bool) : Bool :=
  sameField && safe && anchored && localEdit

theorem offer_iff (s p a e : Bool) :
    offer s p a e = true ↔ s = true ∧ p = true ∧ a = true ∧ e = true := by
  simp [offer, and_assoc]

-- The live insertion target is discarded on every activation. Only a review
-- already opened by the user may survive a transition into our own window.
def retain (opened ownWindow fresh : Bool) : Bool := opened && ownWindow && fresh
theorem retain_iff (o w f : Bool) :
    retain o w f = true ↔ o = true ∧ w = true ∧ f = true := by
  simp [retain, and_assoc]
end Correction

def main : IO Unit := do
  for s in [false,true] do
    for p in [false,true] do
      for a in [false,true] do
        IO.println s!"retain {s} {p} {a} {Correction.retain s p a}"
        for e in [false,true] do
          IO.println s!"offer {s} {p} {a} {e} {Correction.offer s p a e}"
