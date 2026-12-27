# lib/reason.es: the inference engine and generic rules for the mind substrate.
#
# Everything in this file is .es. The kernel supplies facts_for(), rules(),
# match(), apply(), and admit(), and it checks every proof that admit() receives.
# facts_for() is an index: it proposes only facts that can match, and match()
# still decides each one. The search for answers and the forward-chaining rounds
# are below.
mind reason

# Generic rules. Each head variable appears in its body (checked at admission).
rule isa_transitive is_a(X, Z) if is_a(X, Y), is_a(Y, Z)
rule inherit_property has_property(X, P) if is_a(X, Y), has_property(Y, P)
rule part_of_transitive part_of(X, Z) if part_of(X, Y), part_of(Y, Z)

# solve(goals, subst, premises) returns every way the goals hold among the
# admitted facts, as [substitution, premises] pairs. Premises follow goal order.
def solve(goals, subst, premises)
  if len(goals) == 0
    return [[subst, premises]]
  end
  let goal = item(goals, 0)
  let remaining = tail(goals)
  let out = []
  for fact in facts_for(goal, subst)
    let extended = match(goal, fact, subst)
    if extended != none
      for found in solve(remaining, extended, append(premises, fact))
        set out = append(out, found)
      end
    end
  end
  return out
end

# candidates() proposes every conclusion of every rule, against the facts as
# they stand now. Nothing is admitted here, so a round never sees its own output.
def candidates()
  let out = []
  for rule in rules()
    for solution in solve(item(rule, 2), [], [])
      let conclusion = apply(item(rule, 1), item(solution, 0))
      set out = append(out, [conclusion, item(rule, 0), item(solution, 1)])
    end
  end
  return out
end

# round() offers each candidate to the gate and returns how many were admitted.
def round()
  let admitted = 0
  for candidate in candidates()
    if admit(item(candidate, 0), item(candidate, 1), item(candidate, 2)) == "admitted"
      set admitted = admitted + 1
    end
  end
  return admitted
end

# derive_rounds(budget) runs at most `budget` rounds. It stops early when a
# round admits nothing. The result is [status, productive rounds].
def derive_rounds(budget)
  let productive = 0
  for step in range(budget)
    if round() == 0
      return ["saturated", productive]
    end
    set productive = productive + 1
  end
  return ["exhausted", productive]
end

# answers(goals) is the query engine, used by the `query` statement.
def answers(goals)
  return solve(goals, [], [])
end

end
