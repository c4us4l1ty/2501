# Force here is m a + 1 N, which no product of integer powers of mass and
# acceleration fits. "No admissible candidate" is the correct answer.
mind fit_no_power_law

use "../../lib/fit.es"

observe n1: mass = 1 kg, acceleration = 1 m/s^2, force = 2 N
observe n2: mass = 2 kg, acceleration = 1 m/s^2, force = 3 N
observe n3: mass = 1 kg, acceleration = 2 m/s^2, force = 3 N

fit force from mass, acceleration
end
