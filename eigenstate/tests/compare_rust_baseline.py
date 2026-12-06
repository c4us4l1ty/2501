"""Compare the direct-Rust control with the same Eigenstate Kepler pilot case."""

import json
import math
from pathlib import Path

root = Path(__file__).resolve().parent.parent
with (root / "eigenstate-report.json").open(encoding="utf-8") as source:
    eigenstate = json.load(source)
with (root / "rust-only-baseline-report.json").open(encoding="utf-8") as source:
    baseline = json.load(source)

assert eigenstate["outcome"] == baseline["outcome"] == "all_admissible"
assert eigenstate["reference"]["revision"] == baseline["reference"]["revision"]
assert eigenstate["producer"]["rustc"] == baseline["producer"]["rustc"]
assert eigenstate["producer"]["target"] == baseline["producer"]["target"]

case = eigenstate["cases"][0]
control = baseline["cases"][0]
assert case["design"] == control["design"] == "KeplerPeriod"
assert case["input"] == control["input"]
assert case["requirements"] == control["requirements"]

by_name = {candidate["name"]: candidate for candidate in case["candidates"]}
control_by_name = {candidate["name"]: candidate for candidate in control["candidates"]}
assert by_name.keys() == control_by_name.keys()

# Compare correctness outcomes and the measured values used by the acceptance protocol.
# Method-specific counters are also compared only to the matching candidate, never to each other.
fields = (
    "admissible",
    "status",
    "converged",
    "finite",
    "newton_iterations",
    "accepted_steps",
    "rejected_steps",
)
measurements = (
    "energy_drift_relative",
    "angular_momentum_drift_relative",
    "position_return_error_km",
    "solver_disagreement_km",
    "newton_residual",
)
for name, candidate in by_name.items():
    rust_candidate = control_by_name[name]
    for field in fields:
        assert candidate[field] == rust_candidate[field], (name, field)
    assert candidate["parameters"] == rust_candidate["parameters"]
    for field in measurements:
        actual, expected = candidate[field], rust_candidate[field]
        if actual is None or expected is None:
            assert actual is expected, (name, field, actual, expected)
        else:
            assert math.isclose(actual, expected, rel_tol=1e-12, abs_tol=1e-15), (
                name,
                field,
                actual,
                expected,
            )

print(
    "Rust-only baseline matches the Eigenstate pilot's case, limits, candidate outcomes, "
    "and correctness measurements; this is parity evidence, not a performance claim."
)
