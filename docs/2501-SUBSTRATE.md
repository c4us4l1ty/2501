# Project 2501 on Eigenstate: the substrate

**Status:** S0, S1, S2, and S3 (the in-house physics task suite) are implemented in `eigenstate/src/mind/`, with the reasoning and fitting in `.es`. The bounded S4a expression-induction and normalized executable-model admission prototypes, including procedure-level isolated training views, are also implemented; they are not general discovery. The architecture is named **2501**: its capabilities are `.es` programs and libraries, while Rust is only the Eigenstate toolchain. Verified in this workspace with Rust/Cargo 1.88.0 from `@rustbin`: `cargo test --locked` passed all 127 tests. The grammar is the contract in [`MIND-SYNTAX-v0.md`](MIND-SYNTAX-v0.md). The staged plan is tracked in [`ROADMAP.md`](ROADMAP.md), and the S4a evidence is in [`EXPRESSION-INDUCTION.md`](EXPRESSION-INDUCTION.md).

## 1. Position

- **Project 2501 is written in `.es`.** Rust builds the `.es` toolchain. It does not implement cognitive modules. A 2501 capability is an `.es` program or library, and it is judged by running that program.
- **This is not artificial consciousness, and nothing here claims it.** The first target is narrow: a program that admits and refuses knowledge, derives answers with dimensional checks, and keeps its state across restarts.
- **No neural network or LLM is required as the substrate.** Backpropagation is a powerful optimization method, not the only possible adaptive mechanism. The current implementation does not use one; any future hybrid component must be represented and evaluated through Eigenstate rather than hidden in Rust. Language input, when it arrives, will be a controlled grammar measured on its own.
- **The puppet master is a stage, not a premise.** It is described in §5 as a program that operates the substrate. It is reached only after the gate in §3 has been shown to discriminate between good and bad knowledge.

### Five learning paradigms (2501 design targets)

2501 investigates a **hybrid of five learning paradigms**, combined rather than reduced to one update rule. These are Eigenstate-level design targets, not claims that all five engines already exist:

| Paradigm | Role in 2501 | Current status |
| --- | --- | --- |
| **Local synaptic plasticity** | Hebbian and spike-timing-dependent local updates, where useful | Not implemented |
| **Predictive coding** | Prediction-error-driven updates of hierarchical internal representations | Not implemented |
| **Bayesian learning** | Hypotheses carrying confidence that evidence can update | Not implemented; the current fitter is a deterministic tolerance gate, not Bayesian inference |
| **Evolutionary optimization** | Isolated evaluation of alternative cognitive structures and representations | Not implemented; belongs in the governed candidate-evaluation track |
| **Program induction** | Construction and testing of reusable `.es` rules and procedures | Partial prototype: definitions, rules, power-law fitting, and S4a sparse expression induction with normalized model admission; not general program induction |

Local learning rules do not automatically provide the capabilities of backpropagation. **Credit assignment, stability, scaling, and efficient representation learning remain difficult research problems.** Each paradigm therefore needs its own `.es` owner, tests, resource bounds, and exit evidence. Rust must not become a hidden home for 2501 learning modules.

## 2. Decisions taken on the open questions

The repository owner delegated these, so they are recorded here and can be overturned.

