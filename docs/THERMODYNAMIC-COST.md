# Abstract erasure-cost experiment

**Status:** bounded software-accounting experiment, not a physical thermodynamic model. The Rust evaluator counts selected binding overwrites and reports an abstract bit cost for `run` procedures. It does not measure entropy, heat, or hardware energy consumption, and it does not yet enforce a Landauer energy budget in the admission gate.

## Scientific boundary

Landauer's principle gives a lower bound of \(k_B T\ln 2\) per erased bit under specific physical conditions. A software assignment is not automatically a physical erasure, and dense computation or token generation is not automatically irreversible. The counter in this document is therefore a **conservative syntactic accounting proxy**: it makes selected overwrites visible so language designs can be compared without claiming that the resulting number is physical energy.

No claim is made that this prototype reaches the Landauer limit, that biological systems are more efficient in every workload, or that a future neuromorphic mapping has been demonstrated.

## Encoding and counted operations

The counter uses a deterministic abstract encoding:

| Value | Bits counted when its binding is overwritten |
| --- | --- |
| Symbol | 64-bit length field plus 8 bits per UTF-8 byte |
| Integer or binary64 number | 64 bits |
| Boolean | 1 bit |
| `none` | 0 bits; the overwrite event is still counted |
| List | 64-bit header plus the bits of every element recursively |

The evaluator counts an event when:

- `let` rebinds an existing local name;
- a general `set` replaces an existing local value;
- a loop variable is rebound to the next item.

A new binding is not an erasure. The optimized `set out = append(out, value)` path is not counted because the old list elements are preserved; its list-header treatment is a modeling choice. Append-only admission records are not counted as erasures. Frame teardown, refused candidate values, and persistent knowledge mutations are not included, so this is not a complete accounting of every physical or logical erasure.

`run` prints:

```text
erasure: <events> event(s), <bits> bit(s)
```

The count belongs to that `run` invocation. A subsequent query used to verify a conclusion has its own evaluator invocation and is not included in the solver's count. `run_isolated` reports the combined count for its training and continuation phases; those phases share the statement's fuel, allocation, and erasure accounting rather than receiving separate budgets. This remains abstract software accounting, not physical energy measurement.

## Bounded solver competition

The fixtures in `eigenstate/tests/thermo/` use the same facts, rules, and goal:

- `dense.es` and `dense_solver.es` use the existing round-based reasoner, which considers all rules in every round.
- `sparse.es` and `sparse_solver.es` use a pending-fact worklist and trigger only rules whose bodies mention the incoming fact's predicate.
- Both call the existing `admit` gate, and both use the existing query engine to verify `has_property(copper,conducts_electricity)`.

Each run derives and verifies exactly one new conclusion, so the abstract bits per verified conclusion equal the reported bit total. With Rust/Cargo 1.88.0, the fixture produced:

| Solver | Erasure events | Abstract bits per verified conclusion |
| --- | ---: | ---: |
| Dense round-based baseline | 7 | 5,344 |
| Delta-triggered prototype | 25 | 17,352 |

The dense baseline wins this particular abstract accounting model. This is a result to investigate, not a reason to assume that event-driven execution is inherently more efficient. The comparison also shows why the encoding and counted operations must be reviewed before using the metric for design decisions.

Run the regression with:

```sh
cd eigenstate
cargo test --locked thermodynamic_solver_comparison_verifies_the_same_conclusion
```

## What remains for a physical budget

A future thermodynamic pass would need to define information liveness and reversibility, include persistent-state and frame erasures, and justify any temperature and energy model. Only then could an explicit bit or joule budget be enforced by an admission gate. Event-driven free-energy minimization, strict spatial locality, and hardware mapping are separate research phases and are not implemented by this counter.
