# Eigenstate Completion Roadmap

**Status:** staged plan · **Current implementation:** orbit-lab v0 proof-of-concept · **No calendar estimates**

This roadmap defines what “complete” means for Eigenstate without confusing a useful programming language with the much larger post-human vision in Project 2501. It is a sequence of evidence gates: a later stage starts only when the earlier one has demonstrated enough value to justify its cost.

## North star

Eigenstate is being built to describe **bounded design spaces**—families of implementations with explicit laws, permitted variations, constraints, target profiles, objectives, and reproducible evidence—and to help find the small number of variants that matter.

Completion is not “the compiler can rewrite itself” or “the language can express anything.” Eigenstate v1 is complete when it is a stable, useful tool in real projects: a programmer can declare a meaningful design space, evaluate its candidates, understand why each passed or failed, and reproduce the result on a supported target. The language must demonstrate value against an ordinary Rust workflow, not merely duplicate it in new syntax.

## Scope boundaries

- **Implementation language:** Rust.
- **Initial users:** Project 2501's orbital simulation and the Helicity browser/game work; later, other projects with comparable design-space problems.
- **First source suffix:** `.es` in a project-scoped association. **Recommended unambiguous suffix:** `.eigenstate` for files distributed outside a controlled workspace, because `.es` is already used by JavaScript and Erlang tooling.
- **Initial target:** deterministic Rust-hosted evaluation using existing kernels. Native/WASM and graphics targets are later gates, not assumptions.
- **Explicitly not a v1 requirement:** a self-hosting compiler, a new operating system, direct-to-silicon code generation, arbitrary recursive self-modification, network replication, unlimited memory, or claims about consciousness.

## Milestones and exit gates

### M0 — Prove the design-space thesis with a real kernel · **DONE, narrow pilot**

**Built:** `eigenstate/` parses line-oriented `.es` declarations (multiple files per CLI invocation), pins Helicity at a fixed Git revision, and runs two existing Earth two-body solvers: universal-variable propagation and Dormand–Prince with `J2 = 0`.

**Current evidence:** twenty Rust tests pass locally; parser whitespace/comments, candidate-argument order, duplicate declarations, domain rejection with source lines, missing declarations at EOF, two period-return cases, aggregate serialization, and a real integrator no-progress failure with peer-result retention are covered. A two-file CLI run yields two cases and four admissible candidate rows. A stricter second case demonstrated a retained passing candidate beside a rejected candidate with a recorded reason. A JSON report records source identity, the pinned kernel revision, inputs, limits, and method-specific counters. There is no wall-clock claim and no ranking of unlike counters.

**Still open:** the pilot is not a general compiler, its syntax is provisional, and its value over Rust-only tests has not yet been demonstrated. Rust 1.88 was used locally; the declared Rust 1.83 minimum passes the Eigenstate CI workflow on the current branch.

**Gate to proceed:** keep this case as a regression baseline; do not call the language useful or complete on the strength of this one example.

### M1 — Freeze the v0 language contract · **CONFORMANCE EXPANDED; REVIEW IN PROGRESS**

A first, explicitly pilot-scoped contract is written in [`SYNTAX-v0.1.md`](SYNTAX-v0.1.md). This increment aligned the grammar with parser behavior for ASCII horizontal whitespace, inline comments, and either candidate-argument order; domain and missing-declaration diagnostics now include source/EOF lines. Twenty tests cover key acceptance/rejection cases. Before treating the contract as stable or expanding the parser, continue conformance review for:

- lexical rules, comments, identifiers, errors, and versioning;
- the meaning and evaluation order of `design`, `law`, `candidate`, and `require`;
- units and dimensional checking for every supported quantity;
- how assumptions, hard constraints, empirical tests, and objectives differ;
- deterministic semantics and which runtime/environment effects are forbidden or explicitly declared;
- candidate identity, failure isolation, evidence provenance, and report schema;
- how the language rejects unknown syntax or semantics rather than silently ignoring them.

**Deliverables:** versioned grammar, AST model, diagnostics with source locations, conformance fixtures, and an explicit statement of what is a proof, a test, or a measurement.

**Exit gate:** independent implementations or a parser plus a conformance suite agree on the same accepted/rejected declarations; invalid units and law/variation mismatches fail with actionable diagnostics. Keep the grammar small until this is true.