| Question | Decision | Why |
| --- | --- | --- |
| Where does the proposal live? | `docs/2501-SUBSTRATE.md` (this file), a Track S note in `ROADMAP.md`, and programs in `eigenstate/examples/mind/` | Matches the existing repo conventions. The roadmap gets an explicit track, so the work is not hidden. |
| Language | `.es` only. Rust implements the toolchain. | As instructed. |
| Relation to Eigenstate | `eigenstate mind` is a new mode of the same toolchain. The orbit-lab default path is unchanged. | Keeps the evidence pilot's CI and reports intact. |
| Neural material in `Brainstrom/IDEA.md` | Kept as the historical record. It is not the substrate. The file is not edited. | Changing the original vision is the owner's call. |
| Evidence discipline | Every stage has an independently derived expected result, and the tests check it. | Same falsifiability rule as the orbit-lab baseline. |
| Language input | Controlled grammar only, measured separately. | Keeps the input boundary explicit. |
| Where does reasoning live? | **In `.es` libraries.** The Rust toolchain only implements the language: parsing, evaluation, units, the gate, and the log. Rules, inference, hypothesis fitting, and procedures are `.es` code. | Owner decision (2026-12-27). Keeps 2501 an `.es` artefact rather than a Rust program with an `.es` skin. |
| **S1 kernel split (decided 2026-12-27)** | Rust provides only: the evaluator for the reasoning language, the builtins `facts`, `rules`, `match`, `apply`, `admit`, `observations`, `admit_law`, `pow`, and list helpers, and the admission gates. The gates check each proof (S1) and each law against its observations within the fixed 1% tolerance (S2). The solver (`solve`), the derivation rounds (`round`, `derive_rounds`), and the query engine (`answers`) are `.es`, in `lib/reason.es`. The hypothesis search (`fit_laws`) is `.es`, in `lib/fit.es`. | The owner chose this over keeping the solver in Rust. The gate re-checks every proof itself, so a faulty library can waste rounds but cannot admit a fact that does not follow from admitted premises by an admitted rule. Recorded in [`MIND-SYNTAX-v0.md`](MIND-SYNTAX-v0.md) §4 and §6. |

## 3. The core idea: admission is the epistemology

Most knowledge systems store whatever they are told. This substrate treats every statement as a **claim that must pass a gate**. The gate is the same kind of admissibility check Eigenstate already applies to candidate solvers, now applied to beliefs.

1. **Admission, not storage.** A statement is either admitted, or refused with a recorded reason. A refusal is kept in the log as negative knowledge: the system can later show what it was told and rejected, and why.
2. **Units are part of meaning.** Every quantity carries dimensions (mass, length, time). A belief with the wrong dimensions cannot be formed, and neither can a definition that adds kilograms to metres per second squared.
3. **Derived knowledge stays valid under revision.** A definition is admitted only if it evaluates now. A revision may not change a fact's dimensions, and it is refused if it would leave any definition non-finite. So a definition that is dimensionally valid today stays valid under every future revision. This is checked, not assumed.
4. **Revision is lineage, not overwrite.** The state is `replay(log)`. A later `revise` adds a record and keeps the earlier one. A restart replays the same log and gets the same state. Identity here means the admitted history together with the gate that admitted it.
5. **Provenance on everything.** Each fact and definition records its `file:line`.
6. **Proposal is not acceptance.** Anything that generates candidates (later, the puppet master) can only propose. Only the gate admits. This is the separation of propose, evaluate, and promote required by the roadmap's M7 gate.

## 4a. S1 rules, proofs, and the reasoning language (implemented)

S1 adds relations, Horn rules, forward chaining, proofs, and constraints. The grammar is in [`MIND-SYNTAX-v0.md`](MIND-SYNTAX-v0.md). This section records the design choices.

**Syntax.** A line-oriented, `end`-terminated form, extending v0. A bracketed form was not chosen, so the S0 programs remain valid. The owner delegated this choice.

**Negative facts: explicit constraints only.** `forbid atom` records a constraint that the atom must never hold. It is not a fact, and it does not make silence mean false. The closed-world assumption is off, so no conclusion can rely on the absence of a fact. A given fact or a derived conclusion that matches a forbidden atom is refused. A forbid on an admitted atom is refused. The owner delegated this choice.

**Termination: a round budget.** `derive N` runs at most N rounds, where `1 <= N <= 1000`. Running out of rounds is reported as `budget exhausted`, which is an outcome and not an error. Rules are safe: every head variable appears in the body. Because no rule can introduce a new constant, the set of derivable facts is finite, so `derive` with no budget limit would also terminate. The budget is a cost bound, not a correctness requirement. The owner delegated this choice.

