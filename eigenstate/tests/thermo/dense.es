# Same knowledge and goal as sparse.es; only the solver differs.
mind thermo_dense

use "../../lib/reason.es"
use "dense_solver.es"

fact is_a(copper,metal)
fact has_property(metal,conducts_electricity)

run run_solver()
query has_property(copper,conducts_electricity)
end
