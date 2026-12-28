# Delta-triggered solver prototype. A pending fact triggers only rules whose
# bodies mention its predicate. The existing admission gate verifies every
# derived conclusion; this library only proposes work.
mind sparse_solver

def rule_mentions(rule, pred)
  let body = item(rule, 2)
  for atom in body
    if item(atom, 0) == pred
      return true
    end
  end
  return false
end

def sparse_solve(goals, subst, premises)
  if len(goals) == 0
    return [[subst, premises]]
  end
  let goal = item(goals, 0)
  let remaining = tail(goals)
  let out = []
  for fact in facts_for(goal, subst)
    let extended = match(goal, fact, subst)
    if extended != none
      for found in sparse_solve(remaining, extended, append(premises, fact))
        set out = append(out, found)
      end
    end
  end
  return out
end

def sparse_round(pending)
  let next = []
  for fact in pending
    let pred = item(fact, 0)
    for rule in rules()
      if rule_mentions(rule, pred)
        for solution in sparse_solve(item(rule, 2), [], [])
          let conclusion = apply(item(rule, 1), item(solution, 0))
          let premises = item(solution, 1)
          if admit(conclusion, item(rule, 0), premises) == "admitted"
            set next = append(next, conclusion)
          end
        end
      end
    end
  end
  return next
end

def run_solver()
  let pending = facts()
  let rounds = 0
  for i in range(5)
    if len(pending) == 0
      return rounds
    end
    set pending = sparse_round(pending)
    set rounds = rounds + 1
  end
  return rounds
end

end