### M2 — Make the evaluator a real finite design-space engine · **FIRST CLI MATRIX IN PROGRESS**

The CLI now accepts multiple independent `.es` files as a finite case matrix. Candidate execution records per-candidate rejection reasons and keeps failed numerical outputs as JSON `null` metrics instead of dropping the row. Regression fixture `tests/fixtures/dopri_nonconvergent.es` exercises an actual Dormand–Prince no-progress result while preserving the universal-variable candidate's admissible outcome. This is a first increment, not a complete evaluator architecture: the declaration still fixes two adapters and there are no explicit refused/unsupported states. The report now includes compiler/target identity plus adapter paths and candidate parameters. The minimum-toolchain workflow passes on Rust 1.83; cross-platform behavior remains untested.

**Deliverables:**

- typed candidate/configuration data rather than string dispatch scattered through the runner;
- per-case and aggregate outcomes, with failed, refused, and unsupported cases distinguished;
- a versioned machine-readable report that records inputs, constraints, candidate parameters, source/compiler/kernel identities, and all results;
- Pareto filtering only for comparable, explicitly declared objectives; otherwise report incomparable metrics without ranking;
- reproducible test fixtures for a passing design, a rejected candidate, a no-admissible-candidate result, and malformed input.

**Exit gate:** the same input and pinned toolchain produce the same correctness report; every candidate gets an outcome; no failed candidate is silently dropped; a negative test demonstrates a real rejection reason.

### M3 — Establish the orbital-kernel reference suite

Broaden the current two-body comparison using cases already motivated by Helicity's source and tests: short and long propagation, forward and backward propagation where supported, near-circular and near-parabolic regimes, and documented overflow/non-convergence boundaries. Keep the universal-variable solver and numerical integration as distinct methods with separate limits.

**Deliverables:**

- test cases with independently justified expected values or invariants;
- an ordinary Rust-only baseline implementing the same evaluation protocol;
- method-specific operation counters, plus any common counters that can be justified;
- real timing only on named hardware/runtime profiles, with build, workload, sampling method, and uncertainty recorded;
- a written result explaining whether Eigenstate reduced mistakes or evaluation effort, found a useful candidate, or failed to add value.

**Exit gate:** all selected cases have declared domains and references; no algorithm is treated as ground truth merely because it is called the reference; the comparison can honestly conclude “no winner” or “not comparable.”

### M4 — Deliver Eigenstate v0.1 for one real project workflow

Make the design declaration reusable enough that Helicity can use it beyond a demonstration file. Do not move the physics algorithms into Eigenstate; keep domain kernels in their host library and make the boundary explicit.

**Deliverables:**

- a documented Rust adapter/interface for host-provided candidate implementations;
- reusable laws, case sets, constraints, and evidence reports;
- robust CLI behavior and nonzero exit codes for invalid declarations or failed acceptance gates;
- versioning and compatibility policy for declarations and reports;
- CI on the declared minimum Rust version, pinned source dependencies, formatting, linting, and regression tests.

**Exit gate:** at least one nontrivial Helicity workflow is driven by `.es`, its outputs are reproducible, and an equivalent Rust-only workflow is retained as a baseline. Evidence must show a real advantage (fewer errors, easier candidate comparison, or a materially useful candidate), or the language scope must be reduced.

### Helicity product track — make the world meaningfully interactive · **VISION CAPTURED; ENGINEERING NOT STARTED**

The Helicity ambition is that every player-addressable element can participate in a meaningful interaction and causal chain. This is stronger than making every object clickable and does not require simulating every atom at full detail every frame. The interaction contract and proposed vertical slice are in [`HELICITY-INTEGRATION.md`](HELICITY-INTEGRATION.md).

This track runs alongside Eigenstate milestones; it is not a compiler feature to invent in isolation. Start by tracing one real player action across affordance, preconditions, kernel state transition, downstream effects, feedback, and replay. Use that concrete slice to decide whether Eigenstate should express or validate any part of the design space.

**Exit gate for an interaction slice:** outcomes and refusals are observable and state-consistent; consequential effects propagate and replay; distance/LOD abstractions preserve declared outcomes within stated bounds; idle systems avoid unnecessary work; tests and device measurements support responsiveness claims. “Clicked and animated” alone does not pass.

