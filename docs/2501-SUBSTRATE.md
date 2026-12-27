# Project 2501 on Eigenstate: the substrate

**Status:** S0 and S1 implemented in `eigenstate/src/mind/`. Checked locally with Rust 1.88.0 (`@rustbin`): `cargo fmt --check`, `clippy -D warnings`, and all tests. The Rust 1.83 minimum job runs only in CI. **One S1 design choice deviates from §2 and awaits owner review; see §2 and §4a.** The grammar is the contract in [`MIND-SYNTAX-v0.md`](MIND-SYNTAX-v0.md). This is not roadmap-committed beyond the Track S note in [`ROADMAP.md`](ROADMAP.md).

## 1. Position

- **Project 2501 is written in `.es`.** Rust builds the `.es` toolchain. It does not implement cognitive modules. A 2501 capability is an `.es` program or library, and it is judged by running that program.
- **This is not artificial consciousness, and nothing here claims it.** The first target is narrow: a program that admits and refuses knowledge, derives answers with dimensional checks, and keeps its state across restarts.
- **No neural networks, no backpropagation, and no LLM in the loop.** Language input, when it arrives, will be a controlled grammar that is measured on its own.
- **The puppet master is a stage, not a premise.** It is described in §5 as a program that operates the substrate. It is reached only after the gate in §3 has been shown to discriminate between good and bad knowledge.

## 2. Decisions taken on the open questions

The repository owner delegated these, so they are recorded here and can be overturned.

| Question | Decision | Why |
| --- | --- | --- |
| Where does the proposal live? | `docs/2501-SUBSTRATE.md` (this file), a Track S note in `ROADMAP.md`, and programs in `eigenstate/examples/mind/` | Matches the existing repo conventions. The roadmap gets an explicit track, so the work is not hidden. |
| Language | `.es` only. Rust implements the toolchain. | As instructed. |
| Relation to Eigenstate | `eigenstate mind` is a new mode of the same toolchain. The orbit-lab default path is unchanged. | Keeps the evidence pilot's CI and reports intact. |
| Neural material in `Brainstrom/IDEA.md` | Kept as the historical record. It is not the substrate. The file is not edited. | Changing the original vision is the owner's call. |
| Evidence discipline | Every stage has an independently derived expected result, and the tests check it. | Same falsifiability rule as the orbit-lab baseline. |
| Language input | Controlled grammar only, measured separately. | Keeps the non-neural constraint honest. |
| Where does reasoning live? | **In `.es` libraries.** The Rust toolchain only implements the language: parsing, evaluation, units, the gate, and the log. Rules, inference, hypothesis fitting, and procedures are `.es` code. | Owner decision (2026-12-27). Keeps 2501 an `.es` artefact rather than a Rust program with an `.es` skin. |
| **S1 kernel split (deviation, pending review)** | The atom matcher (`logic::match_atom`), the backtracking solver (`Knowledge::solve`), and the forward-chaining round (`Knowledge::derive_round`) are Rust. The rules, facts, and the `lib/reason.es` library, and the programs that call `derive`, are `.es`. | Built this way because the solver is the soundness boundary: the gate and the proof record must not depend on interpreted code. **This is not the §2 decision above, and no owner has approved it.** The alternative is §4a's design, with the loop in `.es`, which needs lists, `def`, `for`, and `let` in the language. Decide before S2. |

## 3. The core idea: admission is the epistemology

Most knowledge systems store whatever they are told. This substrate treats every statement as a **claim that must pass a gate**. The gate is the same kind of admissibility check Eigenstate already applies to candidate solvers, now applied to beliefs.

