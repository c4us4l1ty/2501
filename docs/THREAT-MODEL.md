# Threat model: `eigenstate mind`

**Scope:** `eigenstate mind` for S0 to S3. The trusted base and the assumptions are in [`TRUST.md`](TRUST.md). This page covers what can go wrong, what the system does about it, and what remains.

## What is protected

- **Admitted knowledge.** Every admitted fact, definition, observation, and law is either given by the user as a statement, or derived by a rule from admitted facts with a checked proof, or fitted to observations within tolerance. A person reading the output can tell which.
- **Refusals.** Each refused statement is recorded, with its reason, and is never replayed as knowledge.
- **Log replay.** A restart rebuilds the admitted state from the log. A log that would not admit under the same rules does not load.

## Who is considered

- **The author of a program** is trusted to write programs, but programs can contain mistakes. Mistakes must be refused, or shown, not silently admitted.
- **The solver and fitter in `.es`** are not trusted for soundness. They are code that proposes. A wrong proposal must be refused by the gate.
- **A person with write access to the store** is considered. They can edit the log and the head file. The defences below are only partial against them.
- **The network and other processes** are not in scope. The language has no builtin for them.

## Threats

| # | Threat | What happens now | Defence | Residual risk | Tested by |
| --- | --- | --- | --- | --- | --- |
| 1 | A rule or the solver proposes a false conclusion, or one with a forged proof | Refused at admission | `verify_derivation`: the rule must conclude exactly this fact, from admitted premises, in body order | Low; a false fact needs a flaw in the check itself | `a_forged_conclusion_is_refused_and_leaves_no_trace`, `premises_that_were_never_admitted_are_refused` |
| 2 | A derived fact is added by editing the log | Refused on load. An edit breaks the hash chain, and a record that passes the chain still fails `verify_derivation` on replay | Hash chain (threat 9) and replay proof check | A forged *given* line with a recomputed chain is still accepted, because a given has no proof. A full rewrite with recomputed digests is accepted too; only a head recorded outside the store catches that | `a_hand_edited_record_breaks_the_chain_on_restart`, `a_forged_derivation_with_a_valid_digest_fails_its_proof` |
| 3 | A forbidden atom is derived | Refused | `verify_derivation` checks the forbidden set | Low | `forbidden_conclusions_are_refused_and_recorded` |
| 4 | A given is contradicted by a later statement | Refused; the first value stays | `given` is not revised. `revise` is the only way to supersede it, and it is recorded | A wrong first value stays until someone revises it | `given_conflict` |
| 5 | Dimensionally wrong arithmetic or law | Refused | Unit check in `expr.rs` and `units.rs`; dimensions balance in `check_law` | Low for dimensions. Unit symbols are also reserved names, so a quantity cannot be named `m` | `unit_mismatch`, `unit_conversion`, and the fit refusals in `mind_cli` |
| 6 | A wrong law is admitted because a few observations happen to agree with it within 1% | Refused unless at least three observations measure all its variables, and all of them must agree | `MIN_EVIDENCE` (3) and the tolerance on every observation. Three observations give two independent checks | **Partly open.** Observations that share one error still agree with a wrong law, and nothing detects that. Three is a floor, not a sufficient number | `two_observations_are_not_enough_to_admit_a_law`, `too_few_observations`, `wrong_constant`. Mutation: a minimum of 2 fails the physics case and the unit test |
| 7 | A true law is refused because its observations are noisy | The constant is the mean of the implied constants, so noise within 1% is averaged. Noise beyond 1% on any observation refuses the law | Mean constant (`lib/fit.es`); the gate checks every observation against the 1% tolerance | **Accepted.** The gate has no noise term, so a true law whose observations spread beyond 1% is refused. This is the safe failure: the answer is "no admissible candidate", never a wrong law. Admitting it would mean widening the tolerance, which would weaken threat 6 for every law. The remedy is more precise measurement | `kinetic_law_noisy` (noise within the tolerance is admitted; the first-observation rule would refuse it, checked by mutation) |
| 8 | A law that was falsified is admitted again | Refused | A contradicted law is kept on record and cannot be re-admitted; the retirement is replayed | Low | `kinetic_law`, step 4 |
| 9 | Lines are deleted from the log, or a given line is edited | An edit or a deletion in the middle breaks the chain and the load is refused. A deleted last record is refused on the next run, because the head file names it | Hash chain (SHA-256, `sha256.rs`); the head file `events.head` written by each checked run; the log head printed by every run, which `--expect-head` checks before anything runs | **Partly open.** Deleting the last records together with the head file is not detected, and neither is a full rewrite with recomputed digests. Only a head kept outside the store catches those. Nothing in the program stops a person from editing the log and the head file together | `an_edited_record_is_refused_with_its_line`, `a_removed_record_is_refused`, `dropping_the_last_record_is_refused_by_the_recorded_head`, `a_removed_last_record_is_refused_by_the_next_run`, `deleting_the_log_tail_and_the_head_file_together_is_not_detected` (documents the limit), `an_expected_head_detects_a_rewritten_log` |
| 10 | A rule or definition loops, or a call uses unbounded time or memory | Stopped with an error | Derive budget (at most 1000 rounds); 5,000,000 evaluation steps per statement; call depth 64; `range` at most 100,000; 20,000,000 list nodes built or passed per statement | **Partly open.** Time and memory per statement are bounded. The log is not: it grows with every admitted statement, and the limit on it is disk space. Consolidation (S5) is the planned answer | Derive budget in `chained_derivation_is_budgeted_proved_and_survives_restart`; the allocation budget in `a_program_that_would_exhaust_memory_is_stopped_with_a_message` |
| 11 | A malformed program writes partial knowledge | Nothing is admitted | Programs are parsed before they run | Low | `malformed_programs_run_nothing` |
| 12 | A new builtin lets a program reach outside the store | Not possible in the current language | Builtins list in `engine.rs`; none does I/O. A `def` cannot shadow a builtin | A future builtin must be reviewed against this page | `definitions_are_admitted_once_and_builtins_are_protected` |
| 13 | A toolchain or dependency is compromised | Not detected | CI uses an official Rust 1.83 action and a pinned `helicity-astro` commit | Local checks use unofficial npm `@rustbin` packages, so local results are weaker than CI's | Not testable from inside the project |
| 14 | Two runs write one store at once, so records chain to a stale head and the store stops loading | Refused: the second open reports that the store is in use | `events.lock`, created exclusively and removed on drop (`store.rs`, `acquire_lock`) | A run that is killed leaves the lock, and the store then refuses to open until a person removes it | `a_second_handle_cannot_open_a_store_in_use` |
| 15 | A unit, definition, or claim exponent overflows, wrapping to the wrong dimensions or panicking | Refused | Checked arithmetic in `units.rs` and `fit.rs`; a given value must be finite (`knowledge.rs`) | Low | `exponents_that_overflow_are_refused_rather_than_wrapped`, `exponents_too_large_to_check_are_refused_not_wrapped`, `a_given_value_that_is_not_finite_is_refused` |

## What this model does not cover

- **Natural-language input.** None exists yet. When it does, a new threat model is needed for parsing free text.
- **Public benchmarks.** The S3 physics suite is an in-house test, not a benchmark, and says nothing about performance on public tasks.

## Decisions that remain, and what each would cost

1. **Where the log head is kept (threats 2 and 9).** The only defence against a full rewrite is a head recorded outside the store, for example in a commit or in a file the store's owner does not edit. This is a practice, not code, and it is the owner's choice.
2. **Shared errors among observations (threat 6).** Nothing in the gate can see that two observations share an error. Closing this needs either an uncertainty per observation, which widens the gate, or more independent measurements. Not decided.
3. **Log growth (threat 10).** Consolidation into a snapshot (S5) bounds the log. Until then the log grows with use.
