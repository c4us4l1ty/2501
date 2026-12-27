# Recovers F = m a from three observations, with no law given.
mind newton_fit

use "../../lib/fit.es"

observe a: mass = 10 kg, acceleration = 5 m/s^2, force = 50 N
observe b: mass = 2 kg, acceleration = 9.8 m/s^2, force = 19.6 N
observe c: mass = 4 kg, acceleration = 0.25 m/s^2, force = 1 N
fit force from mass, acceleration
laws
end
