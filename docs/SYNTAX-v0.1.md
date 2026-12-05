# Eigenstate syntax and semantics v0.1

**Status:** normative for the current orbit-lab parser only · **Not a promise of final language design**

This is the first stable contract for the deliberately small `eigenstate/examples/kepler_period.es` subset. Its purpose is to make the prototype exact and testable, not to freeze all future Eigenstate syntax. It specifies what the current parser accepts and what the evaluator means by it.

## Source form

A design file is UTF-8 text, one declaration per line. Blank lines are ignored. `#` starts a line comment; strings and inline comments inside values are not supported. The file begins with one design identifier and ends with `end`. Non-comment content after `end` is an error.

### EBNF

```ebnf
file          = { blank | comment }, header,
                { blank | comment | declaration }, terminator,
                { blank | comment } ;
header        = hspace, "design", whitespace, identifier, hspace, [comment], newline ;
declaration   = hspace, (law | input | candidate | requirement), hspace,
                [comment], newline ;
terminator    = hspace, "end", hspace, [comment], newline ;
law           = "law", hspace, ":", whitespace, "two_body" ;
input         = axis | eccentricity | inclination | elapsed ;
axis          = "a", hspace, ":", whitespace, number, whitespace, "km" ;
eccentricity  = "e", hspace, ":", whitespace, number ;
inclination   = "i", hspace, ":", whitespace, number, whitespace, "rad" ;
elapsed       = "elapsed", hspace, ":", whitespace, number, whitespace, "s" ;
candidate     = "candidate", hspace, ":", whitespace, (universal | dopri54) ;
universal     = "universal_variables" ;
dopri54       = "dormand_prince54(", hspace,
                (j2_arg, hspace, ",", hspace, tolerance_arg
                | tolerance_arg, hspace, ",", hspace, j2_arg), hspace, ")" ;
j2_arg        = "j2", hspace, "=", hspace, number ;
tolerance_arg = "relative_tolerance", hspace, "=", hspace, number ;
requirement   = "require", hspace, ":", whitespace, metric, hspace,
                "<=", hspace, number ;
metric        = "energy_drift_relative"
              | "angular_momentum_drift_relative"
              | "position_return_error_km" ;
identifier    = (ASCII letter | "_"), { ASCII letter | digit | "_" } ;
number        = a token accepted by Rust's `f64` parser ;
whitespace    = one or more ASCII spaces or tabs ;
hspace        = zero or more ASCII spaces or tabs ;
newline       = line ending or end of file ;
blank         = hspace, newline ;
comment       = hspace, "#", { any character except newline }, newline ;
```

The grammar is line-oriented: each declaration must occupy one line. Only ASCII spaces and tabs are horizontal separators; Unicode whitespace is not a substitute. The parser trims horizontal whitespace around keys, values, identifiers, and candidate arguments; comments begin at the first `#` on a line. It does not accept semicolons, blocks, imports, expressions, strings, or multiline declarations. Unknown declarations are errors. Domain and missing-declaration diagnostics identify the source line, using the end-of-file line for omissions.

## Static and domain rules

A syntactically valid file is accepted as a `Design` only if all of these conditions hold:

1. The design name is an ASCII identifier.
2. Exactly one `law: two_body` is declared.
3. `a` is finite and positive, in kilometres.
4. `e` is finite and satisfies `0 <= e < 1` (elliptic orbits only in this pilot).
5. `i` is finite and satisfies `0 <= i <= π`, in radians.
6. `elapsed` is finite and positive, in seconds.
7. There is exactly one `universal_variables` candidate and exactly one `dormand_prince54` candidate.
8. The numerical candidate has exactly one `j2` and one `relative_tolerance` argument. `j2` must equal zero because both candidates are declared to implement the same two-body law; the tolerance must be finite and positive.
9. Each of the three requirements appears exactly once and has a finite positive bound.
10. Repeated input fields, repeated laws, repeated requirements, duplicate exact candidates, missing fields, malformed units, and content after `end` are errors.