### M5 — Test the multiscale-world requirement against actual code

The current Helicity source inspected for the pilot does not contain the stated 4,000-light-year position simulation. Do not claim this milestone is complete until that path exists in a project and can be measured.

**Prerequisite:** identify the real data, coordinates, transformations, query workload, and required precision across local and galactic scales.

**Possible Eigenstate contribution:** statically distinguish units and reference frames, declare precision/error budgets, compare hierarchical or origin-relative representations, and report where each representation is valid. These are hypotheses to test, not promised features.

**Exit gate:** a real workload spanning multiple scales has independently justified error bounds and test data; Eigenstate prevents at least one demonstrated class of unit/frame/precision mistake or materially improves the search for a viable representation. If ordinary Rust types and tests perform equally well, do not add bespoke language machinery for this use case.

### M6 — Add target profiles and portable execution only when needed

Helicity's browser, WASM, WebGL2, older Android, and integrated-graphics requirements are distinct targets. The evaluator must not substitute software-renderer timings for device measurements.

**Possible sequence:** native host profile → WASM profile → WebGL2-compatible shader or compute path, only where an actual kernel benefits from it. Keep simulation semantics separate from presentation and preserve target-specific evidence.

**Exit gate:** each supported target has a compatibility test and a measured resource profile on representative real hardware; unavailable features fail clearly or select an explicit fallback. Do not call a backend portable based solely on successful compilation.

### M7 — Governed evolution of designs (post-v1 research)

Only after candidate evaluation, lineage, and evidence are reliable should Eigenstate explore automated or agent-proposed structural variation.

**Required foundations:** isolated candidate builds, capability-restricted evaluation, immutable production versions, origin/lineage tracking, explicit promotion, rollback, resource limits, and a record of which tests and measurements admitted a candidate. Separate the authority to propose, evaluate, and promote.

**Not an exit criterion:** unrestricted self-modification, autonomous replication, self-generated goals, or any claim of subjective experience. Those are separate research problems, not features implied by an evolving compiler.

### M8 — Public release and ecosystem recognition

A public release requires a stable specification, tested compiler package, examples, migration/version policy, and reproducible build instructions. Editor support and global file association are separate deliverables.

**Editor status:** this repository has project-scoped VS Code association and local VS Code/Sublime syntax support. The `.es` mapping must remain scoped to avoid hijacking JavaScript, Erlang, or locale files. `.eigenstate` is the safer global association.

**GitHub Linguist:** defer a PR until the language has a stable syntax, representative sample files, a classifier strategy for `.es`, and enough independent public usage to satisfy Linguist's current published threshold. A one-line extension claim is not a responsible registration while the extension is ambiguous and the language is a new project.

**Exit gate:** clean installation from documented instructions, stable versioned syntax, editor behavior verified on fixtures, public examples outside this repository, and any external registry contribution supported by its current rules.

## Definition of Eigenstate v1 completion

Eigenstate v1 is complete when all of these are true:

1. **Language contract:** versioned grammar and semantics; diagnostics and conformance tests.
2. **Useful design spaces:** multiple cases and declared alternatives, hard requirements separated from objectives, explicit candidate failures.
3. **Trustworthy evidence:** reproducible reports tie results to source, candidate, dependencies, toolchain, target, test input, and measurement method.
4. **Real integration:** at least one meaningful workflow in an actual Project 2501/Helicity codebase uses Eigenstate, with a Rust-only baseline and documented evidence of incremental value.
5. **Target truth:** every supported target is stated narrowly and validated; no unmeasured performance or portability claims.
6. **Usability:** documented CLI, installation, tests, editor support, and compatibility policy.
7. **Safety boundary:** no active self-rewriting; future evolution proceeds through isolated, reviewed, rollback-capable candidates.

The larger post-human vision remains a research horizon. It does not block a useful v1, and a v1 release does not imply that the horizon has been achieved.

## Working order

**Now:** M0 is complete as a narrow pilot; M1's pilot syntax contract is written and conformance work continues. M2 has its first CLI matrix/report increment, but candidate execution failure isolation and evidence completeness remain open. Finish those tests before broadening cases or advancing to M3/M4. Only later consider the unimplemented 4,000-light-year path (M5), extra backends (M6), or governed evolution (M7). M8 follows real use, not branding-first registration.
