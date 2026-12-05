# Eigenstate: a language for consequential variation

**Design brief v0.1 · 2026-12-05 · First narrow Rust prototype exists; general compiler not implemented**

This document establishes the immediate technical direction for Eigenstate. It narrows the wider Project 2501 vision into something that can be implemented, measured, criticized, and revised. A small Rust evaluator now exercises the thesis on one pinned Helicity kernel. It is a pilot, not evidence that a general compiler, optimizer, or performance advantage already exists.

## 1. Thesis

Eigenstate's central unit is not one program. It is a **bounded design space**: a family of implementations whose permitted differences, required properties, target resource envelopes, evaluation procedures, and evidence are explicit.

The compiler's purpose is to help locate valuable regions of that space. It should not celebrate the number of candidates it can produce. Most candidates should be rejected cheaply; a small set should survive because they meet the constraints and have evidence of a useful trade-off.

> **Eigenstate makes consequential change explicit, searchable, and accountable.**

A new language is justified only if it makes this workflow materially more reliable or useful than writing one implementation in an existing language and testing it by hand. Novel terminology, an elaborate type system, and the ability to mutate code are not evidence of that advantage.

## 2. The design-space model

A design is a tuple:

\[
D = (L, I, V, P, O, E)
\]

where:

- **L — Laws:** the declared meaning of the computation, including units, time, coordinate frames, numerical behavior, and permitted environmental assumptions.
- **I — Invariants:** properties candidates must satisfy. Each invariant names its checking method: static proof, executable property test, differential comparison, or another explicit checker.
- **V — Variations:** a finite, declared set of well-typed transformations or alternatives. Examples include coordinate representations, integration methods, data layouts, and approximation levels. Arbitrary source rewriting is outside v0.1.
- **P — Profiles:** target-specific resource limits and execution conditions, such as a browser/WASM profile or a constrained mobile profile. Limits are inputs to the design, not universal constants invented by the compiler.
- **O — Objectives:** measurable quantities to improve, such as error, latency, memory, or energy. Multiple objectives remain separate; candidates are compared on a Pareto frontier rather than silently collapsed into one score.
- **E — Evidence:** the reproducible tests and measurements used to judge candidates, with their inputs, target, toolchain, and result recorded.

A candidate is **admissible** only if it satisfies the hard invariants and profile constraints under the specified checks. Among admissible candidates, Eigenstate reports trade-offs and supporting evidence. It must not label a benchmark as a proof, a proof as a performance result, or a ranking as objective truth.

## 3. What counts as a meaningful variation

A variation is not a random edit. It is an explicit operation over a typed part of a design, with a known boundary and a testable effect. For example, a simulation design could expose alternatives for:

- how positions are represented across scales and reference frames;
- which propagation algorithm is used within a stated validity range;
- when a higher-fidelity method replaces an approximation;
- how data is partitioned or streamed.

The compiler should search only the alternatives the design declares. It may later help discover new alternatives, but proposing a candidate and accepting it are different operations. A candidate must retain its origin and evaluation record so that a result can be reproduced or rejected later.

The search process is allowed to return **no acceptable candidate**. That is a useful result: it indicates that the declared space, constraints, measurements, or implementation cannot yet meet the target. It must not silently weaken a hard constraint to manufacture a winner.

## 4. First application: solver choice in Helicity's orbital kernel

