# Project 2501

Project 2501 explores a long-horizon vision for adaptive computational systems. The immediate engineering track is **Eigenstate**, a Rust-built programming-language experiment for describing and exploring consequential implementation choices under explicit correctness and resource constraints.

## Start here

- [Eigenstate design brief](docs/EIGENSTATE.md) — the working v0.1 thesis, boundaries, first use case, and proof plan.
- [Eigenstate completion roadmap](docs/ROADMAP.md) — staged milestones, exit gates, and a definition of v1 completion.
- [Helicity integration brief](docs/HELICITY-INTEGRATION.md) — a concrete contract for the goal that every player-addressable part of the world has meaningful interaction and consequence.
- [Syntax contract v0.1](docs/SYNTAX-v0.1.md) — the current pilot parser's exact line-oriented grammar and semantics. The first proof case is a solver comparison grounded in Helicity's existing Rust orbital kernel.
- [2501 substrate in `.es`](docs/2501-SUBSTRATE.md) — the staged plan for building Project 2501 as `.es` programs; the first stages are `eigenstate mind` (grammar in [`docs/MIND-SYNTAX-v0.md`](docs/MIND-SYNTAX-v0.md)).
- [Trusted base](docs/TRUST.md) and [threat model](docs/THREAT-MODEL.md) for `eigenstate mind` — what the gate guarantees, what it assumes, and what remains open.
- [Original project vision](Brainstrom/IDEA.md) — the broader speculative research vision; it is not a specification of an implemented system.
- [Editor support and registration status](editors/README.md) — local file associations, the `.es` collision, and the conditions for a future Linguist contribution.

## Current status

A first, deliberately narrow Rust proof-of-concept exists in [`eigenstate/`](eigenstate/): it parses a `.es` design declaration, evaluates two existing Helicity orbital solvers against declared checks, and writes a JSON evidence report. The CLI can evaluate multiple declaration files as an independent finite case matrix; each case retains both candidate outcomes, including rejection reasons. This is **not yet a general-purpose compiler or language**. No speedup is claimed; runs compare correctness and method-specific work counters only.

Run it with:

```sh
cd eigenstate
cargo test --locked
cargo run --locked -- examples/kepler_period.es
# Optional: evaluate multiple independent case files in one report
cargo run --locked -- examples/kepler_period.es examples/low_eccentricity_return.es
```

To open the interactive browser lab on port 8080:

```sh
cd eigenstate
node web/serve.mjs
```

The runner pins the Helicity source revision in `Cargo.toml`/`Cargo.lock` so the experiment is reproducible.

Comments From the author: The 2501 summarized in one phrase is **"When does a collection of information become a living thing?"**
- **Cyberbrains:** Direct interfaces between biological cognition and computational systems.
- **Cyberization:** Artificial organs, prosthetics, sensory augmentation, and eventually extensive brain-machine integration.
- **The Net:** A deeply interconnected information environment.
- **Artificial consciousness:** The possibility of genuinely autonomous non-biological minds.
- **Ghost hacking:** The terrifying implications of manipulating memory, perception, and identity.
- **The Puppet Master:** An emergent information-based life form with its own evolutionary trajectory.
