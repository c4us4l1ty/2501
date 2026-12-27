# The true shape, m v^2, with the wrong constant 1 instead of 1/2. The first two
# observations are the same as fit_kinetic.es. A third is added so that three
# observations are present, which is the minimum for admitting a law. The
# refusal must therefore come from the constant, not from the count.
mind claim_wrong_kinetic

observe c1: mass = 2 kg, speed = 3 m/s, energy = 9 J
observe c2: mass = 4 kg, speed = 1.5 m/s, energy = 4.5 J
observe c3: mass = 1 kg, speed = 2 m/s, energy = 2 J

claim energy from mass^1, speed^2 constant 1
laws
end
