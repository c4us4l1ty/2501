# The same law as fit_kinetic.es, E = m v^2 / 2, with measurement noise of up to
# about 0.8%. Each observation is within the tolerance of the true law, but the
# first one, read alone, implies a constant of about 0.504. A fit that trusts the
# first observation refuses the true law for that reason alone.
mind fit_kinetic_noisy

use "../../lib/fit.es"

observe m1: mass = 2 kg, speed = 3 m/s, energy = 9.072 J
observe m2: mass = 4 kg, speed = 1.5 m/s, energy = 4.464 J
observe m3: mass = 1 kg, speed = 10 m/s, energy = 50.25 J
observe m4: mass = 0.5 kg, speed = 4 m/s, energy = 3.98 J

fit energy from mass, speed
laws
end
