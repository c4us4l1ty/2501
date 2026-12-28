# Negative control for the proposed blind-discovery benchmark.
# These are noisy, positive observations; the governing equation is not an input.
# The current monomial fitter must refuse the search honestly.
mind damped_oscillator_negative

use "../../lib/fit.es"

observe train_a: time = 0.1 s, velocity = 1.384411 m/s, mass = 1 kg, position = 1.172641 m
observe train_b: time = 0.2 s, velocity = 0.923068 m/s, mass = 1 kg, position = 1.278474 m
observe train_c: time = 0.3 s, velocity = 0.565811 m/s, mass = 1 kg, position = 1.360034 m

fit position from time, velocity, mass
laws
end
