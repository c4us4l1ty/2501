# F = m a is admitted from three observations. A later observation falsifies it.
# The law is retired on record, and the run still exits 0: the observation is
# valid data, and the contradiction is the finding.
mind fit_contradiction

use "../../lib/fit.es"

observe a: mass = 10 kg, acceleration = 5 m/s^2, force = 50 N
observe b: mass = 2 kg, acceleration = 9.8 m/s^2, force = 19.6 N
observe d: mass = 4 kg, acceleration = 0.25 m/s^2, force = 1 N
fit force from mass, acceleration
observe c: mass = 1 kg, acceleration = 1 m/s^2, force = 3 N
laws
end
