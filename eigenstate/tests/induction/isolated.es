# Capability-isolated version of the noisy affine experiment. The training
# procedure can see only the ids in the first list. Its result is passed to the
# explicitly authorized continuation, which evaluates reserved trajectories and
# offers the unchanged candidate to the model gate.
mind induce_isolated

use "../../lib/induce.es"

observe a1: x = 0.200000 kg/kg, z = 1.000000 kg/kg, y = 1.661660 kg/kg
observe a2: x = 0.400000 kg/kg, z = 0.800000 kg/kg, y = 1.759120 kg/kg
observe a3: x = 0.600000 kg/kg, z = 0.600000 kg/kg, y = 1.862790 kg/kg
observe a4: x = 0.800000 kg/kg, z = 0.400000 kg/kg, y = 1.958040 kg/kg
observe a5: x = 1.000000 kg/kg, z = 0.200000 kg/kg, y = 2.061030 kg/kg
observe b1: x = 1.200000 kg/kg, z = 0.500000 kg/kg, y = 2.306535 kg/kg
observe b2: x = 1.400000 kg/kg, z = 0.700000 kg/kg, y = 2.532530 kg/kg
observe b3: x = 1.600000 kg/kg, z = 0.900000 kg/kg, y = 2.748625 kg/kg
observe b4: x = 1.800000 kg/kg, z = 1.100000 kg/kg, y = 2.971485 kg/kg

observe ah1: x = 1.100000 kg/kg, z = 0.100000 kg/kg, y = 2.110000 kg/kg
observe ah2: x = 0.100000 kg/kg, z = 1.100000 kg/kg, y = 1.610000 kg/kg
observe bh1: x = 2.000000 kg/kg, z = 0.500000 kg/kg, y = 2.950000 kg/kg
observe bh2: x = 0.500000 kg/kg, z = 1.500000 kg/kg, y = 2.050000 kg/kg

run_isolated ["a1", "a2", "a3", "a4", "a5", "b1", "b2", "b3", "b4"] induce_train("y", ["x", "z"], ["a1", "a2", "a3", "a4", "a5", "b1", "b2", "b3", "b4"], 0.02) then induce_promote_isolated("linear_multi_isolated", "y", ["x", "z"], ["a1", "a2", "a3", "a4", "a5", "b1", "b2", "b3", "b4"], ["ah1", "ah2", "bh1", "bh2"], 0.02, 0.02)
end
