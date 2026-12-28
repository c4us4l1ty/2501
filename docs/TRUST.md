# Trusted base of `eigenstate mind`

**Scope:** `eigenstate mind` as built for S0 to S3 (givens, definitions, rules, observations, laws, and the physics task suite). The threats and their residual risks are in [`THREAT-MODEL.md`](THREAT-MODEL.md). This page says what the system relies on, and what is only tested.

## 1. The guarantees, and the code that gives them

Only Rust code can admit a fact, a law, or a definition. The `.es` library proposes; the Rust gate decides.

| Guarantee | Enforced by | Evidence |
| --- | --- | --- |
| A derived fact is concluded by a named rule from premises that are already admitted, in body order | `verify_derivation` in `engine.rs`, called at admission and at log replay (`store.rs`) | `a_valid_proof_is_admitted`, `a_forged_conclusion_is_refused_and_leaves_no_trace`, `a_hand_edited_record_breaks_the_chain_on_restart`, `a_forged_derivation_with_a_valid_digest_fails_its_proof` |
| A query answer and its premises refer to admitted facts | Kernel validation in `Statement::Query` (`mod.rs`) checks every grounded goal and premise before printing | `query_answers_must_refer_to_admitted_facts` |
| Atom matching requires equal argument counts | `match_atom` in `logic.rs` rejects different arities before matching | `matching_rejects_different_arity` |
| A forbidden atom is never derived | `verify_derivation` and replay | `forbidden_conclusions_are_refused_and_recorded` |
| A given is not revised by restating it | `mod.rs`, the `given` arm | `given_conflict` physics case |
| Every quantity, definition, observation, and law is dimension-checked | `units.rs`, `expr.rs`, `fit.rs` (`check_law`) | `unit_mismatch` and `unit_conversion` physics cases; fit refusals in `mind_cli` |
| A law is admitted only if its constant is positive and finite, its dimensions balance, at least `MIN_EVIDENCE` (3) observations measure all its variables, and every one of them agrees within `TOLERANCE` (1%) | `fit.rs` (`check_law`), `engine.rs` (`admit_law`) | `wrong_constant`, `too_few_observations`, `kinetic_law`, `no_power_law` physics cases; `two_observations_are_not_enough_to_admit_a_law` |
| A restated constant is the same law only if it agrees with the admitted constant within `TOLERANCE` and passes the gate on the observations. The admitted constant is kept | `engine.rs` (`admit_law`) | `restated_constant` physics case |
| A law falsified by an observation is retired, and stays retired across restarts | `knowledge.rs` (`contradict`), replay | `kinetic_law` physics case, steps 3 and 4 |
| The values one statement may build or pass are bounded: 20,000,000 list nodes per statement (a node count, not bytes; the measured peak for the `concat` case is 338 MB). Past that the run stops with an error and does not abort | `engine.rs` (`charge`, `ALLOCATION_BUDGET`) | `a_program_that_would_exhaust_memory_is_stopped_with_a_message` |
| The log replays to the same admitted state, or the load fails | `store.rs` | `admitted_facts_survive_restarts_and_contradictions_are_refused`, `chained_derivation_is_budgeted_proved_and_survives_restart` |
| Each record is chained to the one before it, so an edit or a deletion in the middle is refused on load | `store.rs` (`read_records`, `chain_digest`), `sha256.rs` | `an_edited_record_is_refused_with_its_line`, `a_removed_record_is_refused`, `a_hand_edited_record_breaks_the_chain_on_restart` |
| The head recorded by the last checked run is still in the log, so records removed from the end are refused on the next run | `store.rs` (`check_recorded_head`), `events.head` | `dropping_the_last_record_is_refused_by_the_recorded_head`, `a_removed_last_record_is_refused_by_the_next_run`, `a_head_file_behind_the_log_is_accepted` |
| A run with `--expect-head` refuses to run unless the log's head is the recorded digest | `mod.rs` (`main_entry`), `store.rs` (`head`) | `an_expected_head_detects_a_rewritten_log` |
| Two runs cannot write one store at once: the second is refused rather than chaining records to a stale head | `store.rs` (`acquire_lock`, `events.lock`) | `a_second_handle_cannot_open_a_store_in_use` |
| A claim whose target is also an input is refused | `fit.rs` (`check_law`) | `a_target_cannot_also_be_an_input` |
| Unit and dimension exponents that overflow are refused, not wrapped or panicked, and a given value must be finite | `units.rs`, `knowledge.rs`, `fit.rs` | `exponents_that_overflow_are_refused_rather_than_wrapped`, `a_given_value_that_is_not_finite_is_refused`, `exponents_too_large_to_check_are_refused_not_wrapped` |

