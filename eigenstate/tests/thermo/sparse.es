# Same knowledge and goal as dense.es; only the solver differs.
mind thermo_sparse

use "../../lib/reason.es"
use "sparse_solver.es"

fact is_a(copper,metal)
fact has_property(metal,conducts_electricity)

run run_solver()
query has_property(copper,conducts_electricity)
end
