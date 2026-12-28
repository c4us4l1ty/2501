# S4a expression-induction prototype

**Status:** a bounded, executable `.es` experiment, not general scientific discovery. It constructs sparse linear combinations of generated feature expressions, fits their coefficients on selected training observations, applies predeclared error gates, and can explicitly admit a normalized executable model to the append-only log. The `run_isolated` path adds procedure-level capability isolation for training observations. It does not discover arbitrary equations, recover every dynamical parameter, establish causality, calibrate uncertainty, or provide rollback.

The full blind-discovery specification and its remaining gates are in [`DISCOVERY-BENCHMARK.md`](DISCOVERY-BENCHMARK.md). The grammar and log contract are in [`MIND-SYNTAX-v0.md`](MIND-SYNTAX-v0.md).

## Implementation boundary

`eigenstate/lib/induce.es` contains the feature generator, expression evaluator, subset search, normal-equation construction, Gauss–Jordan solver, model selection, and error diagnostics. These are `.es` programs, not hidden Rust discovery algorithms.

Rust supplies the Eigenstate language primitives, the generic two-phase `run_isolated` evaluator, and the trusted admission check. `eigenstate/src/mind/model.rs` evaluates a supplied feature AST against cited observations and checks its declared training and held-out error limits. It does not propose features or fit coefficients. Admission and replay use the same check, so recomputing a log hash is not sufficient to make a false model valid.

For an isolated call, Rust constructs a disposable knowledge view containing only admitted `.es` functions and the named training observations. The training machine can use list/math builtins and filtered `observations`; facts, rules, laws, models, beliefs, other observations, and state-changing or knowledge-exposing builtins are absent or unavailable. Its result is passed as the first argument to an explicitly authorized continuation, which runs with the ordinary full knowledge and can evaluate reserved records or call `admit_model`. Fuel, allocation, and erasure accounting are shared across the two phases. The fitting and selection algorithms remain in `.es`.

This is a boundary around **procedure execution**. Ordinary `use` still executes a library's top-level statements before an isolated call; a side-effecting library must be reviewed separately, and a definition-only library is required for the strictest benchmark loading policy. The isolated view does not retroactively constrain library admission.

The first model gate is deliberately restricted to **dimensionless observations**. The fixtures use normalized units such as `kg/kg`, `s/s`, and `m/m`. Dimensioned executable models require a reviewed rule for the dimensions of constants, powers, exponentials, logarithms, and composed terms; this prototype does not assume one.

## Feature grammar and search

A feature is a nested list with one of these forms:

| Form | Meaning |
| --- | --- |
| `["const"]` | The constant feature `1`. |
| `["var", name]` | The value of an input observation. |
| `["pow", expression, integer]` | Integer power, from -16 through 16. |
| `["exp", expression]`, `["log", expression]`, `["sqrt", expression]` | Math features; invalid domains and non-finite results become `none`. |
| `["add", a, b]`, `["sub", a, b]`, `["mul", a, b]`, `["div", a, b]` | Binary composition; division by zero becomes `none`. |
| `["neg", expression]` | Negation. |

For multiple inputs, `induce_feature_library` generates constants, variables, squares, pairwise products, and pairwise sums. For one input it also generates exponential, negative-exponential, and logarithmic features. The target equation and its coefficients are not inputs to the generator.

The search considers feature subsets of size one through three. It fits a linear combination by ordinary least squares on the selected training records only. Candidates must have at least four training records and a residual degree of freedom. Selection is:

1. fewer fitted coefficients;
2. smaller expression complexity, which avoids choosing an algebraically redundant representation merely because of floating-point noise;
3. smaller training maximum relative error, then training RMSE;
4. deterministic feature order for exact ties.

Only candidates passing both predeclared training gates (maximum absolute relative error and RMSE) are eligible. The selected model is evaluated on the reserved ids **after** fitting and selection. A held-out failure returns `held-out refusal`; it does not trigger a search for another model until one passes.

The compatibility fixtures `multi.es`, `nonlinear.es`, and `negative.es` use a **logical split**: the observations are present in the store, and the library could call `observations()` directly. The regression changes every held-out target and confirms that the fitted coefficients remain unchanged, but that path is not a capability sandbox.

The `isolated.es` and `isolated_negative.es` fixtures use the enforced two-phase path instead. `induce_train` receives no held-out ids or held-out limit. During its phase, a hostile procedure cannot read reserved records through `observations()` or call `admit_model`; regressions check both cases. The authorized `induce_promote_isolated` continuation re-evaluates the exact candidate on training and reserved records, then offers it to the kernel gate. Changing every held-out target leaves the training coefficients unchanged and produces `held-out refusal`, not another search.

## Model admission and replay

`run induce_discover(...)` is output-only. It does not admit the returned candidate. The separate `induce_discover_admit(...)` wrapper is the explicit authorization to call the `admit_model` builtin after the candidate has passed the `.es` gates. For the isolated protocol, `run_isolated ... induce_train(...) then induce_promote_isolated(...)` supplies the same explicit authorization only to the continuation; the training phase cannot call that builtin.