## 2. What the gate does not check

- **The truth of givens and observations.** A `given` or an `observe` is accepted as stated, subject only to dimensions and consistency with earlier statements. If a user states the wrong mass, the system believes it.
- **That a fitted law is the law of nature.** A law is admitted when at least three observations that measure its variables agree with it within 1%. The constant is the mean of the constants the observations imply. Three observations are the minimum, not a sufficient number: observations that all share one error still agree with a wrong law and are not detected. See [`2501-SUBSTRATE.md`](2501-SUBSTRATE.md) §7.
- **True laws whose data are noisier than 1%.** These are refused. The gate allows no noise term, so the failure is to refuse a true law, not to admit a wrong one. This is accepted; see THREAT-MODEL threat 7.
- **Completeness.** Closed-world reasoning is off. Silence is not a refutation, and a missing rule is not a proof that something is false.
- **Log integrity against a person with file access.** The chain catches an edit or a deletion in the middle of the log. The head file catches a deleted last record. It does not catch the deletion of the last records together with the head file, or a rewrite of the whole log with recomputed digests. The chain is unkeyed, so it is not a signature. Only a log head recorded outside the store, and checked with `--expect-head`, catches those cases.
- **A stale lock.** A run that is killed leaves `events.lock`, and the store then refuses to open until a person removes it. This trades availability for never chaining two runs to one head.
- **Log size.** The log grows with every admitted statement and is not bounded. The allocation budget bounds the memory of one statement, not the disk used by the log. Consolidation (S5) is the planned answer.
- **Procedure evaluation is not admission.** The top-level `run` statement invokes an admitted `.es` definition with literal arguments and prints its result. It writes no evaluation record and admits no returned model, fact, or law. Non-finite numeric results are errors. `run` does not check parameter units; observation units are checked when observations enter the substrate. Evaluation results must be explicitly recorded and reviewed before they can serve as evidence. The accompanying abstract erasure count is a syntactic proxy, not a Landauer energy measurement; its encoding and exclusions are specified in [`THERMODYNAMIC-COST.md`](THERMODYNAMIC-COST.md).

## 3. Assumptions, and how each is tested

These are things the guarantees depend on. None is proved. Each has a test that would catch a change in it, or a stated reason why no test does.

| Assumption | Where it lives | Why it matters | How it is tested |
| --- | --- | --- | --- |
| `TOLERANCE` is 1% relative | `fit.rs` | It decides what counts as agreement | A 100% disagreement (`claim_wrong_kinetic`) is refused; a 50% disagreement (`fit_kinetic_falsify`) retires an admitted law, it does not refuse a claim; an agreeing set is admitted; `kinetic_law_noisy` admits noise of 0.8% |
| `MIN_EVIDENCE` is 3 | `fit.rs` | With fewer observations one agreement can be a coincidence | `two_observations_are_not_enough_to_admit_a_law`, `too_few_observations`. Mutation: setting it to 2 fails both |
| The search space is integer exponents from -2 to 2 | `lib/fit.es` | A law outside this range is never proposed, so it can never be found | Stated limit; `no_power_law` shows the honest answer when no law is in the space |
| Unit arithmetic and the unit table | `units.rs` | An error here would admit a dimensionally wrong law | Unit parsing and dimension tests in `units.rs`; physics unit cases |
| The expression evaluator | `expr.rs`, `engine.rs` | It computes every definition | Unit tests; physics suite |
| Floating-point arithmetic (`f64`) | Rust | Rounding is far below the tolerance | Covered by the 1% tolerance |
| The `.es` solver and fitter (`lib/reason.es`, `lib/fit.es`) | `.es` | **Not trusted for soundness.** They only propose candidates. A bug there can miss an answer, but cannot admit a false one | The indexed search is checked against a full scan on random stores (`facts_for_proposes_exactly_the_facts_a_full_scan_matches`); chain and restart tests |
| The index and the in-place `append` | `engine.rs`, `knowledge.rs` | They must not change which facts are proposed or what a list holds | Equivalence test above; `set_append_in_place_matches_the_copying_path` |
| Resource limits: 5,000,000 evaluation steps per statement, call depth 64, `range` up to 100,000, derive budget up to 1000 rounds, 20,000,000 list nodes per statement | `engine.rs`, `mod.rs` | They bound time and memory per statement | Set in code. The allocation budget is tested by `a_program_that_would_exhaust_memory_is_stopped_with_a_message`, which fails with an abort when the budget is disabled. The step limit is not driven to exhaustion by any test. The S1 scale test covers the run that used to hit the old limit. The step limit, not the budget, sets the scale ceiling: 10,000 facts derive, 15,000 stop at the step limit, at the committed `HEAD` and now alike |
| The head file (`events.head`) is written only by a checked run, atomically | `store.rs` | It is the anchor for removed tail records. It is only as safe as the store directory | Tests above. A deleted head file or a deleted tail with it is not detected, and a test records that |
| SHA-256 (`sha256.rs`) | Log chain | It is written in-house, not taken from a vetted crate. It is checked against four published vectors, and an independent Python computation of the log's chain matches it |
| The Rust toolchain | Build | A bad compiler would be trusted | CI builds with 1.83 from `dtolnay/rust-toolchain`. Local checks used 1.88 and 1.85 from unofficial `@rustbin` npm packages, which are not trusted |
| The `helicity-astro` dependency | `Cargo.toml` | It is used by the Rust-only baseline binary, not by `mind` | Pinned to a commit in `Cargo.toml` and `Cargo.lock` |

