# The true shape, m v^2, with the wrong constant 1 instead of 1/2. The data are
# the same as fit_kinetic.es, so the refusal must come from the constant, not
# from a missing observation.
mind claim_wrong_kinetic

observe c1: mass = 2 kg, speed = 3 m/s, energy = 9 J
observe c2: mass = 4 kg, speed = 1.5 m/s, energy = 4.5 J

claim energy from mass^1, speed^2 constant 1
laws
end
