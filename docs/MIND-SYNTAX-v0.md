# Mind language v0: grammar contract

**Status:** normative for `eigenstate mind` as implemented in `eigenstate/src/mind/`. This is the surface of the 2501 substrate. It is separate from [`SYNTAX-v0.1.md`](SYNTAX-v0.1.md), which covers the orbit-lab `.es` subset.

The log header is `eigenstate-mind-log\tv0`. The header is bumped only when the log format changes incompatibly. Adding statements, as S1 did, does not change existing records. The header therefore stays `v0` while the surface is still changing, and the status above is the caveat.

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

Reserved words: `mind given revise define ask end fact rule query derive use forbid explain`. Unit names are also reserved as quantity names.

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

**Expressions.** Text in double quotes is a symbol. Integers are written in plain digits. `true`, `false`, and `none` are literals. `[a, b]` is a list, and `name(args)` is a call. The operators are `not` (applied first), `+` on two integers, the comparisons `==` and `!=` on any two values, and `and` / `or` on booleans. Comparison binds tighter than `and`, which binds tighter than `or`. Parentheses group.

**Values.** A symbol, an integer, a boolean, `none`, or a list. A term is a list of symbols: the predicate, then the arguments. A variable, in a term given to `match` or `apply`, is a symbol whose first letter is uppercase. A substitution is a list of `["Variable", "value"]` pairs.

**Builtins.** A definition cannot use a builtin's name.

| Builtin | Meaning |
| --- | --- |
| `facts()` | Every admitted fact, as a term, in key order. |
| `rules()` | Every admitted rule, as `[name, head, body]`. |
| `match(pattern, term, subst)` | Extend the substitution so that the pattern equals the ground term, or return `none`. A variable repeated in the pattern must bind to one value. |
| `apply(term, subst)` | Replace bound variables in a term. |
| `admit(term, rule, premises)` | Offer a derived fact to the gate. Returns `"admitted"`, `"known"` (already admitted), or `"refused"`. |
| `range(n)` | `[0, ..., n-1]`, for `n` up to 100000. |
| `len(list)`, `item(list, i)`, `tail(list)` | List size, indexed item (from 0), and everything after the first item. |
| `append(list, x)`, `concat(a, b)` | Add one item, or join two lists. |

**Runtime errors.** A type mismatch, a `set` of an unbound name, an out-of-range `item`, or an unknown name inside a definition is a runtime error. It stops the run with an error message and exit code 1. Statements that already ran stay admitted, and the run does not continue. This is different from a refusal, which records a reason and carries on.

**Limits.** At most 64 nested calls. A call from a statement may take at most 5 million evaluation steps, and past that it is a runtime error. Definitions cannot nest.

**Definitions are data.** A `def` is admitted once, with its text. Restating it is `unchanged`. A different body under the same name is refused, as with rules. The text is in the log, so a restart has the same definitions.

## 5. Refusal

A statement is admitted, or it is refused with a reason. Admitted statements are written to the log. Refused statements are also written, as `refused` records. The process exits 1 if any statement was refused. Refusals are never replayed into state.

Re-stating an admitted fact, rule, forbid, or definition is reported as `unchanged`. It is not an error.

## 6. The admission gate

Every derived fact enters through `admit`. The gate, in Rust, accepts a candidate only if all of these hold:

1. The term is a ground atom of constants, and its predicate starts with a lowercase letter.
2. The atom is not forbidden.
3. The named rule is admitted and concludes this predicate.
4. The arity matches the arity the predicate already has.
5. The premises are exactly as many as the rule's body, and each is an admitted fact.
6. The proof fits: matching the rule's head against the conclusion gives a substitution, and each body atom, matched against its premise in order, extends that substitution.

A candidate that fails any check is refused with its reason. A candidate that is already admitted is `known`. The gate does not trust the library: a wrong proof is refused whatever the definition that proposed it.

## 7. The log

`<store>/events.log` is tab-separated, one record per line, and begins with the header `eigenstate-mind-log\tv0`. Fields are cleaned so that a record never spans lines.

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
| `refused` | provenance, statement text, reason | no |

Provenance is `path:line`. The escaped definition text stores newlines and tabs as `\n` and `\t`, and backslashes as `\\`. Replay re-checks every constraint. A log that admits a forbidden atom, or a derived fact without its premises, is rejected at load.

## 8. Proof

Each derived fact stores its rule name and the keys of its premises, in goal order. `explain` walks these back to given facts, and each line names where the given fact or rule was admitted. Derived facts only cite premises admitted earlier, so the walk terminates.

## 9. Not in v0

Quoted text inside atoms, arithmetic in atoms, negation as failure, procedures beyond definitions, hypotheses, and any input language. Those belong to later stages in [`2501-SUBSTRATE.md`](2501-SUBSTRATE.md) §5.