1. **Admission, not storage.** A statement is either admitted, or refused with a recorded reason. A refusal is kept in the log as negative knowledge: the system can later show what it was told and rejected, and why.
2. **Units are part of meaning.** Every quantity carries dimensions (mass, length, time). A belief with the wrong dimensions cannot be formed, and neither can a definition that adds kilograms to metres per second squared.
3. **Derived knowledge stays valid under revision.** A definition is admitted only if it evaluates now. A revision may not change a fact's dimensions, and it is refused if it would leave any definition non-finite. So a definition that is dimensionally valid today stays valid under every future revision. This is checked, not assumed.
4. **Revision is lineage, not overwrite.** The state is `replay(log)`. A later `revise` adds a record and keeps the earlier one. A restart replays the same log and gets the same state. Identity here means the admitted history together with the gate that admitted it.
5. **Provenance on everything.** Each fact and definition records its `file:line`.
6. **Proposal is not acceptance.** Anything that generates candidates (later, the puppet master) can only propose. Only the gate admits. This is the separation of propose, evaluate, and promote required by the roadmap's M7 gate.

## 4a. S1 rules and proofs (implemented; kernel split pending review)

S1 adds relations, Horn rules, forward chaining, proofs, and constraints. The grammar is in [`MIND-SYNTAX-v0.md`](MIND-SYNTAX-v0.md). This section records the design choices.

**Syntax.** A line-oriented, `end`-terminated form, extending v0. A bracketed form was not chosen, so the S0 programs remain valid. The owner delegated this choice.

**Negative facts: explicit constraints only.** `forbid atom` records a constraint that the atom must never hold. It is not a fact, and it does not make silence mean false. The closed-world assumption is off, so no conclusion can rely on the absence of a fact. A given fact or a derived conclusion that matches a forbidden atom is refused. A forbid on an admitted atom is refused. The owner delegated this choice.

**Termination: a round budget.** `derive N` runs at most N rounds, where `1 <= N <= 1000`. Running out of rounds is reported as `budget exhausted`, which is an outcome and not an error. Rules are safe: every head variable appears in the body. Because no rule can introduce a new constant, the set of derivable facts is finite, so `derive` with no budget limit would also terminate. The budget is a cost bound, not a correctness requirement. The owner delegated this choice.

**Proofs.** Each derived fact records its rule name, the rule's file and line, and its premise keys in goal order. `explain` and `query` walk these back to given facts. Derived facts only cite premises admitted earlier, so the walk terminates.

**Gate.** Every derived fact passes through the same admission path as a given fact. A forbidden conclusion is refused once per run and logged. Only admitted facts are written as `derived` records and inserted.

**Modules.** `use "path"` loads a library relative to the file that names it. `lib/reason.es` holds generic rules: transitivity of `is_a` and `part_of`, and inheritance of properties along `is_a`.

**Kernel split.** See the table in §2. The matcher, solver, and round are Rust. The rules and facts are `.es`. This is the one place where the implementation departs from the reasoning-in-`.es` decision. The owner has not reviewed it.

**Demonstrations.**
- `examples/mind/chain.es`: `has_property(copper, conducts_electricity)` is not stated anywhere. It needs two library rules. It is derived in the second round, and its proof is printed.
- `examples/mind/chain_restart.es`: a separate process answers from the log alone, with the same proof.
- `examples/mind/forbidden.es`: a forbidden conclusion is refused, a forbid on an admitted atom is refused, and the good statement at the end still answers.

## 4. Language v0 (implemented)

A program is one `mind <name>` header, statements, and `end`. Blank lines and `#` comments are ignored.

```text
mind newton_second
given mass = 10 kg              # admit a fact with dimensions
given force = 50 N
define acceleration = force / mass   # admit a derived quantity
ask acceleration : m/s^2        # answer, optionally in an expected unit
end
```

| Statement | Admitted when | Refused when |
| --- | --- | --- |
| `given n = <number> <unit>` | `n` is new | `n` already holds a different value (use `revise`), or `n` is derived |
| `revise n = <number> <unit>` | `n` is a given fact, dimensions unchanged, and every definition stays finite | `n` was never given, `n` is derived, dimensions change, or a definition would break |
| `define n = <expression>` | `n` is new, every name it uses is known, and it evaluates to a finite value with consistent dimensions | Unknown name, dimension mismatch, division by zero, or `n` already known |
| `ask n [: <unit>]` | `n` can be evaluated, and the requested unit (if any) has matching dimensions | Unknown name or dimension mismatch |

Re-admitting an identical value or definition is reported as `unchanged`, so re-running a program that only restates admitted facts is harmless. A program that restates a fact with a *different* value is refused on every run after the history has moved on, because the admitted state is the history, not the file.

