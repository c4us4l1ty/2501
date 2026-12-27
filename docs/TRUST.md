# Trusted base of `eigenstate mind`

**Scope:** `eigenstate mind` as built for S0 to S3 (givens, definitions, rules, observations, laws, and the physics task suite). The threats and their residual risks are in [`THREAT-MODEL.md`](THREAT-MODEL.md). This page says what the system relies on, and what is only tested.

## 1. The guarantees, and the code that gives them

Only Rust code can admit a fact, a law, or a definition. The `.es` library proposes; the Rust gate decides.

| Guarantee | Enforced by | Evidence |
| --- | --- | --- |
| A derived fact is concluded by a named rule from premises that are already admitted, in body order | `verify_derivation` in `engine.rs`, called at admission and, since S3, at log replay (`store.rs`) | `a_valid_proof_is_admitted`, `a_forged_conclusion_is_refused_and_leaves_no_trace`, `a_hand_edited_record_breaks_the_chain_on_restart`, `a_forged_derivation_with_a_valid_digest_fails_its_proof` |
| A forbidden atom is never derived | `verify_derivation` and replay | `forbidden_conclusions_are_refused_and_recorded` |
| A given is not revised by restating it | `mod.rs`, the `given` arm | `given_conflict` physics case |
| Every quantity, definition, observation, and law is dimension-checked | `units.rs`, `expr.rs`, `fit.rs` (`check_law`) | `unit_mismatch` and `unit_conversion` physics cases; fit refusals in `mind_cli` |
| A law is admitted only if its constant is positive and finite, its dimensions balance, and every observation that measures all its variables agrees within `TOLERANCE` (1%) | `fit.rs` (`check_law`), `engine.rs` (`admit_law`) | `wrong_constant`, `kinetic_law`, `no_power_law` physics cases |
| A law falsified by an observation is retired, and stays retired across restarts | `knowledge.rs` (`contradict`), replay | `kinetic_law` physics case, steps 3 and 4 |
| The log replays to the same admitted state, or the load fails | `store.rs` | `admitted_facts_survive_restarts_and_contradictions_are_refused`, `chained_derivation_is_budgeted_proved_and_survives_restart` |
| Each record is chained to the one before it, so an edit or a deletion in the middle is refused on load | `store.rs` (`read_records`, `chain_digest`), `sha256.rs` | `an_edited_record_is_refused_with_its_line`, `a_removed_record_is_refused`, `a_hand_edited_record_breaks_the_chain_on_restart` |
| A run with `--expect-head` refuses to run unless the log's head is the recorded digest | `mod.rs` (`main_entry`), `store.rs` (`head`) | `an_expected_head_detects_a_rewritten_log` |

## 2. What the gate does not check

- **The truth of givens and observations.** A `given` or an `observe` is accepted as stated, subject only to dimensions and consistency with earlier statements. If a user states the wrong mass, the system believes it.
- **That a fitted law is the law of nature.** A law is admitted when the observations that measure its variables agree with it within 1%. Few observations, or observations that all share one error, can admit a wrong law. The constant is the mean of the constants the observations imply, so noise within the tolerance is averaged. A true law whose observations spread beyond 1% is still refused. See [`2501-SUBSTRATE.md`](2501-SUBSTRATE.md) §7.
- **Completeness.** Closed-world reasoning is off. Silence is not a refutation, and a missing rule is not a proof that something is false.
- **Log integrity against a person with file access.** The chain catches an edit or a deletion in the middle of the log. It does not catch a deleted last line, or a rewrite of the whole log with recomputed digests. The chain is unkeyed, so it is not a signature. Only a log head recorded outside the store, and checked with `--expect-head`, catches those cases.

## 3. Assumptions, and how each is tested

These are things the guarantees depend on. None is proved. Each has a test that would catch a change in it, or a stated reason why no test does.

