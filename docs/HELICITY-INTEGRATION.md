# Helicity integration brief: an interactive world

**Purpose:** make the Helicity interaction ambition concrete for the Eigenstate roadmap and for discussion with the Helicity developers. This is a product/architecture contract, not a claim that the current prototype or game already satisfies it.

## The ambition

Helicity should feel like a world whose elements can be meaningfully engaged with—not a static set dressed as a cockpit. “Everything is interactive” does **not** mean every pixel is clickable, every atom is simulated, or every object receives a per-frame update. It means that each player-addressable thing participates in a legible model of state, affordance, and consequence at the scale where the player encounters it.

A distant star may be represented by catalogue knowledge and a signal delay; a spacecraft by an evolving trajectory; a valve by a thermodynamic state and a control; a room by a heat network. These are different resolutions of interaction, not different standards of consequence.

## Interaction contract

An interaction should form a causal chain:

```text
player intent
  → named affordance / command
  → precondition and authority checks
  → deterministic state transition or explicit refusal
  → events, observations, and downstream effects
  → presentation (visual, instrument, audio, or other feedback)
  → replayable evidence of what changed and why
```

For every player-addressable entity or system, the design should specify:

1. **Identity and provenance:** what it is and where its state/data came from.
2. **State:** the smallest representation needed for its current simulation scale.
3. **Affordances:** the actions or queries a player can attempt, including observation and diagnosis.
4. **Preconditions:** required state, timing, reachability, permissions, resources, or knowledge.
5. **Transition rule:** what changes when an affordance succeeds; invalid requests are refused with a meaningful result rather than silently ignored.
6. **Consequences:** events or state changes elsewhere in the world, including delayed effects where physics requires them.
7. **Feedback:** how the player can perceive success, failure, uncertainty, and hidden state.
8. **Persistence and replay:** what is recorded so the same input history can reproduce the outcome.
9. **Cost/representation profile:** what is computed now, what is queried lazily, and what may be summarized at distance.

A thing may be passive in a particular context, but “passive” should be an explicit model decision—not an accidental gap between rendering and simulation.

## Scale is not an excuse for a dead world

The world can be expansive without updating every system continuously. Use the cheapest representation that preserves the consequences the player can encounter:

- event-driven transitions for sparse activity;
- analytical or closed-form evaluation for systems whose laws permit it;
- lazy queries and hierarchical summaries for distant or inactive entities;
- higher-fidelity local computation when an interaction makes omitted detail consequential;
- explicit approximation/error bounds when fidelity changes with scale.

The invariant is not “simulate everything at maximum detail.” It is “do not let a representation change erase a consequence that the interaction contract says matters.”

## Where Eigenstate might help—and where it does not yet

Eigenstate could eventually describe and compare alternatives for an interaction kernel: state representation, transition algorithm, approximation level, validation conditions, and resource profile. It could help check that a chosen variant satisfies declared physical and interaction invariants, and preserve the evidence behind the choice.

The current orbit-lab does **none** of this for general world entities. It evaluates two orbital solvers for one test case. It has no entity model, affordance system, event bus, renderer integration, or interactive-world abstraction. These must be designed with the Helicity team rather than inferred from a solver benchmark.

## Proposed integration sequence

1. **Inventory interactions:** list the player-addressable entities and systems in one existing Helicity scene; record affordances, state, feedback, and consequences. Mark which are currently visual-only or scripted-only.
2. **Choose one causal slice:** follow one player action through the actual Rust kernel, browser boundary, and rendered/instrument/audio feedback. Prefer an existing orbital operation so the slice is anchored in code.
3. **Make the contract executable:** add tests for valid actions, refused actions, state changes, conservation/domain invariants, and replay of the same input history.
4. **Measure cost without faking it:** profile the actual browser/runtime and representative integrated/mobile hardware. Keep correctness, visual response, memory, energy, and latency as distinct measurements.
5. **Use Eigenstate only at a useful seam:** express alternatives for that kernel after the Rust baseline and interface are clear. Do not make game entities depend on the pilot DSL merely to demonstrate integration.
6. **Expand by consequence:** add connected interactions and scale transitions; every new entity category must identify its affordances and what other systems its actions can affect.

## Completion checks for the interaction goal

A Helicity slice is “interactive” only when:

- the user can discover or invoke at least one meaningful affordance for each entity presented as player-addressable;
- successful and refused interactions have observable, state-consistent outcomes;
- consequential changes propagate through the relevant world systems and survive replay/save boundaries;
- any abstraction, delay, or fidelity reduction preserves the declared consequences within a stated tolerance;
- idle or distant systems do not consume continuous work without a modeled reason;
- tests and on-device measurements support the claims made about correctness and responsiveness.

These checks are intentionally stronger than “the object responds to a click.” They are also local and falsifiable: each interaction chain can be completed and tested without pretending the entire Milky Way is already simulated at maximum physical detail.
