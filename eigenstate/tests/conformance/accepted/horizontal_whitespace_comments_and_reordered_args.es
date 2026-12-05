  # First Eigenstate design-space trial.
  # Reference case:	Helicity's 9,800 km, e=0.30 orbit, elapsed by one published period.
  # Work counters remain method-specific; the evaluator records rather than conflates them.
  design KeplerPeriod  # fixture annotation
  law:	two_body  # fixture annotation
  a:	9800 km  # fixture annotation
  e:	0.30  # fixture annotation
  i:	0.55 rad  # fixture annotation
  elapsed:	9654.951444789 s  # fixture annotation
  candidate:	universal_variables  # fixture annotation
  candidate:	dormand_prince54(relative_tolerance = 1e-12 , j2 = 0.0)  # fixture annotation
  require:	energy_drift_relative <= 1e-9  # fixture annotation
  require:	angular_momentum_drift_relative <= 1e-9  # fixture annotation
  require:	position_return_error_km <= 1e-3  # fixture annotation
  end  # fixture annotation