| Assumption | Where it lives | Why it matters | How it is tested |
| --- | --- | --- | --- |
| `TOLERANCE` is 1% relative | `fit.rs` | It decides what counts as agreement | A 100% disagreement (`claim_wrong_kinetic`) is refused; a 50% disagreement (`fit_kinetic_falsify`) retires an admitted law, it does not refuse a claim; an agreeing set is admitted; `kinetic_law_noisy` admits noise of 0.8% |
| The search space is integer exponents from -2 to 2 | `lib/fit.es` | A law outside this range is never proposed, so it can never be found | Stated limit; `no_power_law` shows the honest answer when no law is in the space |
| Unit arithmetic and the unit table | `units.rs` | An error here would admit a dimensionally wrong law | Unit parsing and dimension tests in `units.rs`; physics unit cases |
| The expression evaluator | `expr.rs`, `engine.rs` | It computes every definition | Unit tests; physics suite |
| Floating-point arithmetic (`f64`) | Rust | Rounding is far below the tolerance | Covered by the 1% tolerance |
| The `.es` solver and fitter (`lib/reason.es`, `lib/fit.es`) | `.es` | **Not trusted for soundness.** They only propose candidates. A bug there can miss an answer, but cannot admit a false one | The indexed search is checked against a full scan on random stores (`facts_for_proposes_exactly_the_facts_a_full_scan_matches`); chain and restart tests |
| The index and the in-place `append` | `engine.rs`, `knowledge.rs` | They must not change which facts are proposed or what a list holds | Equivalence test above; `set_append_in_place_matches_the_copying_path` |
| Resource limits: 5,000,000 evaluation steps per call, call depth 64, `range` up to 100,000, derive budget up to 1000 rounds | `engine.rs`, `mod.rs` | They bound time per call | The limits are set in code. No test drives the step limit to exhaustion; the S1 scale test covers the run that used to hit it |
| SHA-256 (`sha256.rs`) | Log chain | It is written in-house, not taken from a vetted crate. It is checked against four published vectors, and an independent Python computation of the log's chain matches it |
| The Rust toolchain | Build | A bad compiler would be trusted | CI builds with 1.83 from `dtolnay/rust-toolchain`. Local checks used 1.88 and 1.85 from unofficial `@rustbin` npm packages, which are not trusted |
| The `helicity-astro` dependency | `Cargo.toml` | It is part of the same build | Pinned to a commit in `Cargo.toml` and `Cargo.lock` |

## 4. The Rust surface

The kernel is the part of the system that is written in Rust. It holds the language, the builtins, the gate, and the log. The solver and the derive round are `.es`.

**Rust builtins** (`BUILTINS` in `engine.rs`): `facts`, `rules`, `match`, `apply`, `admit`, `facts_for`, `range`, `len`, `item`, `tail`, `append`, `concat`, `pow`, `observations`, `admit_law`. None of them does file, network, or process I/O. `admit`, `admit_law`, and the replay check are the only builtins that change state, and each of them goes through the gate.

**Deviation to name:** `match`, `apply`, and `admit` are Rust builtins that the `.es` solver calls. The gate needs the same matching and substitution code to check a proof, so these stay in Rust. Moving them into `.es` would make the gate depend on `.es` code that it is supposed to be checking.

## 5. Changes in this revision

- Replay now re-checks each `derived` record with the same `verify_derivation` used at admission. Before this, a hand-edited `derived` line loaded without a proof check. This is covered by `a_hand_edited_record_breaks_the_chain_on_restart`, `a_forged_derivation_with_a_valid_digest_fails_its_proof`.
- The proof check moved from a method of the evaluator into a free function, so admission and replay share one implementation.
- The log is chained (format v1). Every run prints its log head, and `--expect-head` checks it before any statement runs. v0 logs are refused. Tests: `an_edited_record_is_refused_with_its_line` and `a_removed_record_is_refused` (unit, `store.rs`); `an_expected_head_detects_a_rewritten_log` (CLI). `a_v0_log_is_refused_with_a_clear_message` covers the old format.
- The fit's constant is the mean of the constants the observations imply, not the first observation's. Measured on `fit_kinetic_noisy.es` (noise up to 0.8%): before, the true law was refused at 1.61% on one observation; after, it is admitted with largest disagreement 0.81%. The output of `fit` changed for admitted laws: the evidence line now ends with `largest disagreement X%`. Test: `kinetic_law_noisy`, checked by mutation.