Units are a small table: `kg g m km s min N J W`. Unit expressions use `*`, `/`, and integer `^`, for example `m/s^2`.

Expressions contain names, dimensionless numbers, `+ - * /`, parentheses, and integer powers from 0 to 12. Literals with units appear only in `given` and `revise`, so every unit enters at one checked point.

**The log.** Each run appends to `<store>/events.log`, which is tab-separated and begins with `eigenstate-mind-log	v0`. Admitted records are `given`, `revise`, and `define`, each with provenance. Refused records are `refused`, with the statement and the reason. Refusals are never replayed into state.

**CLI.** `eigenstate mind [--store DIR] PROGRAM.es...` runs the programs in order against one store. The default store is `.eigenstate-mind/` in the current directory. Any refusal makes the exit code 1, after all output has been printed.

**Demonstration.** `examples/mind/newton_second.es` derives 5 m/s². `examples/mind/revise_force.es` runs as a separate process and gives 10 m/s². `examples/mind/contradiction.es` must refuse four statements, and its fifth statement must still answer from the admitted history. The integration test in `tests/mind_cli.rs` checks all of this, plus a malformed program that must admit nothing.

## 5. Staged path

Each stage has an exit test. A later stage does not start until the earlier one has produced evidence.

| Stage | Adds | Exit evidence |
| --- | --- | --- |
| **S0 (implemented)** | Dimensioned facts, derivations, revision lineage, refusals, restart replay | The F=ma demonstration; refusal tests; malformed input admits nothing |
| **S1 Rules (implemented)** | Horn-style rules that derive facts from facts, with a proof chain for each conclusion | A conclusion that no single statement contains, derived from two rules, with its chain printed (`chain.es`, tested in `tests/mind_cli.rs`) |
| **S2 Hypotheses** | A declared family of candidate laws, fitted to observations and admitted only within tolerance. "No admissible candidate" is a valid answer. | Recovers F=ma from observations, and rejects a deliberately wrong law |
| **S3 Procedures** | Named reusable computations with a record of each use | One procedure reused across two different problems |
| **S4 Dialogue** | Follow-up questions that refer to earlier answers, and a conversation record | A scripted multi-turn session with the same answers on replay |
| **S5 Consolidation** | Compaction of the log into a snapshot, with a hash chain that proves the snapshot equals the replay | Snapshot-and-replay produce byte-identical state |
| **S6 Metacognition** | The system explains why it cannot answer: missing names, dimension gaps, conflicts with admitted facts | Explanations are derived from refusal records, not written by hand |
| **S7 Puppet master** | A program that proposes new `.es` programs, evaluates them in an isolated store, and promotes one only by an explicit, reversible step | Promotion and rollback are tested; a bad proposal is refused |

The puppet master is S7. It is the point where the system starts to operate itself rather than answer questions. Before that point, the gate itself must be shown to discriminate, which is what S2 is for.

## 6. What is not claimed

- That the Rust 1.83 minimum job passes until CI says so. Local checks use Rust 1.88.
- That the `.es` syntax is stable. It is versioned in the log header and will change.
- That any stage above S1 exists.
- That S1 reasoning is an `.es` library in the sense of §2. The solver and round are Rust (see §2 and §4a).
- That forbidding an atom is a negative fact. It is a constraint on the gate.
- That the dimensional check is complete. Only mass, length, and time are modelled, and the unit table is small.
- That this is intelligence, understanding, or consciousness. Each claim has to be earned by a stage's exit test.

## 7. Known gaps

- **Kernel split.** The S1 solver and round are Rust, contrary to the §2 reasoning decision. Pending owner review.
- **No 1.83 result locally.** No Rust 1.83 toolchain is available in the sandbox. The CI minimum job is the only check on 1.83.
- **Constants and arguments are restricted.** Quoted text and arithmetic in atoms are not supported.
- **Scale.** The solver is a naive nested loop over all facts. Fine for examples, and it will need indexing before any large store.
- **No input language.** Natural-language questions are not handled. Measuring that is S4 and later.
- **Refusal wording is not localized and is not yet a stable interface.**
