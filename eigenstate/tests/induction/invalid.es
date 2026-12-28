# Invalid candidate features produce `none`; they must not abort a search.
mind induce_invalid

use "../../lib/induce.es"

run induce_eval(["exp", ["var", "tau"]], [["tau", 1000.0]])
run induce_eval(["log", ["var", "tau"]], [["tau", 0.0]])
run induce_eval(["div", ["var", "tau"], ["var", "zero"]], [["tau", 1.0], ["zero", 0.0]])
end
