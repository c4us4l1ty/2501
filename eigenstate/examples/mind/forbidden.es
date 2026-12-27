# Contradictions among rules and constraints. Each refused line is recorded.
mind forbidden

use "../../lib/reason.es"

forbid is_a(copper, insulator)        # admitted: an explicit constraint, not a fact
fact is_a(copper, metal)              # admitted
fact is_a(metal, insulator)           # admitted, but it leads to a forbidden conclusion
derive 5                              # refused: is_a(copper, insulator) is forbidden
fact is_a(copper, insulator)          # refused: forbidden
forbid is_a(copper, metal)            # refused: already admitted, so it cannot be forbidden
explain is_a(copper, metal)           # admitted: a given fact with its provenance
end
