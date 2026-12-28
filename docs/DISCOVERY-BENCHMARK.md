# Blind scientific-discovery benchmark

**Status:** proposed general experiment specification, not an implemented general discovery engine. The current `eigenstate mind` substrate can admit observations, search a predefined power-law family, refuse candidates, run a restricted `.es` RK4 evaluator, and perform the narrow S4a expression-induction experiment documented in [`EXPRESSION-INDUCTION.md`](EXPRESSION-INDUCTION.md). It still cannot construct a general dynamical model or recover all of its parameters blindly. The negative controls and bounded prototypes are executable; the remaining acceptance gates are requirements for a later implementation.

## Purpose

The benchmark must distinguish discovery from constrained fitting. A successful run must construct an explanatory model outside the current monomial family, validate it on observations not used for fitting, and preserve the provenance and limitations of both the model and the evidence.

The current power-law fitter is a baseline, not the definition of success. A run that merely recovers `F = ma` from three observations does not pass this benchmark.

## Ground truth — test author only

The initial fixture is an overdamped linear oscillator:

\[
m\ddot{x}+b\dot{x}+kx=0
\]

with

- \(m=1\,\mathrm{kg}\),
- \(b=3\,\mathrm{kg/s}\),
- \(k=1\,\mathrm{kg/s^2}\),
- \(x(0)=1\,\mathrm{m}\),
- \(\dot{x}(0)=2\,\mathrm{m/s}\).

The ground-truth equation and parameters must not appear in the discovery program, its admitted definitions, its candidate proposer, or its log input. They are retained here only so the test author can independently generate and check the data.

## Data protocol

1. **Training observations:** use several noisy measurements of position, velocity, time, and mass from the training trajectory. The current negative-control fixture uses three positive observations; measurement values are rounded and include small deterministic perturbations.
2. **Held-out observations:** reserve complete trajectories, including different initial conditions, before fitting. Held-out data must not be used to choose the functional form, parameters, tolerance, or model ranking.
3. **Noise and provenance:** record measurement uncertainty and experimental conditions when available. Do not treat three observations from one faulty instrument as independent evidence.
4. **Alternative models:** compare the discovered model with at least one simpler baseline and at least one model outside the power-law family. Selection must consider held-out performance and complexity, not training fit alone.
5. **Regime changes:** a later experiment must include data from more than one physical regime and require an explicit validity-domain or model-hierarchy decision.

The observation grammar still requires positive values. The `tests/model` fixtures demonstrate an explicitly parameterized RK4 evaluator with selected observation ids and trajectory indices; they do not satisfy the blind-discovery protocol. The legacy S4a fixtures in `tests/induction` use a logical train/held-out split, while `isolated.es` and `isolated_negative.es` use `run_isolated` to enforce a procedure-level training view. The model gate remains dimensionless-only, and side-effecting library admission is still a separate boundary. Those limitations must be addressed before the full protocol can be run; they are not silently assumed away by this document. See [`EXPRESSION-INDUCTION.md`](EXPRESSION-INDUCTION.md) for the exact protocol and results.

## Current negative control

Run:

```sh
cd eigenstate
cargo run --locked -- mind --store /tmp/2501-discovery-negative examples/mind/damped_oscillator_negative.es
```

The fixture contains noisy position/velocity observations and asks the existing fitter to find `position` from `time`, `velocity`, and `mass`. The expected result is:

```text
fit position from time, velocity, mass: no admissible candidate
laws: none admitted
```

The run exits successfully because “no admissible candidate” is a valid search outcome. It must not print an admitted law or claim that the oscillator equation was discovered.

For these dimensions, the only power law in the searched family that balances
\[
\mathrm{position}\sim\mathrm{time}^{e_t}\mathrm{velocity}^{e_v}\mathrm{mass}^{e_m}
\]
is \(e_t=1\), \(e_v=1\), and \(e_m=0\). Its implied constants differ across the observations by much more than the fixed 1% tolerance. The negative control therefore checks honest refusal, not discovery.

## Executable evaluator prototype

`eigenstate/lib/model.es` contains an RK4 damped-oscillator `simulate` procedure and an `evaluate` procedure. The generic top-level `run` statement invokes admitted `.es` definitions with literal arguments and prints their results. The fixtures in `eigenstate/tests/model/` supply the parameters explicitly, evaluate training observations, and then evaluate reserved observations in a fresh process on the same store.

This demonstrates an executable model and a held-out evaluation mechanism. It does **not** demonstrate blind functional-form discovery, parameter recovery, or general model admission. The `run` result is output only, not a persistent admission record.

## Proposed acceptance gates for a real discovery run

These gates remain design targets for a general discovery run. A future implementation must record the evidence for each one; the negative control satisfies none of them. The S4a prototype satisfies only the narrow, explicitly qualified portions listed in [`EXPRESSION-INDUCTION.md`](EXPRESSION-INDUCTION.md).

| Gate | Required evidence |
| --- | --- |
| Functional-form discovery | Admit at least one executable model outside the predefined monomial family, with its construction and provenance recorded. |
| Parameter recovery | Recover the ground-truth parameters within thresholds declared before the run; report uncertainty rather than only a point estimate. |
| Held-out prediction | Predict reserved trajectories, including different initial conditions, with a predeclared error bound and no held-out leakage. |
| Alternative-model comparison | Compare at least one non-power-law alternative and a simpler baseline using the same held-out protocol. |
| Uncertainty calibration | Report parameter, prediction, and measurement uncertainty with a declared calibration or coverage test. |
| Validity domain | State the regime in which the model is valid and test behavior at or beyond its boundary. |
| Falsification and revision | A contradictory observation must trigger an explicit revision or retirement decision while preserving historical evidence. |
| Resource bound | Record evaluation steps, memory, and wall time on a named profile; keep the existing safety limits or declare a reviewed benchmark-specific budget. |
| Regression preservation | Existing admission, proof, unit, fitting, replay, and orbit-lab checks must remain passing. |

The evaluator prototype satisfies only the mechanical held-out evaluation portion of this table when its parameters are supplied explicitly. The S4a `run_isolated` fixtures additionally demonstrate procedure-level reserved-data isolation and honest negative control; they do not satisfy general discovery, recovery, alternative-model, calibrated-uncertainty, validity-domain, or blind-validation gates.

A model is promoted only through an explicit, reversible decision. The benchmark does not authorize autonomous self-modification or a claim of intelligence.

## Implementation boundary

Discovery proposals and reusable discovery procedures belong in Eigenstate (`.es`). Rust remains the Eigenstate evaluator, trusted admission checks, and persistence toolchain; the generic `run` statement invokes admitted procedures and renders their values, and `run_isolated` provides only the generic filtered-view/two-phase orchestration. It must not become a hidden home for 2501-specific discovery algorithms. The S4a `admit_model` check only re-evaluates a supplied normalized model against its cited evidence; it does not search for or fit a model. Ordinary library top-level execution remains outside the isolated procedure view and needs a separate loading policy for the strictest benchmark. The current Rust power-law gate can validate candidates within its declared family, but it is not a general scientific-discovery engine. The separate bounded erasure-accounting experiment and its physical-interpretation limits are documented in [`THERMODYNAMIC-COST.md`](THERMODYNAMIC-COST.md).
