# Negative control: no generated linear feature model meets the declared gates.
# This is an honest refusal outcome, not a claim that no law exists anywhere.
mind induce_negative

use "../../lib/induce.es"

observe n1: tau = 0.500000 s/s, y = 1.000000 m/m
observe n2: tau = 1.000000 s/s, y = 5.000000 m/m
observe n3: tau = 1.500000 s/s, y = 1.000000 m/m
observe n4: tau = 2.000000 s/s, y = 5.000000 m/m
observe n5: tau = 2.500000 s/s, y = 1.000000 m/m

observe h1: tau = 3.000000 s/s, y = 1.000000 m/m
observe h2: tau = 3.500000 s/s, y = 5.000000 m/m
observe h3: tau = 4.000000 s/s, y = 1.000000 m/m
observe h4: tau = 4.500000 s/s, y = 5.000000 m/m

run induce_discover("y", ["tau"], ["n1", "n2", "n3", "n4", "n5"], ["h1", "h2", "h3", "h4"], 0.02, 0.02)
end
