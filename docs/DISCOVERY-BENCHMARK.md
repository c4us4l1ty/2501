# Blind scientific-discovery benchmark

**Status:** proposed experiment specification, not an implemented general discovery engine. The current `eigenstate mind` substrate can admit observations, search a predefined power-law family, refuse candidates, and run a restricted `.es` RK4 model evaluator. It cannot yet construct a general dynamical model or recover its parameters blindly. The negative control and the explicitly parameterized evaluator prototype are executable; the other acceptance gates remain requirements for a later implementation.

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

The current observation grammar still requires positive values and has no benchmark-enforced train/held-out split or general executable-model interface. The `tests/model` fixtures demonstrate an explicitly parameterized RK4 evaluator with selected observation ids and trajectory indices; they do not satisfy the blind-discovery protocol. Those limitations must be addressed before the full protocol can be run; they are not silently assumed away by this document.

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

These gates are design targets. A future implementation must record the evidence for each one; none is satisfied by the negative control.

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

The evaluator prototype satisfies only the mechanical held-out evaluation portion of this table when its parameters are supplied explicitly. It does not satisfy the discovery, recovery, alternative-model, or blind-validation gates.

A model is promoted only through an explicit, reversible decision. The benchmark does not authorize autonomous self-modification or a claim of intelligence.

## Implementation boundary

Discovery proposals and reusable discovery procedures belong in Eigenstate (`.es`). Rust remains the Eigenstate evaluator, trusted admission checks, and persistence toolchain; the generic `run` statement only invokes admitted procedures and renders their values. It must not become a hidden home for 2501-specific discovery algorithms. The current Rust power-law gate can validate candidates within its declared family, but it is not a general scientific-discovery engine. The separate bounded erasure-accounting experiment and its physical-interpretation limits are documented in [`THERMODYNAMIC-COST.md`](THERMODYNAMIC-COST.md).
