# Dense baseline: reuse the round-based reasoner, which considers every rule
# in every round. The experiment compares its abstract erasure cost with the
# delta-triggered solver in sparse_solver.es.
mind dense_solver

def run_solver()
  return derive_rounds(5)
end

end
