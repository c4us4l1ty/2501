# Data with no admissible power law. The dimensions of force cannot be matched by
# mass alone, and the acceleration law fails on the observations. The answer is
# "no admissible candidate", which is valid, so the run exits 0.
mind fit_no_law

use "../../lib/fit.es"

observe a: mass = 10 kg, acceleration = 5 m/s^2, force = 50 N
observe b: mass = 2 kg, acceleration = 9.8 m/s^2, force = 25 N
observe c: mass = 4 kg, acceleration = 0.25 m/s^2, force = 10 N
fit force from mass, acceleration
fit force from mass
laws
end
