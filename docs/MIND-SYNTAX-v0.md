# Mind language v0: grammar contract

**Status:** normative for `eigenstate mind` as implemented in `eigenstate/src/mind/`. This is the surface of the 2501 substrate. It is separate from [`SYNTAX-v0.1.md`](SYNTAX-v0.1.md), which covers the orbit-lab `.es` subset.

The current log header is `eigenstate-mind-log\tv1`. The header is bumped only when the log format changes incompatibly. Adding statements does not change existing records. The header therefore stays `v1` while the surface is still changing, and the status above is the caveat.

Non-normative examples live in `eigenstate/examples/mind/`. The tests in `eigenstate/tests/mind_cli.rs` and the unit tests in `eigenstate/src/mind/` are the executable check.

## 1. Programs

- A program is `mind <name>`, then zero or more statements, then `end`. Nothing may follow `end`.
- One statement per line. Blank lines are ignored. `#` starts a comment that runs to the end of the line, except inside a text literal.
- `<name>` is an identifier: a letter or `_`, then letters, digits, or `_`.
- Each file is parsed in full before any of its statements run, so a malformed file admits nothing.
- Files on the command line run in order against one store, and a `use`d library is parsed when its `use` line runs. A parse error therefore stops the run at that point: statements already run stay admitted. Only the failing file is guaranteed to admit nothing.

## 2. Names, terms, and units

| Kind | Form | Example |
| --- | --- | --- |
| Quantity name | identifier, not a reserved word or unit name | `force` |
| Predicate | identifier starting with a lowercase letter | `metal`, `has_property` |
| Variable | identifier starting with an uppercase letter | `X`, `Prop` |
| Constant | identifier starting with a lowercase letter or a digit | `copper`, `100` |

Reserved words: `mind given revise define ask end fact rule query derive use forbid explain observe fit claim laws run`. Unit names are also reserved as quantity names.

Units: `kg g m km s min N J W`. A unit expression uses `*`, `/`, and integer `^`, for example `m/s^2`. A literal with a unit appears only in `given` and `revise`.

Atoms are written `pred` or `pred(t1, t2, ...)`. Arguments are variables or constants, separated by commas. Quoted text does not appear in atoms, and an empty argument list `pred()` is an error.

## 3. Statements

### Quantities (dimensioned)

| Statement | Meaning |
| --- | --- |
| `given n = <number> <unit>` | Admit a given quantity. |
| `revise n = <number> <unit>` | Supersede a given quantity. Dimensions must not change. |
| `define n = <expression>` | Admit a derived quantity, re-evaluated from the current values. |
| `ask n` or `ask n : <unit>` | Answer with the value, in the given unit if one is named. |

Expressions contain names, dimensionless numbers, `+ - * /`, parentheses, and integer powers from 0 to 12.

### Observations and laws (S2)

| Statement | Meaning |
| --- | --- |
| `observe <id>: <name> = <number> <unit>, <name> = <number> <unit>, ...` | Admit measured values under a unique id. Every value must be positive, and each name must keep the dimensions it had in earlier observations. |
| `fit <target> from <name>, <name>, ...` | Ask the admitted `fit_laws` (in `lib/fit.es`) for power laws `target = constant * name^e * ...` that fit the observations. It reports either `N law(s) accepted` or `no admissible candidate`. |
| `claim <target> from <name>^<e>, ... constant <number>` | State one power law and send it to the gate. A wrong claim is refused. |
| `laws` | List the admitted laws, each marked `usable` or `contradicted by <id>`, with its evidence and provenance. A usable law also states its basis: `tested within 1% on N observation(s)`. |

**Gate for a law.** A law is admitted only if all of these hold, checked in Rust against every observation that measures all of its variables:

1. The constant is a positive, finite number.
2. The dimensions balance: the target's dimensions equal the product of the inputs' dimensions raised to their exponents.
3. At least three observations measure all of its variables. Two cannot test a law, since one agreement can be a coincidence.
4. Every such observation agrees within 1%, a tolerance fixed by the kernel.