I inspected the public `c4us4l1ty/odderon` repository at commit [`632b182a0567fad219fbf9fc7b7b11abfe6243ae`](https://github.com/c4us4l1ty/odderon/tree/632b182a0567fad219fbf9fc7b7b11abfe6243ae). The concrete kernel already present is orbital mechanics, not a galaxy-scale position engine:

- [`helicity_astro::propagate`](https://github.com/c4us4l1ty/odderon/blob/632b182a0567fad219fbf9fc7b7b11abfe6243ae/crates/helicity-astro/src/lib.rs#L678) uses a universal-variable closed-form two-body propagator with Newton iteration and reports iterations, residual, convergence, and overflow.
- [`integrate_j2`](https://github.com/c4us4l1ty/odderon/blob/632b182a0567fad219fbf9fc7b7b11abfe6243ae/crates/helicity-astro/src/integrate.rs#L342) uses adaptive Dormand–Prince 5(4). With `J2 = 0`, it integrates the same point-mass two-body equations by a different numerical method and reports accepted/rejected steps.
- [`reference-orbit.rs`](https://github.com/c4us4l1ty/odderon/blob/632b182a0567fad219fbf9fc7b7b11abfe6243ae/crates/helicity-astro/tests/reference-orbit.rs) already fixes a reference case (`a = 9,800 km`, `e = 0.30`) and checks orbital properties against independently derived values. [`j2-crosscheck.rs`](https://github.com/c4us4l1ty/odderon/blob/632b182a0567fad219fbf9fc7b7b11abfe6243ae/crates/helicity-astro/tests/j2-crosscheck.rs) also checks the numerical integrator's energy and angular-momentum drift with `J2 = 0`.

That gives the first design space a real shape: **for a declared two-body initial state and elapsed time, which solver meets the correctness envelope with the least measured work?** Its first alternatives are the existing universal-variable solver and the existing adaptive integrator configured with `J2 = 0`—not invented algorithms. Tests should cover the existing reference orbit and a small set of declared edge cases, with convergence, finite output, energy, angular momentum, and cross-solver agreement as separate checks.

The counters are not interchangeable: a Newton iteration is not one Dormand–Prince step (which evaluates multiple stages). v0.1 must report each native counter honestly. If it wants to compare cost, it needs common operation/function-call counters or actual measurements on a named target; it may not rank “iterations” against “steps” as if they had equal cost. Correctness thresholds should start from the repository's tests and be reviewed for this comparison, not invented to crown a winner.

This source snapshot does **not** implement the stated 4,000-light-year simulation. In particular, `catalogue.rs` deliberately contains opaque-body constants rather than star positions, and the repository describes stellar catalogues as data that may enter through a separate survey seam. The galaxy-scale ambition remains an important future requirement, but it is not a valid first benchmark until the corresponding coordinate/data path exists. When it does, scale-aware frames and precision become a new design space, not a claim retroactively attributed to this orbital kernel.

Helicity's browser, WASM, WebGL2, and older-device constraints still make target profiles relevant. They do not imply that Eigenstate can bypass bandwidth, shader, browser, or hardware limits. GPU code generation is not part of this first vertical slice.

## 5. Runtime change and the post-human direction

The long-range vision includes systems that change their own architecture and learning mechanisms. Eigenstate should approach this as an engineering problem before making claims about agency or consciousness.

The initial safety boundary is:

- a running, trusted version does not rewrite itself in place;
- proposed changes create isolated candidate versions with recorded lineage;
- candidates are checked and measured against declared conditions;
- promotion is an explicit, atomic step with a rollback path;
- the authority to propose, evaluate, and promote are separable capabilities.

Later systems may automate more of this lifecycle or evolve their own variation operators. They still need a way to distinguish valid change from merely different change. Unrestricted self-modification, replication across networks, phenomenal consciousness, and claims of unbounded memory are explicitly outside this language's first milestones.

## 6. What Eigenstate is not claiming

Eigenstate will not, by virtue of being a new language:

- exceed the physical limits of a target processor or graphics device;
- make arbitrary programs faster than C or Rust;
- store or recover unlimited exact history in finite hardware;
- turn a mathematical analogy into a correctness proof;
- guarantee that an objective function captures what humans value;
- guarantee that evolution, search, or self-modification produces progress.

Its potential leverage is narrower and more defensible: make a carefully selected family of changes easier to explore while preserving stated properties and retaining evidence about why a candidate was accepted.

## 7. Initial implementation boundary

The compiler and tooling are being written in Rust. The first executable slice lives in [`eigenstate/`](../eigenstate/):

- `examples/kepler_period.es` is a small line-oriented design declaration for one Earth two-body reference case.
- `src/main.rs` parses the declaration, checks its units and domain, dispatches two named solver adapters, evaluates the declared constraints, and writes `eigenstate-report.json`.
- `Cargo.toml` and `Cargo.lock` pin the exact Helicity source revision used by the adapter.

This is deliberately **not yet a general compiler**. The parser only knows this pilot's two-body schema; the candidate implementations remain in the pinned Rust library. It does not synthesize or mutate code, prove arbitrary invariants, rank incomparable cost counters, or emit a second backend. The parser rejects unknown candidates, wrong units, and a nonzero `J2` under the `two_body` law rather than silently accepting them.

The next language step is not to add keywords for their own sake. It is to test whether the declaration can represent multiple cases and constraints cleanly, and whether the evaluator can preserve candidate-specific failures and evidence without embedding the Helicity algorithms in the language implementation. A later backend may target Rust/WASM; GPU targets require a separate compatibility and measurement decision.

## 8. Falsifiable success criteria and first result

The first executable slice now exercises several criteria, but it does **not** yet establish Eigenstate's incremental value:

- **Constraint enforcement — demonstrated narrowly:** six Rust tests pass, including rejection of a length with the wrong unit, a nonzero `J2` under the two-body law, an unknown candidate, and a syntactically valid design whose return-error bound rejects both implementations. These are parser/evaluator checks, not general proofs.
- **Candidate execution — demonstrated on one case:** both pinned Helicity solvers run for the same declared orbit and satisfy its current limits.
- **Evidence — emitted:** the runner writes JSON containing the `.es` source fingerprint, pinned Helicity revision, input values, constraints, candidate status, residuals, and method-specific work counters.
- **Reproducibility — partial:** the source revision and input declaration are pinned and a repeated local run is stable. Cross-platform replay and the Helicity project's pinned Rust 1.83 toolchain have not yet been checked here.
- **Useful selection / incremental value — not established:** both candidates pass; the evaluator intentionally does not rank Newton iterations against Dormand–Prince steps, and it has no common calibrated cost model or device timing.

The initial reference run used `a = 9,800 km`, `e = 0.30`, `i = 0.55 rad`, and one period (`9,654.951444789 s`). The universal-variable solver returned within `2.4×10⁻⁹ km` of the initial position in one Newton iteration. Dormand–Prince at `1e-12` relative tolerance returned within `2.61×10⁻⁷ km`, with 403 accepted and zero rejected steps. Their final positions differed by `2.63×10⁻⁷ km`; the adaptive integration's relative energy and angular-momentum drifts were `3.13×10⁻¹²` and `2.08×10⁻¹²` respectively. These are correctness observations for one run, **not a timing result or proof that one method is universally superior**.

The run uses an unrounded period computed from the orbit parameters. The published test literal is rounded, which by itself leaves a roughly 0.215 m return offset; the pilot avoids mistaking that input rounding for solver error.

The remaining success criteria are:

- **Semantic clarity:** exercise the declaration over more than one case, including a boundary/invalid case, and make failures unambiguous.
- **Useful selection:** establish a meaningful shared cost measure or keep the results explicitly incomparable; never manufacture a winner.
- **Incremental value:** compared with a Rust-only baseline, catch a class of errors the baseline missed, make declared alternatives substantially easier to evaluate, or find a useful candidate the baseline workflow did not. Otherwise, simplify or stop.

Performance claims must name the hardware, browser/runtime, build, workload, and measurement method. No claim of superiority is accepted from source-code length, theoretical operation counts alone, or measurements on a software renderer presented as device performance.

## 9. Decisions still open

The first pilot has fixed the first kernel, two candidates, and a runnable example. The next unresolved questions are:

- which additional orbit cases best expose the limits of each solver (near-parabolic, long-duration, backward propagation, and extreme hyperbolic cases are candidates, not assumptions);
- how the language should express reusable laws, case matrices, and candidate parameters without turning into an ad hoc config format;
- whether a shared cost measure can be defined for these methods, or whether target-specific measurements should remain a separate later layer;
- how evidence reports should record toolchain identity, target profile, and failures across multiple runs.

The 4,000-light-year ambition remains a later test: the inspected source at the pinned revision does not yet contain that coordinate/data path.

## 10. First milestone

**Milestone 0 — solver-space proof, not language spectacle: in progress.** A Rust executable now parses `examples/kepler_period.es`, evaluates the two existing Helicity solvers, applies declared limits, and emits a JSON report. Six tests pass locally with Rust 1.88.0. This establishes that a small declaration can drive a real comparison; it does not establish a general language, cross-platform reproducibility, or a performance advantage.

The next implementation increment is a multi-case design declaration with explicit candidate failure records, followed by a meaningful comparison against the equivalent Rust-only test workflow. Keep the evaluator narrow until that comparison proves useful. Publish failures as well as wins; do not advance to a formal optimizer, custom backend, runtime mutation, or GPU compilation merely because the first parser runs.
