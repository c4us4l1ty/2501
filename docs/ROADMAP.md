# Eigenstate Completion Roadmap

**Status:** staged plan · **Current implementation:** orbit-lab v0 proof-of-concept · **No calendar estimates**

This roadmap defines what “complete” means for Eigenstate without confusing a useful programming language with the separate 2501 `.es` implementation track. It is a sequence of evidence gates: a later stage starts only when the earlier one has demonstrated enough value to justify its cost.

## North star

Eigenstate is being built to describe **bounded design spaces**—families of implementations with explicit laws, permitted variations, constraints, target profiles, objectives, and reproducible evidence—and to help find the small number of variants that matter.

Completion is not “the compiler can rewrite itself” or “the language can express anything.” Eigenstate v1 is complete when it is a stable, useful tool in real projects: a programmer can declare a meaningful design space, evaluate its candidates, understand why each passed or failed, and reproduce the result on a supported target. The language must demonstrate value against an ordinary Rust workflow, not merely duplicate it in new syntax.

## Scope boundaries

- **Implementation language:** Rust.
- **Initial users:** Project 2501's orbital simulation and the Helicity browser/game work; later, other projects with comparable design-space problems.
- **First source suffix:** `.es` in a project-scoped association. **Recommended unambiguous suffix:** `.eigenstate` for files distributed outside a controlled workspace, because `.es` is already used by JavaScript and Erlang tooling.
- **Initial target:** deterministic Rust-hosted evaluation using existing kernels. Native/WASM and graphics targets are later gates, not assumptions.
- **Explicitly not a v1 requirement:** a self-hosting compiler, a new operating system, direct-to-silicon code generation, arbitrary recursive self-modification, network replication, unlimited memory, or claims about consciousness.

## Application feedback and scope guard

Helicity maintainers identified a useful future application: treat one entity's multiple scale/frame representations (for example, element set, integrated state, and catalogue row) as a bounded design space; make frame-boundary invariants and round-trip error explicit; emit ship-consumable evidence tied to a target profile and measurement; and compare measured objectives with a per-profile Pareto front. This is a candidate validation workload for Eigenstate, not a change to the 2501 `.es` track or a commitment to new syntax.

The order remains evidence-led: first establish whether Eigenstate adds value over direct Rust for the current pilot; then ground any frame-ladder experiment in transformations and workloads that actually exist in Helicity. Reports should explain the selected representation and its evidence without claiming general validity. Pareto analysis is appropriate only when objectives are measured and comparable within a named profile. No entity/affordance/event-bus DSL or GPU code generation is planned. Eigenstate remains a bounded design-space and evidence tool that may support the broader 2501 research direction; it does not itself deliver an autonomous, continually learning, self-modeling system.

## Milestones and exit gates

### M0 — Prove the design-space thesis with a real kernel · **DONE, narrow pilot**

**Built:** `eigenstate/` parses line-oriented `.es` declarations (multiple files per CLI invocation), pins Helicity at a fixed Git revision, and runs two existing Earth two-body solvers: universal-variable propagation and Dormand–Prince with `J2 = 0`.

**Current evidence:** twenty-two Rust tests pass locally (twenty-one unit tests plus one CLI integration test), including a ten-file syntax conformance corpus; parser whitespace/comments, candidate-argument order, duplicate declarations, domain rejection with source lines, missing declarations at EOF, two period-return cases, aggregate serialization, and a real integrator no-progress failure with peer-result retention are covered. A two-file CLI run yields two cases and four admissible candidate rows. A stricter second case demonstrated a retained passing candidate beside a rejected candidate with a recorded reason. A JSON report records source identity, the pinned kernel revision, inputs, limits, and method-specific counters. There is no wall-clock claim and no ranking of unlike counters.

**Still open:** the pilot is not a general compiler, the v0.1 contract is limited to the current parser subset, and its value over Rust-only tests has not yet been demonstrated. Rust 1.88 was used locally; the declared Rust 1.83 minimum passes the Eigenstate CI workflow on the current branch.

**Gate to proceed:** keep this case as a regression baseline; do not call the language useful or complete on the strength of this one example.

### M1 — Freeze the v0 language contract · **DONE FOR THE PILOT SUBSET**

The pilot-scoped contract is in [`SYNTAX-v0.1.md`](SYNTAX-v0.1.md). Its grammar now matches parser behavior for ASCII horizontal whitespace, comments, and either candidate-argument order. The document specifies declaration roles, evaluation order, units, hard requirements, and the boundary between observations/tests and proofs or external measurements. Domain and missing-declaration diagnostics carry source/EOF lines. Twenty-one tests pass, including a ten-file accepted/rejected syntax corpus. This closes M1 only for the current two-body pilot subset; it does not freeze the eventual Eigenstate language.

**Exit evidence:** the parser and conformance fixtures agree on accepted/rejected declarations; wrong units, law/variation mismatches, duplicates, malformed syntax, and invalid domains fail with actionable source-aware diagnostics. Any new grammar construct reopens this contract review before implementation.