A target that is also one of its inputs is refused, since a constant of one holds for every observation without any test.

The fit searches exponents from -2 to 2. A `claim` may state any integer exponent that fits in 32 bits, and the same checks apply to it. A law's identity is its target, inputs, and exponents. A claim for the same exponents is the same law if its constant agrees with the admitted constant within 1% and it also passes checks 1 to 4 on the observations. The admitted constant is kept, and the run reports `unchanged`. Any other constant for the same exponents is refused.

**Observations are data.** An observation that is well formed is always admitted. It may contradict a law. A new observation that falsifies a usable law marks that law `contradicted`, and the marking is recorded. A contradicted law stays on record, is not usable, and cannot be admitted again. An observation id is never revised: a repeat with the same values is `unchanged`, and a different one is refused.

**Fitting.** `lib/fit.es` tries each exponent vector in a fixed order. For each, it computes the constant that each observation implies, that is the target value divided by the monomial of the inputs, and takes their mean. It offers that claim to the gate. The gate checks every observation that measures all the variables against the mean, within the tolerance. So one observation that disagrees beyond 1% still refutes the law, whichever observation it is. Averaging means measurement noise within the tolerance does not decide the constant. A refused candidate is recorded, which is the negative knowledge. Those refusals do not make the run exit 1, because a search is expected to reject most of its candidates. A `claim` refusal does exit 1.

An admitted law reports the largest disagreement among its observations, for example `largest disagreement 0.81%`. The mean is stored in full precision. A `claim` that restates the stored constant within 1% is treated as the same law, as described above. A `claim` beyond 1% is refused, and the refusal names the stored value.

### Procedure evaluation (prototype)

| Statement | Meaning |
| --- | --- |
| `run <name>(<literal>, ...)` | Invoke an admitted `.es` definition with literal arguments and print its returned value. Arguments may be nested lists of literals; top-level expressions and variables are not evaluated. |

`run` is generic Eigenstate procedure invocation, not an admission operation. The procedure must already be admitted; an unknown name is refused. A `run` does not write an evaluation record or admit its return value as a model, fact, or law. Any admission refusal made inside the procedure still counts as a refusal, and a non-finite numeric result is an error. Evaluation results are output only unless a future version explicitly records them. Each `run` also prints an abstract erasure event/bit count; its encoding and limitations are specified in [`THERMODYNAMIC-COST.md`](THERMODYNAMIC-COST.md), and it is not a physical energy measurement.

`lib/model.es` provides a restricted RK4 damped-oscillator `simulate` procedure and an `evaluate` procedure. The latter accepts observation ids and trajectory indices, so selected held-out records can be evaluated without using them for fitting. Its numeric arguments are SI values; `run` itself does not check parameter units. These fixtures demonstrate an explicitly parameterized evaluator, not blind discovery or general model admission.

### Relations and inference

| Statement | Meaning |
| --- | --- |
| `fact <atom>` | Admit a ground atom as given knowledge. |
| `forbid <atom>` | Admit an explicit constraint: the atom must never hold. Ground atoms only. |
| `rule <name> <head> if <atom>, <atom>, ...` | Admit a Horn rule. |
| `def <name>(<params>)` ... `end` | Admit a definition written in the reasoning language (section 4). |
| `query <atom>, <atom>, ...` | Print every answer, with the proof of each premise. |
| `explain <atom>` | Print the proof of an admitted ground atom. |
| `derive <N>` | Run at most N forward-chaining rounds, with `1 <= N <= 1000`. |
| `use "<path>"` | Run a library file, with the path relative to the file that names it. Nesting is at most 8 levels. |

**Rules.** The separator is a space, then `if`, then a space (`" if "`). Every head variable must appear in the body. This is the safety condition. It keeps the set of possible facts finite, because a rule can introduce no constant that is not already in some fact. Rule names are unique. A rule's text is fixed once admitted.

