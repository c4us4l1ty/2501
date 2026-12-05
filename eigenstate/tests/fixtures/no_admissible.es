# Valid syntax, but neither solver can meet this intentionally impossible position bound.
design NoAdmissibleCandidates
law: two_body
a: 9800 km
e: 0.30
i: 0.55 rad
elapsed: 9654.951444789 s
candidate: universal_variables
candidate: dormand_prince54(j2=0.0,relative_tolerance=1e-12)
require: energy_drift_relative <= 1e-9
require: angular_momentum_drift_relative <= 1e-9
require: position_return_error_km <= 1e-12
end
