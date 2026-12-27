# Threat model: `eigenstate mind`

**Scope:** `eigenstate mind` for S0 to S3. The trusted base and the assumptions are in [`TRUST.md`](TRUST.md). This page covers what can go wrong, what the system does about it, and what remains.

## What is protected

- **Admitted knowledge.** Every admitted fact, definition, observation, and law is either given by the user as a statement, or derived by a rule from admitted facts with a checked proof, or fitted to observations within tolerance. A person reading the output can tell which.
- **Refusals.** Each refused statement is recorded, with its reason, and is never replayed as knowledge.
- **Log replay.** A restart rebuilds the admitted state from the log. A log that would not admit under the same rules does not load.

## Who is considered

- **The author of a program** is trusted to write programs, but programs can contain mistakes. Mistakes must be refused, or shown, not silently admitted.
- **The solver and fitter in `.es`** are not trusted for soundness. They are code that proposes. A wrong proposal must be refused by the gate.
- **A person with write access to the store** is considered. They can edit the log. The defences below are only partial against them.
- **The network and other processes** are not in scope. The language has no builtin for them.

## Threats

| # | Threat | What happens now | Defence | Residual risk | Tested by |
| --- | --- | --- | --- | --- | --- |
| 1 | A rule or the solver proposes a false conclusion, or one with a forged proof | Refused at admission | `verify_derivation`: the rule must conclude exactly this fact, from admitted premises, in body order | Low; a false fact needs a flaw in the check itself | `a_forged_conclusion_is_refused_and_leaves_no_trace`, `premises_that_were_never_admitted_are_refused` |
| 2 | A derived fact is added by editing the log | Refused on load, with the line number | Replay runs `verify_derivation` on each `derived` record (added in S3) | A forged *given* line is still accepted, because a given has no proof | `a_hand_edited_derivation_is_refused_on_restart` |
| 3 | A forbidden atom is derived | Refused | `verify_derivation` checks the forbidden set | Low | `forbidden_conclusions_are_refused_and_recorded` |
| 4 | A given is contradicted by a later statement | Refused; the first value stays | `given` is not revised. `revise` is the only way to supersede it, and it is recorded | A wrong first value stays until someone revises it | `given_conflict` |
| 5 | Dimensionally wrong arithmetic or law | Refused | Unit check in `expr.rs` and `units.rs`; dimensions balance in `check_law` | Low for dimensions. Unit symbols are also reserved names, so a quantity cannot be named `m` | `unit_mismatch`, `unit_conversion`, and the fit refusals in `mind_cli` |
| 6 | A wrong law is admitted because the observations happen to agree with it within 1% | Admitted as `tested` | None beyond the tolerance and the requirement that every observation of its variables agrees | **Open.** A few observations, or observations that share one error, can admit a wrong law | Not tested as an attack. The gate's behaviour on disagreement is tested by `wrong_constant` and `kinetic_law` |
| 7 | A true law is hidden because the first observation is noisy | The constant is taken from the first observation, so the true law is refused | None yet | **Open.** Recorded as a gap in [`2501-SUBSTRATE.md`](2501-SUBSTRATE.md) §7 | Not tested |
| 8 | A law that was falsified is admitted again | Refused | A contradicted law is kept on record and cannot be re-admitted; the retirement is replayed | Low | `kinetic_law`, step 4 |
| 9 | Lines are deleted from the log, or a given line is edited | Not detected | None. The log has no hash chain | **Open.** A person with file access can change what the system believes without a trace | Not tested. A hash chain is planned for the snapshot stage (S5 in the staged path) |
| 10 | A rule or definition loops, or a call uses unbounded time | Stopped | Derive budget (at most 1000 rounds); 5,000,000 evaluation steps per call; call depth 64; `range` at most 100,000 | Time per call is bounded, but memory is not, and the log grows without limit | Derive budget tested in `chained_derivation_is_budgeted_proved_and_survives_restart` |
| 11 | A malformed program writes partial knowledge | Nothing is admitted | Programs are parsed before they run | Low | `malformed_programs_run_nothing` |
| 12 | A new builtin lets a program reach outside the store | Not possible in the current language | Builtins list in `engine.rs`; none does I/O. A `def` cannot shadow a builtin | A future builtin must be reviewed against this page | `definitions_are_admitted_once_and_builtins_are_protected` |
| 13 | A toolchain or dependency is compromised | Not detected | CI uses an official Rust 1.83 action and a pinned `helicity-astro` commit | Local checks use unofficial npm `@rustbin` packages, so local results are weaker than CI's | Not testable from inside the project |

## What this model does not cover

- **Natural-language input.** None exists yet. When it does, a new threat model is needed for parsing free text.
- **Public benchmarks.** The S3 physics suite is an in-house test, not a benchmark, and says nothing about performance on public tasks.

## Next steps that would close open items

1. Hash-chain the log (threat 9). This belongs with the snapshot stage.
2. Fit the constant from all the evidence, not from the first observation, or use a robust estimate (threats 6 and 7). This changes the fit output, so it needs its own decision.