**Reasoning in `.es`.** The solver, the rounds, and the query engine are definitions in `lib/reason.es`. The kernel supplies `facts()`, `rules()`, `match()`, `apply()`, and `admit()`, and the list helpers. This follows the design in the first draft of §4a, with two differences. The control forms are `if ... else ... end` and `for x in list ... end`, closed by `end` in line with the rest of the grammar, rather than the bracketed `then`/`do` forms first sketched. Lists and recursion are available, with a depth limit. `explain` is a Rust display of stored proofs, not a search.

**Gate.** The gate verifies every proof: the rule is admitted, the conclusion matches its head, each premise is an admitted fact, and the premises fit the body in order. A refused candidate is recorded once per `derive`. The library cannot admit anything the gate does not verify. This is the soundness boundary, and it is tested with a forged conclusion.

**Proofs.** Each derived fact records its rule name, the rule's file and line, and its premise keys in goal order. `explain` and `query` walk these back to given facts. Derived facts only cite premises admitted earlier, so the walk terminates.

**Modules.** `use "path"` loads a library relative to the file that names it. `lib/reason.es` holds the engine and generic rules: transitivity of `is_a` and `part_of`, and inheritance of properties along `is_a`. Definitions are logged, so a restart has the same engine.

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

**The log.** Each run appends to `<store>/events.log`, which is tab-separated and begins with `eigenstate-mind-log	v1`. Admitted records are `given`, `revise`, and `define`, each with provenance. Refused records are `refused`, with the statement and the reason. Refusals are never replayed into state.

**CLI.** `eigenstate mind [--store DIR] PROGRAM.es...` runs the programs in order against one store. The default store is `.eigenstate-mind/` in the current directory. Any refusal makes the exit code 1, after all output has been printed.

**Demonstration.** `examples/mind/newton_second.es` derives 5 m/s². `examples/mind/revise_force.es` runs as a separate process and gives 10 m/s². `examples/mind/contradiction.es` must refuse four statements, and its fifth statement must still answer from the admitted history. The integration test in `tests/mind_cli.rs` checks all of this, plus a malformed program that must admit nothing.

## 5. Staged path

Each stage has an exit test. A later stage does not start until the earlier one has produced evidence.