### M2 — Make the evaluator a real finite design-space engine · **CLI OUTCOME MODEL IN PROGRESS**

The CLI accepts multiple independent `.es` files as a finite case matrix. Candidate statuses distinguish `admissible`, constraint `rejected`, and execution `failed`; case/report outcomes cover all-admissible, partial, no-admissible, and execution-failed runs. CLI integration coverage checks passing, partial, no-admissible, actual solver-failure, malformed, refused, unsupported, and unreadable inputs. Bad inputs are typed case records (with source fingerprints when readable) and do not erase sibling evidence. Repeated identical input is asserted byte-stable.

A direct Rust-only executable now evaluates the same Kepler case using hard-coded Rust inputs, the same two Helicity adapters, limits, and measurements—without `.es` parsing or the Eigenstate evaluator. CI compares its machine-readable report with the Eigenstate report for input/limit parity, candidate outcomes, correctness metrics, and method-specific counters. This is an initial protocol control, not evidence of incremental value: it covers one case and makes no effort or performance comparison. The 2501/Helicity frame ladder, target profiles, and multi-objective Pareto analysis remain future hypotheses; do not add syntax for them until grounded in real workloads and comparable measurements. Rust 1.83 CI passes; cross-platform behavior remains untested.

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
- an ordinary Rust-only baseline implementing the same evaluation protocol (a one-case parity control now exists; extend it alongside selected cases);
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

Eigenstate v1 and the 2501 `.es` implementation are separate deliverables; neither implies that the other is complete. The 2501 learning paradigms remain design targets until their own exit evidence exists.

## Track S — Project 2501 substrate in `.es`

**Status:** S0, S1, S2, and S3 (the in-house physics task suite) implemented (`eigenstate mind`), with bounded S3b/S4a procedure and expression-induction prototypes, tested locally with Rust/Cargo 1.88.0 from `@rustbin` (127 tests passed); CI on Rust 1.83 is recorded for each push in the commit history. Trusted base and threat model: [`TRUST.md`](TRUST.md), [`THREAT-MODEL.md`](THREAT-MODEL.md) · S1 and S2 reasoning in `.es` (owner decision: solver, rounds, and fitting in `lib/reason.es` and `lib/fit.es`) · **Design:** [`2501-SUBSTRATE.md`](2501-SUBSTRATE.md) · **Grammar:** [`MIND-SYNTAX-v0.md`](MIND-SYNTAX-v0.md)

The proposed blind-discovery benchmark is specified in [`DISCOVERY-BENCHMARK.md`](DISCOVERY-BENCHMARK.md). Its executable negative control checks honest refusal, and the explicit-parameter RK4 prototype demonstrates held-out evaluation. The bounded S4a prototype in [`EXPRESSION-INDUCTION.md`](EXPRESSION-INDUCTION.md) constructs sparse feature expressions in `.es`, fits selected training records, applies held-out gates, and explicitly admits normalized dimensionless models with semantic replay checks. Its `run_isolated` path now enforces procedure-level training observation views and restricts training builtins; the legacy fixtures remain logical, and side-effecting library admission is a separate boundary. It does not provide general discovery, blind decay-rate recovery, calibrated uncertainty, causal validation, physical-unit composition, or model rollback. The bounded abstract erasure-cost experiment is specified in [`THERMODYNAMIC-COST.md`](THERMODYNAMIC-COST.md); it does not implement a physical energy budget or event-driven/free-energy semantics.

Project **2501** is written in Eigenstate (`.es`); **Rust is only the toolchain for building Eigenstate, not the implementation of 2501**. The track runs alongside the Eigenstate milestones and does not change their exit gates. Its stages (dimensioned knowledge, rules, hypotheses, the physics task suite, procedures as S3b, dialogue, consolidation, metacognition, and the puppet master) each require their own exit evidence before the next begins. The five learning paradigms are recorded as design targets in [`2501-SUBSTRATE.md`](2501-SUBSTRATE.md), not as features already implemented. The stage list is in §5 of that document. Nothing in this track is a claim of consciousness.

## Working order

**Now:** M0 and the pilot-scoped M1 contract are complete. Typed per-candidate, per-case, aggregate, and input outcomes are covered, and a direct Rust-only control has begun with one parity-checked Kepler case. Run the parity check on Rust 1.83 CI, then assess what the declaration/report workflow actually improves versus ordinary Rust before broadening the orbital suite or adding the Helicity frame ladder. Keep frame/profile/Pareto work tied to existing transforms and real comparable measurements. The unimplemented 4,000-light-year path (M5), extra backends (M6), and governed evolution (M7) remain later work. The current 2501 implementation is the `.es` Track S, not a Rust cognitive module. S4a establishes a narrow executable-model, replay, and procedure-level isolation path; the next evidence gates are a governed library-loading policy, dimension-aware composition, calibrated uncertainty, and model retraction/rollback. Keep the five learning paradigms as separate `.es` exit-gated targets rather than treating this prototype as their completion.
