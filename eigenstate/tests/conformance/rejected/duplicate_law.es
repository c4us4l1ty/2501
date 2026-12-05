# First Eigenstate design-space trial.
# Reference case: Helicity's 9,800 km, e=0.30 orbit, elapsed by one published period.
# Work counters remain method-specific; the evaluator records rather than conflates them.
design KeplerPeriod
law: two_body
law: two_body
a: 9800 km
e: 0.30
i: 0.55 rad
elapsed: 9654.951444789 s
candidate: universal_variables
candidate: dormand_prince54(j2=0.0,relative_tolerance=1e-12)
require: energy_drift_relative <= 1e-9
require: angular_momentum_drift_relative <= 1e-9
require: position_return_error_km <= 1e-3
end