| Stage | Adds | Exit evidence |
| --- | --- | --- |
| **S0 (implemented)** | Dimensioned facts, derivations, revision lineage, refusals, restart replay | The F=ma demonstration; refusal tests; malformed input admits nothing |
| **S1 Rules (implemented)** | Horn-style rules that derive facts from facts, with a proof chain for each conclusion | A conclusion that no single statement contains, derived from two rules, with its chain printed (`chain.es`, tested in `tests/mind_cli.rs`) |
| **S2 Hypotheses (implemented)** | A declared family of candidate laws, fitted to observations and admitted only within tolerance. "No admissible candidate" is a valid answer. | Recovers F=ma from observations (`examples/mind/newton_fit.es`), rejects wrong user claims (`fit_wrong_law.es`), retires a law that a later observation falsifies (`fit_contradiction.es`), and reports no admissible candidate for data with no such law (`fit_no_law.es`). All are tested in `tests/mind_cli.rs`. |
| **S3 Physics task suite (implemented)** | Hand-checked physics and unit tasks run as separate processes on one store, with restart retention, contradiction refusal, law recovery, and recovery from data with about 0.8% noise | `tests/physics_suite.rs`: F=ma, kinematics (22.6 m/s and 25.6 m), kinetic energy (9 J), unit conversion (2 km over 4 s is 500 m/s), a force plus a mass refused, a given not revised, KE law recovered from four observations and retained across a restart, the same law recovered from four observations with up to 0.8% noise (`kinetic_law_noisy`), the true law refused when stated with two observations (`too_few_observations`), a restated constant within 1% kept as unchanged while a constant 20% away is refused (`restated_constant`), a wrong constant refused at 100%, a falsifying observation retiring the law across a restart, and "no admissible candidate" for m a + 1 N. Chosen by the owner on 2026-12-27 as S3. |
| **S3b Procedures (prototype)** | Named reusable computations and explicit procedure evaluation. The earlier RK4 evaluator and the S4a model-admission path demonstrate reuse; complete use records and governed promotion remain open. | One procedure reused across two different problems; held-out evaluation and replay are executable |
| **S4a Expression induction (prototype)** | Construct sparse feature expressions in `.es`, fit on selected training records, apply held-out gates, and explicitly admit normalized executable models with replay checks; `run_isolated` provides a procedure-level training observation view | Noisy affine and nonlinear fixtures, honest negative controls, hostile-view and admission-builtin regressions, false-model refusal, and restart listing; not general discovery |
| **S4 Dialogue** | Follow-up questions that refer to earlier answers, and a conversation record | A scripted multi-turn session with the same answers on replay |
| **S5 Consolidation** | Compaction of the log into a snapshot, whose digest must match the chained log's head (the chain itself is in place since the hash-chain change) | Snapshot-and-replay produce byte-identical state |
| **S6 Metacognition** | The system explains why it cannot answer: missing names, dimension gaps, conflicts with admitted facts | Explanations are derived from refusal records, not written by hand |
| **S7 Puppet master** | A program that proposes new `.es` programs, evaluates them in an isolated store, and promotes one only by an explicit, reversible step | Promotion and rollback are tested; a bad proposal is refused |

The puppet master is S7. It is the point where the system starts to operate itself rather than answer questions. Before that point, the gate itself must be shown to discriminate, which is what S2 is for.

## 6. What is not claimed

- That the Rust 1.83 minimum job passes until CI says so. Local checks use Rust 1.88.
- That the `.es` syntax is stable. It is versioned in the log header and will change.
- That any stage above S3 is complete. S3b and S4a are explicitly bounded prototypes, not general discovery or autonomous promotion.
- That the S4a model gate handles physical units, calibrated uncertainty, causal interventions, or model rollback. Its current gate is dimensionless-only. The legacy split is logical; `run_isolated` now enforces procedure-level views, but side-effecting library admission remains a separate boundary.
- That the `.es` reasoning language is complete or fast. It is a small interpreter, and the solver scans all facts for each goal.
- That the fitter finds a law outside integer power laws with exponents from -2 to 2, or that it finds one from noisy data. A noisy first observation can hide a true law, and the result is then "no admissible candidate".
- That one measurement is robust. A single observation outside 1% retires a law, with no statistics. That is a policy, and it is recorded.
- That forbidding an atom is a negative fact. It is a constraint on the gate.
- That the dimensional check is complete. Only mass, length, and time are modelled, and the unit table is small.
- That this is intelligence, understanding, or consciousness. Each claim has to be earned by a stage's exit test.

## 7. Known gaps