The kernel then checks:

- a valid unique model id, target, inputs, feature/coefficient lengths, finite coefficients, and nonnegative finite limits;
- unique, disjoint training and held-out ids, with all cited observations present;
- at least four training records and a residual degree of freedom;
- dimensionless target and input measurements;
- finite feature evaluations and predictions;
- maximum absolute relative error and RMSE within the declared limits on **both** training and held-out evidence.

A `model` record stores the feature AST, coefficients, evidence ids, limits, and provenance in the existing hash chain. Replay repeats the semantic check and refuses duplicate model ids. The `models` statement lists admitted models after a restart.

This is empirical admission, not proof of discovery or causality. The gate verifies the recorded model's predictions; it cannot prove that a library fitted without leakage. Model retraction, revision, rollback, and contradiction handling are not implemented.

## Executable fixtures and measured results

All fixtures are under `eigenstate/tests/induction/`.

| Fixture | Result |
| --- | --- |
| `multi.es` | Noisy observations from two trajectory segments. Selected features `[const, x, z]`; coefficients `[1.199376, 0.799487, 0.301943]`; training max/RMSE `0.1386% / 0.0922%`; held-out max/RMSE `0.0992% / 0.0722%`. |
| `nonlinear.es` | Selected features `[const, exp(-tau)]`; fitted intercept/amplitude `[0.499676, 2.002611]`; training max/RMSE `0.1225% / 0.0908%`; held-out max/RMSE `0.0564% / 0.0468%`. |
| `negative.es` | Alternating targets produce `no admissible candidate`; the process exits 0 and admits no law or model. |
| `invalid.es` | Exponential overflow, logarithm of zero, and division by zero each return `none` rather than aborting the run. |
| `promote.es` | Explicitly admits `linear_multi`; a fresh process replays and lists it with `models`. |
| `isolated.es` | Runs `induce_train` under the observation view, then admits `linear_multi_isolated` through the authorized continuation; replay lists the model. |
| `isolated_negative.es` | The isolated training phase returns `no admissible candidate`; the continuation admits no law or model. |

The test-author ground truth for `multi.es` is `y = 1.2 + 0.8x + 0.3z` with deterministic noise. The fitted coefficients are within 0.0007 of those values. For `nonlinear.es`, the ground truth is `y = 0.5 + 2 exp(-tau)` with deterministic noise. The fitted intercept and amplitude are within 0.0027 of their ground-truth values. **The decay rate is fixed to one by the generated feature grammar; it is not blindly recovered.**

Independent Python least-squares calculations reproduced the coefficients and error statistics to the printed precision. The constant and best one-feature baselines are included in each discovery report; they are not a comprehensive alternative-model comparison.

Run the fixtures with:

```sh
cd eigenstate
cargo run --locked -- mind --store /tmp/2501-induce-multi tests/induction/multi.es
cargo run --locked -- mind --store /tmp/2501-induce-nonlinear tests/induction/nonlinear.es
cargo run --locked -- mind --store /tmp/2501-induce-negative tests/induction/negative.es
cargo run --locked -- mind --store /tmp/2501-induce-promote tests/induction/promote.es
cargo run --locked -- mind --store /tmp/2501-induce-isolated tests/induction/isolated.es
cargo run --locked -- mind --store /tmp/2501-induce-isolated-negative tests/induction/isolated_negative.es
```

Use fresh store directories for repeated runs. The regression tests use isolated temporary stores.

## Acceptance-gate status

| Gate | Status in this prototype |
| --- | --- |
| Functional form outside the monomial family | **Narrowly demonstrated** within the declared feature grammar; not general discovery. |
| Parameter recovery | **Narrowly demonstrated** for fitted linear coefficients; nonlinear decay rate is not recovered. |
| Held-out prediction | **Procedure-level capability isolation demonstrated** by `run_isolated`; the legacy path remains logical, and side-effecting library admission is a separate reviewed boundary. |
| Alternative models | Constant and best one-feature baselines are reported; broader model comparison remains open. |
| Uncertainty calibration | **Not demonstrated.** RMSE and residual standard deviation are diagnostics, not calibrated intervals. |
| Validity domain | **Dimensionless normalized data only.** No physical-unit or regime-boundary claim. |
| Falsification and revision | **Not implemented for admitted models.** Existing power-law retirement is separate. |
| Resource bound | Existing fuel and allocation limits apply; no wall-time or physical-energy claim. |
| Regression preservation | Full suite passes **127 tests** with Rust/Cargo 1.88.0. |

## Remaining work

The next evidence gates are a declaration-only or otherwise governed library-loading policy, dimension-aware model composition, nonlinear parameter recovery with uncertainty, calibrated held-out coverage, causal intervention tests, and explicit model retraction/rollback. The procedure-level observation view is implemented, but none of those remaining gates is implied by the successful fixtures above.
