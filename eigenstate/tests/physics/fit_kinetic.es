# Recovers E = m v^2 / 2 from four observations, with no law given. Each
# observation is measured in SI units and is positive.
mind fit_kinetic

use "../../lib/fit.es"

observe k1: mass = 2 kg, speed = 3 m/s, energy = 9 J
observe k2: mass = 4 kg, speed = 1.5 m/s, energy = 4.5 J
observe k3: mass = 1 kg, speed = 10 m/s, energy = 50 J
observe k4: mass = 0.5 kg, speed = 4 m/s, energy = 4 J

fit energy from mass, speed
laws
end
