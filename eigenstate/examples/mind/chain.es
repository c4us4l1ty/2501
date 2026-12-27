# A conclusion no single statement contains: has_property(copper, conducts_electricity)
# needs two library rules, one of which feeds the other across rounds.
mind chain

use "../../lib/reason.es"

fact is_a(copper, metal)
fact is_a(metal, conductor)
fact has_property(conductor, conducts_electricity)

derive 1                # round budget of one: reported as budget exhausted
derive 5                # continue to saturation
query has_property(copper, P)
explain has_property(copper, conducts_electricity)
end
