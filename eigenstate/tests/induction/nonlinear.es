# A reserved nonlinear trajectory with small deterministic measurement noise.
# The equation and its parameters are test-author data, not discovery inputs.
mind induce_nonlinear

use "../../lib/induce.es"

observe t1: tau = 0.500000 s/s, y = 1.714774 m/m
observe t2: tau = 1.000000 s/s, y = 1.235141 m/m
observe t3: tau = 1.500000 s/s, y = 0.947680 m/m
observe t4: tau = 2.000000 s/s, y = 0.769900 m/m
observe t5: tau = 2.500000 s/s, y = 0.664502 m/m

observe h1: tau = 3.000000 s/s, y = 0.599574 m/m
observe h2: tau = 3.500000 s/s, y = 0.560395 m/m
observe h3: tau = 4.000000 s/s, y = 0.536631 m/m
observe h4: tau = 4.500000 s/s, y = 0.522218 m/m

run induce_discover("y", ["tau"], ["t1", "t2", "t3", "t4", "t5"], ["h1", "h2", "h3", "h4"], 0.02, 0.02)
end
