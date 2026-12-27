# Three stated claims about the same data. The first has the wrong constant,
# the second has the wrong dimensions, and the third is the true law. The gate
# refuses the first two, so the run exits 1.
mind fit_wrong_law

observe a: mass = 10 kg, acceleration = 5 m/s^2, force = 50 N
observe b: mass = 2 kg, acceleration = 9.8 m/s^2, force = 19.6 N
observe c: mass = 4 kg, acceleration = 0.25 m/s^2, force = 1 N
claim force from mass^1, acceleration^1 constant 2
claim force from mass^1, acceleration^-1 constant 1
claim force from mass^1, acceleration^1 constant 1
laws
end
