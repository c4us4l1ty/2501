# Mind language v0: grammar contract

**Status:** normative for `eigenstate mind` as implemented in `eigenstate/src/mind/`. This is the surface of the 2501 substrate. It is separate from [`SYNTAX-v0.1.md`](SYNTAX-v0.1.md), which covers the orbit-lab `.es` subset. The version is `v0`, written in the log header (`eigenstate-mind-log\tv0`). Changing the grammar means a new version and a new header.

Non-normative examples live in `eigenstate/examples/mind/`. The tests in `eigenstate/tests/mind_cli.rs` are the executable check.

## 1. Programs

- A program is `mind <name>`, then zero or more statements, then `end`. Nothing may follow `end`.
- One statement per line. Blank lines are ignored. `#` starts a comment that runs to the end of the line.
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

Atoms are written `pred` or `pred(t1, t2, ...)`. Arguments are variables or constants, separated by commas. There is no quoted text, and an empty argument list `pred()` is an error.

## 3. Statements

### Quantities (dimensioned)

| Statement | Meaning |
| --- | --- |
| `given n = <number> <unit>` | Admit a given quantity. |
| `revise n = <number> <unit>` | Supersede a given quantity. Dimensions must not change. |
| `define n = <expression>` | Admit a derived quantity, re-evaluated from the current values. |
| `ask n` or `ask n : <unit>` | Answer with the value, in the given unit if one is named. |

Expressions contain names, dimensionless numbers, `+ - * /`, parentheses, and integer powers from 0 to 12.

### Relations (S1)

| Statement | Meaning |
| --- | --- |
| `fact <atom>` | Admit a ground atom as given knowledge. |
| `forbid <atom>` | Admit an explicit constraint: the atom must never hold. Ground atoms only. |
| `rule <name> <head> if <atom>, <atom>, ...` | Admit a Horn rule. |
| `query <atom>, <atom>, ...` | Print every answer, with the proof of each premise. |
| `explain <atom>` | Print the proof of an admitted ground atom. |
| `derive <N>` | Run at most N forward-chaining rounds, with `1 <= N <= 1000`. |
| `use "<path>"` | Run a library file, with the path relative to the file that names it. Nesting is at most 8 levels. |

**Rules.** The separator is a space, then `if`, then a space (`" if "`). Every head variable must appear in the body. This is the safety condition. It keeps the set of possible facts finite, because a rule can introduce no constant that is not already in some fact. Rule names are unique. A rule's text is fixed once admitted.

**Forbidding is not negation.** `forbid` records an explicit constraint. It is not a fact, and the absence of a fact still means nothing. A given `fact` or a derived conclusion that matches a forbidden atom is refused. A `forbid` on an atom that is already admitted is refused.

**Derive.** Each round applies every rule to the facts admitted before that round. A round never sees its own output. Each candidate passes the gate: a forbidden conclusion is refused, and each refused atom is reported once per run. The run ends in one of two outcomes:

- `derive: saturated after K round(s) with new facts`: a round admitted nothing new.
- `derive: budget exhausted after N round(s)`: the budget was used up. This is an outcome, not an error. Run `derive` again to continue.

## 4. Refusal

A statement is admitted, or it is refused with a reason. Admitted statements are written to the log. Refused statements are also written, as `refused` records. The process exits 1 if any statement was refused. Refusals are never replayed into state.

Re-stating an admitted fact, rule, forbid, or definition is reported as `unchanged`. It is not an error.

## 5. The log

`<store>/events.log` is tab-separated, one record per line, and begins with the header `eigenstate-mind-log\tv0`. Fields are cleaned so that a record never spans lines.

| Record | Fields | Replayed |
| --- | --- | --- |
| `given` | name, number, unit, provenance | yes |
| `revise` | name, number, unit, provenance | yes |
| `define` | name, expression, provenance | yes |
| `fact` | predicate, comma-separated arguments, provenance | yes |
| `forbid` | predicate, arguments, provenance | yes |
| `rule` | name, rule text, provenance | yes |
| `derived` | predicate, arguments, rule name, premise keys joined by `;` | yes |
| `refused` | provenance, statement text, reason | no |

Provenance is `path:line`. Replay re-checks every constraint. A log that admits a forbidden atom, or a derived fact without its premises, is rejected at load.

## 6. Proof

Each derived fact stores its rule name and the keys of its premises, in goal order. `explain` walks these back to given facts, and each line names where the given fact or rule was admitted. Derived facts only cite premises that were admitted earlier, so the walk terminates.

## 7. Not in v0

Quoted text, arithmetic in atoms, negation as failure, procedures, hypotheses, and any input language. These belong to later stages in [`2501-SUBSTRATE.md`](2501-SUBSTRATE.md) §5.
