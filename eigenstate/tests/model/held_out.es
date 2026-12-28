# Held-out observations are evaluated only after the training program has run
# on the same store. The parameters remain explicit evaluator inputs.
mind model_held_out

use "../../lib/model.es"

observe held_4: time = 4 s, position = 0.448126 m, mass = 1 kg
observe held_5: time = 5 s, position = 0.305872 m, mass = 1 kg

run evaluate(1, 3, 1, 1, 2, 0.1, 50, ["held_4", "held_5"], [40, 50])
end