**Forbidding is not negation.** `forbid` records an explicit constraint. It is not a fact, and the absence of a fact still means nothing. A given `fact` or a derived conclusion that matches a forbidden atom is refused. A `forbid` on an atom that is already admitted is refused.

Query answers are checked by the Rust kernel before printing: every grounded goal and every cited premise must refer to an admitted fact. A library cannot manufacture an answer from an unadmitted fact.

**Derive and query call the library.** `derive N` calls the admitted `derive_rounds(N)`, and `query` calls the admitted `answers(goals)`. Both are defined in `lib/reason.es`. If no library defines them, the statement is refused with a reason. `derive` reports one of two outcomes:

- `derive: saturated after K round(s) with new facts`: a round admitted nothing new.
- `derive: budget exhausted after N round(s)`: the budget was used up. This is an outcome, not an error. Run `derive` again to continue.

Each candidate conclusion is offered to the gate, which is in Rust (section 6). A refused candidate is recorded once per `derive` statement.

## 4. The reasoning language

A `def` is a block closed by its own `end`. Blocks inside it (`if`, `for`) are also closed by `end`. Each statement is one line. A definition may use any definition already admitted, including one admitted later in the same file.

```text
def solve(goals, subst, premises)
  if len(goals) == 0
    return [[subst, premises]]
  end
  let out = []
  for fact in facts()
    let extended = match(item(goals, 0), fact, subst)
    if extended != none
      set out = concat(out, solve(tail(goals), extended, append(premises, fact)))
    end
  end
  return out
end
```

**Statements inside a definition.**

| Form | Meaning |
| --- | --- |
| `let name = <expr>` | Bind a new name in this call. Rebinding an existing name is allowed. |
| `set name = <expr>` | Change a name that a `let` or a parameter already bound. Setting any other name is a runtime error. |
| `return <expr>` | Leave the call with a value. A call that reaches its `end` yields `none`. |
| `if <expr>` ... `else` ... `end` | Choose a branch. The `else` part is optional. The condition must be a boolean. |
| `for name in <expr>` ... `end` | Repeat for each item of a list. The name is bound in this call. |
| `<expr>` | Evaluate for effect, such as `admit(...)`. |

**Expressions.** Text in double quotes is a symbol. Integers are written in plain digits. `true`, `false`, and `none` are literals. `[a, b]` is a list, and `name(args)` is a call. The operators are `not` (applied first), `+ - * /`, the comparisons `==` and `!=` on any two values, and `and` / `or` on booleans. `+ - *` on two integers give an integer. `/` always gives a number, and mixing a number with an integer gives a number. Division by zero is a runtime error. Multiplication binds tighter than addition, and comparison binds tighter than `and`, which binds tighter than `or`. Parentheses group. A number has a decimal point with a digit after it, as in `1.0`.

**Values.** A symbol, an integer, a number, a boolean, `none`, or a list. A term is a list of symbols: the predicate, then the arguments. A variable, in a term given to `match` or `apply`, is a symbol whose first letter is uppercase. A substitution is a list of `["Variable", "value"]` pairs.

**Builtins.** A definition cannot use a builtin's name.