The pilot fixes the central body to Earth (`mu::EARTH`, with Earth's equatorial radius for the numerical adapter). That binding is part of this pilot's semantics, not a general property of `two_body` in a future language.

## Declaration roles and evaluation order

- `design` names one case; it does not imply a physical assumption.
- `law` selects the model implemented by the adapters. Here `two_body` is a modeling assumption, not something the evaluator proves about reality.
- `candidate` selects a fixed Rust adapter and its configuration. The two required candidates run in declaration order; neither is treated as ground truth.
- Each `require` is a hard, conjunctive acceptance bound applied to every candidate's computed output. A violation rejects that candidate but does not remove its evidence row.
- Solver outputs, invariants, and native work counters are run observations. They are tests/evidence, not formal proofs or independent experimental measurements.

Version 0 has no syntax for external assumptions, empirical observations, probabilistic uncertainty, or optimization objectives. In particular, the pilot does not optimize or rank candidates; it reports measurements and applies only the declared hard requirements.

## Evaluation semantics

Both candidates receive the same initial state constructed from the declared `a`, `e`, and `i`, with `raan`, `argp`, and true anomaly set to zero. The semi-latus rectum is computed as `p = a * (1 - e*e)`. The evaluator calls the pinned Helicity implementations:

- `helicity_astro::propagate(state, elapsed, mu::EARTH)`;
- `helicity_astro::integrate::integrate_j2(state, elapsed, mu::EARTH, 0.0, radius::EARTH, relative_tolerance)`.

A candidate is admissible when it converges, produces a finite state, and satisfies all three declared bounds:

- relative change in specific orbital energy;
- relative change in angular-momentum magnitude;
- distance from final position to initial position, in kilometres.

If the numerical integrator cannot make progress, its candidate is recorded as failed; it does not erase another candidate's result. Solver disagreement is reported as an observation but is not itself an acceptance condition in v0.1.

Newton iteration count/residual and Dormand–Prince accepted/rejected steps are reported in their native units. They are not compared, ranked, or converted to a common cost without a separately justified model or target-specific measurement.

## Evidence report

The CLI accepts one or more `.es` file paths. Each file is parsed and evaluated as an independent case; if any input file is malformed or unreadable, the invocation fails rather than silently emitting a partial matrix. The runner writes `eigenstate-report.json` with schema `eigenstate-orbit-report-v1` and a `cases` array. Each case records its input path, design name, FNV-1a 64-bit fingerprint of the exact source text, law, body, inputs, limits, and every candidate outcome. Candidate rows have an explicit `admissible` or `rejected` status, a list of rejection reasons, numerical metrics, and method-specific counters. Failed integrations remain in the report with unavailable numeric metrics represented as JSON `null`; they do not erase other candidates' evidence. The report-level producer object records the package name/version, compiler version, and compile target; the pinned Helicity revision is recorded once at report level. Each candidate records the Rust adapter path and its explicit parameters (including `j2` and `relative_tolerance`). The build script captures `rustc --version` and Cargo's target triple when compiling the evaluator. The FNV fingerprint is an identity aid, **not** a cryptographic authenticity guarantee.

Outcome semantics are explicit: candidate `admissible` means every hard bound passed; `rejected` means the adapter completed but one or more bounds failed; `failed` means the adapter did not converge or produce finite results. An evaluated case is `all_admissible` if all its candidates pass, `partial` if at least one passes and at least one does not, `no_admissible_candidate` if none pass and none had an execution failure, or `execution_failed` if no candidate passes and at least one execution failed. At report level, precedence is: `all_admissible` only when every case passes; `failed` for any unreadable input; `execution_failed` for a failed candidate; then `unsupported`, `refused`, or `malformed_input` when those input issues occur (in that order); otherwise `no_admissible_candidate` if every evaluated candidate fails constraints, or `partial`. Malformed, refused, unsupported, and unreadable inputs are retained as case records with a diagnostic and no candidate rows; readable inputs also carry their source fingerprint. The CLI evaluates all supplied files and records every input result before returning nonzero when the aggregate is not `all_admissible`, so one invalid file does not erase sibling evidence.

The report records correctness evidence for this one evaluator run. It does not prove physical correctness, cross-platform bitwise reproducibility, hardware performance, language soundness, or that the objective/limits capture user intent.

## Deliberate exclusions

This version has no general type inference, arbitrary unit algebra, coordinate-frame types, free-form objective system, Pareto optimizer, target profile, source-to-source generation, shader backend, network access, arbitrary code execution, or self-modification. Add a construct only when a real use case needs it and conformance tests can specify its behavior.