## 4. The Rust surface

The kernel is the part of the system that is written in Rust. It holds the language, the builtins, the gate, and the log. The solver and the derive round are `.es`.

**Rust builtins** (`BUILTINS` in `engine.rs`): `facts`, `rules`, `match`, `apply`, `admit`, `facts_for`, `range`, `len`, `item`, `tail`, `append`, `concat`, `pow`, `observations`, `admit_law`. None of them does file, network, or process I/O. `admit`, `admit_law`, and the replay check are the only builtins that change state, and each of them goes through the gate.

**Deviation to name:** `match`, `apply`, and `admit` are Rust builtins that the `.es` solver calls. The gate needs the same matching and substitution code to check a proof, so these stay in Rust. Moving them into `.es` would make the gate depend on `.es` code that it is supposed to be checking.

## 5. Changes in this revision

- **Minimum of three observations (threat 6).** A law needs at least three observations that measure its variables. Fixtures that had two now have three: `fit_wrong_law`, `fit_contradiction`, `fit_no_law`, and the physics case `claim_wrong_kinetic`. With three observations, `fit_no_law` refuses the candidate `mass^1 * acceleration^1` with "observation a disagrees by 309.18%". Earlier, with two observations, it was `a` at 13.78% under the mean and `b` at 21.60% under the first observation's constant.
- **Allocation budget (threat 10).** Before, `set out = concat(out, out)` repeated 30 times aborted the process with an allocation failure at 1.5 GB and no message. Now it stops with an error at 338 MB peak. The budget counts list nodes built or passed by each statement; user-function arguments and builtin results are counted, and the in-place `append` counts its item. The budget was first set at 10,000,000 nodes, which stopped a legitimate 10,000-fact derive; it is now 20,000,000.
- **Recorded head (threat 9).** A checked run writes `events.head` next to the log. The next run refuses a log that no longer contains that head. Tests are in the table above.
- **Restated constants (threat 7 and rounding).** A claim that restates an admitted constant within 1% is accepted as unchanged if it also passes the gate. Before, any different constant was refused, so a rounded claim was refused as a different law. Test: `restated_constant`.
- **Fit constant (threat 7, partly).** The constant is the mean of the constants the observations imply, not the first observation's. Measured on `fit_kinetic_noisy.es` (noise up to 0.8%): before, the true law was refused at 1.61% on one observation; after, it is admitted with largest disagreement 0.81%. The admission line now ends with `largest disagreement X%`. Test: `kinetic_law_noisy`, checked by mutation.
- **Replay re-checks derivations.** Replay runs the same `verify_derivation` as admission, so a hand-edited `derived` line is refused. Tests: `a_hand_edited_record_breaks_the_chain_on_restart`, `a_forged_derivation_with_a_valid_digest_fails_its_proof`.
- **The proof check** moved from a method of the evaluator into a free function, so admission and replay share one implementation.
- **The log is chained (format v1).** Every run prints its log head, and `--expect-head` checks it before any statement runs. v0 logs are refused. Tests: `an_edited_record_is_refused_with_its_line` and `a_removed_record_is_refused` (unit, `store.rs`); `an_expected_head_detects_a_rewritten_log` (CLI). `a_v0_log_is_refused_with_a_clear_message` covers the old format.
- **Bug hunt.** Fixed: unit and dimension exponents that overflowed (a debug build panicked; a release build wrapped to wrong dimensions, for example `kg^2147483647*kg`); a given value whose scale overflowed to infinity or NaN was stored; a claim whose target was also an input was admitted as a tautology; two runs on one store could chain records to the same head and make the store refuse to load; an incomplete last line gave an unclear message. Each fix has a test in the table in section 1.