- **No 1.83 result locally.** No Rust 1.83 toolchain is available in the sandbox. The CI minimum job is the only check on 1.83.
- **Constants and arguments are restricted.** Quoted text and arithmetic in atoms are not supported.
- **Scale (measured, release build, `derive 5`).** The solver indexes facts by predicate and by each constant argument (`facts_for`), and `set x = append(x, v)` pushes in place. Before these changes, 200 facts took about 0.6 s and 250 facts hit the 5-million-step limit. Now 1000 facts take 0.11 s, 3000 take 0.3 s, and 10000 take about 1.1 s with the list budget (the budget adds about 15% at 10000 facts; the solver alone measured 0.97 s). The cost is linear in the facts. The ceiling is the step limit: 10000 facts derive, 15000 stop at the limit, the same as the committed `HEAD` before the memory budget. Wall time has no budget of its own; the step limit is the guard.
- **Noise beyond 1% refuses a true law.** The fit's constant is the mean of the constants the observations imply, which averages noise within the tolerance. The gate has no noise term, so a true law whose observations spread beyond 1% is refused. This is the safe failure, and it is accepted for now: widening the tolerance would weaken the gate for every law. The remedy is more precise measurement. See [`THREAT-MODEL.md`](THREAT-MODEL.md), threat 7.
- **Three observations is a floor.** A law needs three observations that measure its variables. Observations that share one error can still admit a wrong law (threat 6).
- **Fit output is verbose.** Each `fit` records one refusal per candidate, which is about 25 lines for two inputs, most of them dimension mismatches. The log keeps them as negative knowledge, and the terminal shows them too.
- **S4a has two held-out paths.** The compatibility fixtures use a logical split; `run_isolated` now constructs a fresh procedure view with only named observations and pure builtins, and regressions check reserved-record reads and admission-builtin attempts. Ordinary `use` still executes top-level library statements before that view, so a declaration-only/governed library-loading policy remains a separate gap.
- **S4a model admission is append-only.** The kernel re-checks normalized model predictions on admission and replay, but model retraction, revision, rollback, calibrated uncertainty, and physical-unit composition are not implemented.
- **No input language.** Natural-language questions are not handled. Measuring that is S4 and later.
- **The log is tamper-evident except for a full rewrite.** Each record is chained to the one before, so an edit or a deletion in the middle is refused on load. A deleted last record is refused on the next run, because the head file `events.head` names it. Deleting the last records together with the head file, or rewriting the whole log with recomputed digests, passes unless the head recorded outside the store is checked with `--expect-head`. See [`THREAT-MODEL.md`](THREAT-MODEL.md), threats 2 and 9. Replay re-checks derived records and laws, but not givens.
- **The log grows without bound.** Each admitted statement adds a record, and the allocation budget bounds the memory of one statement, not the disk the log uses. Consolidation (S5) is the planned answer.
- **Basis labels do not check truth.** `assumed` means the user stated it. It does not mean it is true.
- **Refusal wording is not localized and is not yet a stable interface.**

## 8. Candidate ideas from Rattle, and what was done

Source: `https://github.com/anthropics/rattle`, read on 2026-12-27. Rattle is a research preview: it is not maintained, not accepting contributions, and not security audited. We take ideas from its design only. No code is borrowed, and nothing here is a dependency.

| # | Idea (from Rattle) | Decision | Where it is |
|---|---|---|---|
| 1 | State the trusted base, and separate tested assumptions from checked ones | **Done** | [`TRUST.md`](TRUST.md) |
| 2 | Threat model: what the gate protects against, and what it does not | **Done** | [`THREAT-MODEL.md`](THREAT-MODEL.md) |
| 3 | Contracts on rules and builtins (`requires` and `ensures`, checked at admission) | **Not built.** Rules are symbolic and the gate already checks each proof. Dimensions are already checked where quantities are defined. The physics suite needed no rule contracts. Revisit if rules start to compute over quantities. | This section |
| 4 | Effect and resource annotations on rules, mapped to the derive budget | **Not built.** The solver now scales close to linearly (10000 facts take 0.97 s), so per-rule costs are not yet a demonstrated need. The budget and fuel limits bound time per call. Revisit if a rule's candidate count is shown to dominate a run. | This section |
| 5 | Each admitted claim labelled as proof-checked or fit-tested | **Done** as the basis labels: `assumed`, `computed`, `proved`, `tested` | [`MIND-SYNTAX-v0.md`](MIND-SYNTAX-v0.md) §8 |

Two further changes came from the S3 work and are not from Rattle. Replay did not re-check `derived` records, so a hand-edited log could add an unproved fact; replay now runs the same proof check as admission. The solver scale work is recorded in §7.
