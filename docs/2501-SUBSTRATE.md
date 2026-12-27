# Project 2501 on Eigenstate: the substrate

**Status:** v0 substrate in `eigenstate/src/mind/` · compiled and tested with Rust 1.88.0 (the `@rustbin` toolchain): `cargo fmt --check`, `clippy -D warnings`, all tests, and every CI step except the Rust 1.83 minimum job, which has no toolchain available here · **not roadmap-committed beyond the Track S note in [`ROADMAP.md`](ROADMAP.md)**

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

## 3. The core idea: admission is the epistemology

Most knowledge systems store whatever they are told. This substrate treats every statement as a **claim that must pass a gate**. The gate is the same kind of admissibility check Eigenstate already applies to candidate solvers, now applied to beliefs.

1. **Admission, not storage.** A statement is either admitted, or refused with a recorded reason. A refusal is kept in the log as negative knowledge: the system can later show what it was told and rejected, and why.
2. **Units are part of meaning.** Every quantity carries dimensions (mass, length, time). A belief with the wrong dimensions cannot be formed, and neither can a definition that adds kilograms to metres per second squared.
3. **Derived knowledge stays valid under revision.** A definition is admitted only if it evaluates now. A revision may not change a fact's dimensions, and it is refused if it would leave any definition non-finite. So a definition that is dimensionally valid today stays valid under every future revision. This is checked, not assumed.
4. **Revision is lineage, not overwrite.** The state is `replay(log)`. A later `revise` adds a record and keeps the earlier one. A restart replays the same log and gets the same state. Identity here means the admitted history together with the gate that admitted it.
5. **Provenance on everything.** Each fact and definition records its `file:line`.
6. **Proposal is not acceptance.** Anything that generates candidates (later, the puppet master) can only propose. Only the gate admits. This is the separation of propose, evaluate, and promote required by the roadmap's M7 gate.

## 4a. The S1 language core (proposed, not implemented)

S1 needs reasoning written in `.es`, so the language must grow beyond straight-line statements. The Rust kernel gains only what a library cannot provide for itself:

- **Relations.** `fact metal(copper)` admits a predicate fact through the same gate as a quantity. Arguments are names, numbers, or quoted text.
- **Rules.** `rule expands(X) if metal(X) and heated(X)` is stored as data. The kernel checks that every variable in the head appears in the body.
- **Control.** `def name(params) ... end`, `let`, `if ... then ... else ... end`, `for x in list do ... end`, and list literals. Recursion is allowed under a depth limit.
- **Primitives.** `facts()`, `rules()`, `match(pattern, term)`, and `admit(term, proof)`. `admit` is the only way a derived fact enters the state, so every derivation passes the gate.
- **Proofs.** Each derived fact stores its rule name and premise identifiers. `explain` walks them back to given facts.

The forward-chaining engine itself is `lib/reason.es`: a `def` that loops over rules until no new fact is admitted. Nothing about inference is built into Rust.

Open choices for approval before implementation:

1. **Syntax.** A line-oriented `end`-terminated form, as now (recommended, consistent with v0), or a bracketed form.
2. **Negative facts.** Whether `not metal(glass)` is admitted as a closed-world assumption or only as an explicit refusal record. Recommended: explicit records only, so no conclusion relies on silence.
3. **Termination.** A fixed budget of derivation steps, with `budget exhausted` as a reported outcome (recommended), rather than an unbounded search.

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
| **S0 (v0, written)** | Dimensioned facts, derivations, revision lineage, refusals, restart replay | The F=ma demonstration; refusal tests; malformed input admits nothing |
| **S1 Rules** | Horn-style rules that derive facts from facts, with a proof chain for each conclusion | A conclusion that no single statement contains, derived from two rules, with its chain printed |
| **S2 Hypotheses** | A declared family of candidate laws, fitted to observations and admitted only within tolerance. "No admissible candidate" is a valid answer. | Recovers F=ma from observations, and rejects a deliberately wrong law |
| **S3 Procedures** | Named reusable computations with a record of each use | One procedure reused across two different problems |
| **S4 Dialogue** | Follow-up questions that refer to earlier answers, and a conversation record | A scripted multi-turn session with the same answers on replay |
| **S5 Consolidation** | Compaction of the log into a snapshot, with a hash chain that proves the snapshot equals the replay | Snapshot-and-replay produce byte-identical state |
| **S6 Metacognition** | The system explains why it cannot answer: missing names, dimension gaps, conflicts with admitted facts | Explanations are derived from refusal records, not written by hand |
| **S7 Puppet master** | A program that proposes new `.es` programs, evaluates them in an isolated store, and promotes one only by an explicit, reversible step | Promotion and rollback are tested; a bad proposal is refused |

The puppet master is S7. It is the point where the system starts to operate itself rather than answer questions. Before that point, the gate itself must be shown to discriminate, which is what S2 is for.

## 6. What is not claimed

- That v0 compiles or passes in CI until CI says so.
- That the `.es` syntax is stable. It is versioned in the log header and will change.
- That any stage above S0 exists.
- That the dimensional check is complete. Only mass, length, and time are modelled, and the unit table is small.
- That this is intelligence, understanding, or consciousness. Each claim has to be earned by a stage's exit test.

## 7. Known gaps

- **Unverified compilation.** The authoring environment could not reach a Rust toolchain. Formatting (`cargo fmt --check`) and lints (`clippy -D warnings`) have not been run. CI will show the first result.
- **Ad hoc grammar.** It is line-oriented and deliberately small. The grammar needs a contract document before it is relied on, as `docs/SYNTAX-v0.1.md` does for orbit-lab.
- **No input language.** Natural-language questions are not handled. Measuring that is S4 and later.
- **Refusal wording is not localized and is not yet a stable interface.**