| Builtin | Meaning |
| --- | --- |
| `facts()` | Every admitted fact, as a term, in key order. |
| `facts_for(goal, subst)` | The admitted facts that could match the goal under the substitution: same predicate, and each constant or bound variable of the goal present at the same position. This is an index. It can propose a fact that `match` then rejects, but it never omits a fact that `match` would accept. |
| `rules()` | Every admitted rule, as `[name, head, body]`. |
| `match(pattern, term, subst)` | Extend the substitution so that the pattern equals the ground term, or return `none`. A variable repeated in the pattern must bind to one value. |
| `apply(term, subst)` | Replace bound variables in a term. |
| `admit(term, rule, premises)` | Offer a derived fact to the gate. Returns `"admitted"`, `"known"` (already admitted), or `"refused"`. |
| `range(n)` | `[0, ..., n-1]`, for `n` up to 100000. |
| `pow(number, k)` | A number raised to an integer power from -16 to 16. |
| `observations(names)` | Each observation that measures every name, as `[id, [[name, value], ...]]`, with values in SI units. |
| `admit_law(target, inputs, exponents, constant)` | Offer a law to the gate. Returns `true` if the law is admitted or already admitted with this constant, and `false` if it is refused. |
| `len(list)`, `item(list, i)`, `tail(list)` | List size, indexed item (from 0), and everything after the first item. |
| `append(list, x)`, `concat(a, b)` | Add one item, or join two lists. `set name = append(name, x)` pushes in place, so accumulating in a loop is linear. |

**Runtime errors.** A type mismatch, a `set` of an unbound name, an out-of-range `item`, or an unknown name inside a definition is a runtime error. It stops the run with an error message and exit code 1. Statements that already ran stay admitted, and the run does not continue. This is different from a refusal, which records a reason and carries on.

**Limits.** At most 64 nested calls. A call from a statement may take at most 5 million evaluation steps, and past that it is a runtime error. The in-place append takes fewer steps than the copying form would, so a loop that once reached the limit can now finish. Definitions cannot nest.

**Definitions are data.** A `def` is admitted once, with its text. Restating it is `unchanged`. A different body under the same name is refused, as with rules. The text is in the log, so a restart has the same definitions.

## 5. Refusal

A statement is admitted, or it is refused with a reason. Admitted statements are written to the log. Refused statements are also written, as `refused` records. The process exits 1 if any statement was refused. Refusals are never replayed into state.

Re-stating an admitted fact, rule, forbid, definition, or observation is reported as `unchanged`. It is not an error. A `claim` or `observe` that is refused exits 1. A `fit` that finds no admissible law exits 0, because the answer is valid.

A statement that exceeds a resource limit stops with an error and exits 1. The limits are 5,000,000 evaluation steps and call depth 64 per statement, `range` up to 100,000, at most 1000 derive rounds, and 20,000,000 list nodes built or passed per statement. The list budget stops a program that would otherwise exhaust memory, which before it aborted the process. Unit and dimension exponents that overflow the 32-bit range are refused. A given value must be finite, so `0 km^2147483647` is refused.

## 6. The admission gate

Every derived fact enters through `admit`. The gate, in Rust, accepts a candidate only if all of these hold:

1. The term is a ground atom of constants, and its predicate starts with a lowercase letter.
2. The atom is not forbidden.
3. The named rule is admitted and concludes this predicate.
4. The arity matches the arity the predicate already has.
5. The premises are exactly as many as the rule's body, and each is an admitted fact.
6. The proof fits: matching the rule's head against the conclusion gives a substitution, and each body atom, matched against its premise in order, extends that substitution.

A candidate that fails any check is refused with its reason. A candidate that is already admitted is `known`. The gate does not trust the library: a wrong proof is refused whatever the definition that proposed it.

The same six checks run on every `derived` record when the log is replayed. A record that fails them stops the load, and the error names the line. A hand-edited log therefore cannot add a fact that admission would have refused. Given and observation records have no proof, so a replay cannot check them.

## 7. The log

`<store>/events.log` is tab-separated, one record per line, and begins with the header `eigenstate-mind-log\tv1`. Fields are cleaned so that a record never spans lines.

**Hash chain (v1).** Each record line ends with a tab and `#` followed by a 64-digit lowercase SHA-256 digest:

- The genesis digest is the SHA-256 of the header line's text, `eigenstate-mind-log\tv1`.
- For each record, the digest is the SHA-256 of the previous digest, a newline, and the record's content (the fields before the final `\t#...`).

