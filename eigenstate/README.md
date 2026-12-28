# Eigenstate orbit-lab v0

This is the first executable test of the Eigenstate thesis. It is a narrow declarative runner, **not a general compiler**.

## Run

From this directory:

```sh
cargo test --locked
cargo run --locked -- examples/kepler_period.es
# Optional: evaluate multiple independent cases in one report
cargo run --locked -- examples/kepler_period.es examples/low_eccentricity_return.es
```

The first Cargo run fetches Helicity at the exact revision pinned in `Cargo.toml` and `Cargo.lock`. It then runs two existing implementations of the same Earth two-body propagation problem:

1. Helicity's universal-variable propagator.
2. Its adaptive Dormand–Prince integrator with `J2 = 0`.

The runner checks finite/converged output, relative energy and angular-momentum drift, and return-to-period position error. It records each adapter path and candidate parameters, plus the evaluator package version, Rust compiler version, compile target, source fingerprint, and pinned kernel revision. Work counters remain method-specific; a Newton iteration is not treated as equivalent to an integration step, and no wall-clock performance claim is made. The JSON report is generated as `eigenstate-report.json` in this directory and is git-ignored.

## Rust-only control

`cargo run --locked --bin rust-only-baseline` runs the same reference case, solvers, limits, and correctness checks using direct Rust constants and Helicity calls, without reading `.es` or invoking the Eigenstate parser/evaluator. It writes a machine-readable report to stdout. To reproduce the checked parity comparison:

```sh
cargo run --locked -- examples/kepler_period.es
cargo run --quiet --locked --bin rust-only-baseline > rust-only-baseline-report.json
python3 tests/compare_rust_baseline.py
```

The comparison checks case inputs, constraints, candidate outcomes, correctness metrics, and matching method-specific counters. This establishes parity for one narrow case only; it does not establish lower effort, better selection, or a performance advantage.

## Browser lab

With Rust/Cargo available on `PATH`, start the interactive evaluator on port 8080:

```sh
node web/serve.mjs
```

The page loads the example `.es` file, calls the local Rust evaluator through a same-origin endpoint, and displays the candidate results and evidence record. The endpoint accepts only the narrow `.es` declaration language; it does not execute submitted code.

## Project 2501 mind prototypes

`eigenstate mind` also runs the dimensioned knowledge substrate and the bounded S4a expression-induction experiment. The search and fitting are `.es` libraries; explicit model admission is checked again on replay. `run_isolated` provides a procedure-level training observation view and passes its result to an explicitly authorized continuation; ordinary library top-level execution remains a separate boundary. See `tests/induction/` for noisy affine and nonlinear fixtures, isolated and logical negative controls, hostile-view regressions, and promotion/replay examples. The protocol, measured results, and limitations are in `../docs/EXPRESSION-INDUCTION.md` and `../docs/MIND-SYNTAX-v0.md`.

```sh
cargo run --locked -- mind --store /tmp/2501-induce-multi tests/induction/multi.es
cargo run --locked -- mind --store /tmp/2501-induce-promote tests/induction/promote.es
cargo run --locked -- mind --store /tmp/2501-induce-isolated tests/induction/isolated.es
```

Use fresh store directories for repeated runs. These prototypes do not implement general blind discovery, physical-unit model composition, calibrated uncertainty, or model rollback.

## Deliberate limits

- Two Earth elliptic period-return fixtures; no star catalogue, 4,000-light-year coordinates, or galaxy model.
- Exactly two hard-coded Rust adapters; no arbitrary source generation, optimizer, or runtime mutation.
- A line-oriented `.es` subset for this one design; the syntax is provisional.
- Checks are executable acceptance tests, not formal proofs.
- The Helicity source is pinned so future upstream changes cannot silently change the experiment. Update the pin only with a reviewed comparison.
