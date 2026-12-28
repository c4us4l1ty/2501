# Executable-model validation fixture, not a blind-discovery input.
# Parameters are supplied explicitly to test the .es simulator and evaluator.
mind model_train

use "../../lib/model.es"

observe train_1: time = 1 s, position = 1.331863 m, mass = 1 kg
observe train_2: time = 2 s, position = 0.956388 m, mass = 1 kg
observe train_3: time = 3 s, position = 0.656208 m, mass = 1 kg

run evaluate(1, 3, 1, 1, 2, 0.1, 50, ["train_1", "train_2", "train_3"], [10, 20, 30])
end