So the last digest covers every record and the header. On load, each record's digest is recomputed and compared. A mismatch stops the load with the line number.

**Head file.** Each checked run also writes `<store>/events.head`, the head as of that run, by writing a temporary file and renaming it. On the next open, the log must still contain the recorded head. If it does not, the load stops, because records were removed from the end or the last record was edited. A missing head file is accepted, and a head file that is behind the log is accepted, as after a run that stopped before it wrote the file. The head file is only as safe as the store: whoever can edit the store can remove it. The chain is public and unkeyed, so anyone can recompute it. A rewrite of the whole log therefore passes the chain check. To catch one, use the **log head**: every run prints `log head: <digest>` at its end, and `eigenstate mind --expect-head <digest> ...` refuses to run unless the log's head is that digest. Record the head outside the store. Recording the head outside the store is the only defence against a full rewrite. A v0 log, with no chain, is refused; start a new `--store` directory.

**Lock.** A run creates `<store>/events.lock` when it opens the store and removes it when it finishes. A second run that finds the lock refuses to open the store, because two runs would chain records to the same head. A run that was killed leaves the lock behind, and the next run says so. Delete `events.lock` by hand once no run is active.

**Incomplete last line.** A line with no hash is refused, and the message gives its number. If an interrupted write cut the last line short, delete that line: a record is reported as admitted only after it is written in full.

| Record | Fields | Replayed |
| --- | --- | --- |
| `given` | name, number, unit, provenance | yes |
| `revise` | name, number, unit, provenance | yes |
| `define` | name, expression, provenance | yes |
| `fact` | predicate, comma-separated arguments, provenance | yes |
| `forbid` | predicate, arguments, provenance | yes |
| `rule` | name, rule text, provenance | yes |
| `def` | name, escaped definition text, provenance | yes |
| `derived` | predicate, arguments, rule name, premise keys joined by `;` | yes |
| `observe` | id, escaped measurement text, provenance | yes |
| `law` | key, target, inputs, exponents, constant, evidence ids, provenance | yes; re-checked against its cited evidence |
| `contradicted` | law key, observation id, provenance | yes |
| `refused` | provenance, statement text, reason | no |

Provenance is `path:line`. The escaped definition text stores newlines and tabs as `\n` and `\t`, and backslashes as `\\`. Replay re-checks every constraint. A log that admits a forbidden atom, or a derived fact without its premises, is rejected at load. The derived check is the same proof check as admission (`verify_derivation`), so a recomputed digest cannot make an unproved fact load.

## 8. Proof

Each derived fact stores its rule name and the keys of its premises, in goal order. `explain` walks these back to given facts, and each line names where the given fact or rule was admitted. Derived facts only cite premises admitted earlier, so the walk terminates.

**Basis.** Each answer says how it is supported, so a reader can tell the kinds of knowledge apart:

| Label | Printed by | Meaning |
| --- | --- | --- |
| `basis: assumed (given; ...)` | `ask` of a given quantity | The user stated it. Nothing checks it against other statements. |
| `basis: computed from its inputs; dimensions checked` | `ask` of a definition | Computed from the inputs, with dimensions checked. The inputs keep their own basis. |
| `basis: proved by rules from given facts` | `query` answers with a derived fact | Concluded by rules, with each step in the proof printed above it. |
| `basis: assumed (a given fact)` | `query` answers that are given facts | Stated by the user. |
| `basis: tested within 1% on N observation(s)` | `laws` | Fitted, and agreeing with the N observations that measure all its variables. N is at least 3. It is not proved. |

## 9. Not in v0

Quoted text inside atoms, arithmetic in atoms, negation as failure, procedures beyond definitions, and any input language. Laws beyond integer power laws with exponents from -2 to 2, noise models, and retraction by revision are also not in v0. The later stages are in [`2501-SUBSTRATE.md`](2501-SUBSTRATE.md) §5.
