# Sparse expression induction prototype for Project 2501.
#
# This library proposes models; it does not admit them. A model is a list of
# feature expressions and fitted coefficients. Features are generated from the
# supplied input names using a declared grammar, and all fitting and validation
# is ordinary .es code. The Rust kernel supplies only observations, arithmetic,
# math functions, list operations, and procedure evaluation.
#
# The discovery protocol is deliberately strict about leakage:
#   1. Select training records by stable id and fit on those records only.
#   2. Choose the simplest training-passing candidate, breaking ties by training
#      error and then by the deterministic feature order.
#   3. Evaluate that selected candidate on the reserved ids only after fitting
#      and selection are complete. A held-out failure is a refusal, not a reason
#      to try another model until one passes.
#
# The result is an evaluation report, not an admitted law or a promoted model.
mind induce

# Return the SI value associated with name in an observation's pairs.
def induce_value_in(pairs, name)
  for pair in pairs
    if item(pair, 0) == name
      return item(pair, 1)
    end
  end
  return none
end

# Select records in the requested id order. A missing id makes the selection
# invalid rather than silently changing the evidence set.
def induce_select(records, ids)
  let out = []
  for id in ids
    let found = none
    for record in records
      if item(record, 0) == id
        set found = record
      end
    end
    if found == none
      return none
    end
    set out = append(out, found)
  end
  return out
end

# Evaluate a feature expression. Expressions are lists:
#   ["const"], ["var", name], ["pow", expression, integer],
#   ["exp", expression], ["log", expression], ["sqrt", expression],
#   ["add", a, b], ["sub", a, b], ["mul", a, b], ["div", a, b],
#   ["neg", a].
# The induction fixtures use positive inputs and bounded exponents, so invalid
# domains are outside their declared domain rather than hidden by a default.
def induce_eval(feature, pairs)
  let tag = item(feature, 0)
  if tag == "const"
    return 1.0
  end
  if tag == "var"
    return induce_value_in(pairs, item(feature, 1))
  end
  if tag == "pow"
    let base = induce_eval(item(feature, 1), pairs)
    if is_finite(base) == false
      return none
    end
    return pow(base, item(feature, 2))
  end
  if tag == "exp"
    let inner = induce_eval(item(feature, 1), pairs)
    if is_finite(inner) == false
      return none
    end
    return exp(inner)
  end
  if tag == "log"
    let inner = induce_eval(item(feature, 1), pairs)
    if is_finite(inner) == false
      return none
    end
    return log(inner)
  end
  if tag == "sqrt"
    let inner = induce_eval(item(feature, 1), pairs)
    if is_finite(inner) == false
      return none
    end
    return sqrt(inner)
  end
  if tag == "neg"
    let inner = induce_eval(item(feature, 1), pairs)
    if is_finite(inner) == false
      return none
    end
    return 0 - inner
  end
  if tag != "add" and tag != "sub" and tag != "mul" and tag != "div"
    return none
  end
  let left = induce_eval(item(feature, 1), pairs)
  let right = induce_eval(item(feature, 2), pairs)
  if is_finite(left) == false or is_finite(right) == false
    return none
  end
  if tag == "add"
    return left + right
  end
  if tag == "sub"
    return left - right
  end
  if tag == "mul"
    return left * right
  end
  if right == 0
    return none
  end
  return left / right
end

# Evaluate all features, rejecting non-finite intermediate values.
def induce_feature_values(features, pairs)
  let out = []
  for feature in features
    let value = induce_eval(feature, pairs)
    if is_finite(value) == false
      return none
    end
    set out = append(out, value)
  end
  return out
end

# All combinations of `count` features, without permutations or duplicates.
# The start index makes the recursion deterministic and avoids repeated subsets.
def induce_subsets(features, start, count)
  if count == 0
    return [[]]
  end
  if len(features) - start < count
    return []
  end
  let out = []
  for i in range(len(features))
    if i >= start
      for suffix in induce_subsets(features, i + 1, count - 1)
        set out = append(out, concat([item(features, i)], suffix))
      end
    end
  end
  return out
end

# Expression size is the first complexity measure after the number of fitted
# coefficients. It prevents an algebraically redundant feature such as `x + z`
# from winning merely because of a tiny floating-point training-error difference.
def induce_complexity(feature)
  let tag = item(feature, 0)
  if tag == "const" or tag == "var"
    return 1
  end
  if tag == "pow" or tag == "exp" or tag == "log" or tag == "sqrt" or tag == "neg"
    return 1 + induce_complexity(item(feature, 1))
  end
  return 1 + induce_complexity(item(feature, 1)) + induce_complexity(item(feature, 2))
end

def induce_model_complexity(features)
  let total = 0
  for feature in features
    set total = total + induce_complexity(feature)
  end
  return total
end

# A generic feature grammar. The target equation and its coefficients are not
# inputs to this function. With multiple inputs it generates constants, variables,
# squares, pairwise products, and pairwise sums. With one input it also generates
# exponential and logarithmic features for nonlinear trajectory experiments.
def induce_feature_library(inputs)
  let out = [["const"]]
  for name in inputs
    set out = append(out, ["var", name])
  end
  for name in inputs
    set out = append(out, ["pow", ["var", name], 2])
  end
  for i in range(len(inputs))
    for j in range(len(inputs))
      if i < j
        let a = ["var", item(inputs, i)]
        let b = ["var", item(inputs, j)]
        set out = append(out, ["mul", a, b])
        set out = append(out, ["add", a, b])
      end
    end
  end
  if len(inputs) == 1
    let name = item(inputs, 0)
    set out = append(out, ["exp", ["var", name]])
    set out = append(out, ["exp", ["neg", ["var", name]]])
    set out = append(out, ["log", ["var", name]])
  end
  return out
end

# Build the normal equations for a linear combination of the supplied features.
# Each augmented row is [feature coefficients..., target coefficient].
def induce_augmented(records, target, features)
  let p = len(features)
  let normal = []
  for i in range(p)
    let row = []
    for j in range(p)
      set row = append(row, 0.0)
    end
    set normal = append(normal, row)
  end
  let rhs = []
  for i in range(p)
    set rhs = append(rhs, 0.0)
  end
  for observed in records
    let pairs = item(observed, 1)
    let values = induce_feature_values(features, pairs)
    let actual = induce_value_in(pairs, target)
    if values == none or is_finite(actual) == false or actual == 0
      return none
    end
    for i in range(p)
      set rhs = replace(rhs, i, item(rhs, i) + item(values, i) * actual)
      for j in range(p)
        let old = item(item(normal, i), j)
        let updated = old + item(values, i) * item(values, j)
        set normal = replace(normal, i, replace(item(normal, i), j, updated))
      end
    end
  end
  let augmented = []
  for i in range(p)
    let row = item(normal, i)
    set row = append(row, item(rhs, i))
    set augmented = append(augmented, row)
  end
  return augmented
end

# Gauss-Jordan elimination with partial pivoting. This is a numerical primitive
# written in .es, not a Rust discovery algorithm. `none` means singular or
# non-finite, so the caller can reject the candidate without aborting the search.
def induce_solve(augmented)
  let n = len(augmented)
  let matrix = augmented
  for col in range(n)
    let pivot = col
    for row in range(n)
      if row >= col
        let candidate = abs(item(item(matrix, row), col))
        let current = abs(item(item(matrix, pivot), col))
        if candidate > current
          set pivot = row
        end
      end
    end
    let pivot_value = item(item(matrix, pivot), col)
    if is_finite(pivot_value) == false
      return none
    end
    if abs(pivot_value) <= 0.000000001
      return none
    end
    if pivot != col
      let first = item(matrix, col)
      let second = item(matrix, pivot)
      set matrix = replace(matrix, col, second)
      set matrix = replace(matrix, pivot, first)
    end
    let divisor = item(item(matrix, col), col)
    for j in range(n + 1)
      if j >= col
        let old = item(item(matrix, col), j)
        set matrix = replace(matrix, col, replace(item(matrix, col), j, old / divisor))
      end
    end
    for row in range(n)
      if row != col
        let factor = item(item(matrix, row), col)
        for j in range(n + 1)
          if j >= col
            let old = item(item(matrix, row), j)
            let pivot_entry = item(item(matrix, col), j)
            let updated = old - factor * pivot_entry
            set matrix = replace(matrix, row, replace(item(matrix, row), j, updated))
          end
        end
      end
    end
  end
  let out = []
  for row in matrix
    let value = item(row, n)
    if is_finite(value) == false
      return none
    end
    set out = append(out, value)
  end
  return out
end

# Fit coefficients on training records only. At least one residual degree of
# freedom is required; a model with as many parameters as records is not accepted.
def induce_fit(records, target, features)
  if len(records) <= len(features)
    return none
  end
  let augmented = induce_augmented(records, target, features)
  if augmented == none
    return none
  end
  return induce_solve(augmented)
end

# Predict one observation from a fitted feature/coefficient model.
def induce_predict(features, coefficients, pairs)
  let out = 0.0
  for i in range(len(features))
    let value = induce_eval(item(features, i), pairs)
    let coefficient = item(coefficients, i)
    if is_finite(value) == false or is_finite(coefficient) == false
      return none
    end
    set out = out + coefficient * value
  end
  if is_finite(out) == false
    return none
  end
  return out
end

# Error diagnostics: [largest absolute relative error, RMSE, residual standard
# deviation, count]. Residual standard deviation uses n-p degrees of freedom;
# it is a diagnostic, not a calibrated uncertainty claim.
def induce_stats(records, target, features, coefficients)
  let largest = 0.0
  let sum_squared = 0.0
  let count = 0
  for observed in records
    let pairs = item(observed, 1)
    let actual = induce_value_in(pairs, target)
    let predicted = induce_predict(features, coefficients, pairs)
    if predicted == none or is_finite(actual) == false or actual == 0
      return none
    end
    let error = (predicted - actual) / actual
    if is_finite(error) == false
      return none
    end
    let magnitude = abs(error)
    if magnitude > largest
      set largest = magnitude
    end
    set sum_squared = sum_squared + error * error
    set count = count + 1
  end
  if count == 0
    return none
  end
  let rmse = sqrt(sum_squared / count)
  let residual = 0.0
  if count > len(features)
    set residual = sqrt(sum_squared / (count - len(features)))
  end
  return [largest, rmse, residual, count]
end

# Fit and select a candidate using training observations only. This procedure
# deliberately receives no held-out ids or held-out limit. Under run_isolated,
# observations() can return only the ids named by that statement.
def induce_train(target, inputs, train_ids, train_limit)
  let records = observations(append(inputs, target))
  let training = induce_select(records, train_ids)
  if training == none
    return ["no admissible candidate", "missing observation id"]
  end
  if len(training) < 4
    return ["no admissible candidate", "insufficient evidence"]
  end
  if is_finite(train_limit) == false
    return ["no admissible candidate", "non-finite error limit"]
  end
  let library = induce_feature_library(inputs)
  let best = none
  let best_single = none
  for count in [1, 2, 3]
    for features in induce_subsets(library, 0, count)
      let coefficients = induce_fit(training, target, features)
      if coefficients != none
        let stats = induce_stats(training, target, features, coefficients)
        if stats != none
          let candidate = [features, coefficients, stats]
          if count == 1
            if best_single == none
              set best_single = candidate
            else
              let old_stats = item(best_single, 2)
              if item(stats, 0) < item(old_stats, 0)
                set best_single = candidate
              end
            end
          end
          if item(stats, 0) <= train_limit and item(stats, 1) <= train_limit
            if best == none
              set best = candidate
            else
              let old = best
              let old_features = item(old, 0)
              let old_stats = item(old, 2)
              let better = count < len(old_features)
              if count == len(old_features)
                let complexity = induce_model_complexity(features)
                let old_complexity = induce_model_complexity(old_features)
                if complexity < old_complexity
                  set better = true
                end
                if complexity == old_complexity
                  if item(stats, 0) < item(old_stats, 0)
                    set better = true
                  end
                  if item(stats, 0) == item(old_stats, 0)
                    if item(stats, 1) < item(old_stats, 1)
                      set better = true
                    end
                  end
                end
              end
              if better
                set best = candidate
              end
            end
          end
        end
      end
    end
  end
  let constant_features = [["const"]]
  let constant_coefficients = induce_fit(training, target, constant_features)
  let constant_stats = none
  if constant_coefficients != none
    set constant_stats = induce_stats(training, target, constant_features, constant_coefficients)
  end
  let constant = [constant_features, constant_coefficients, constant_stats]
  if best == none
    return ["no admissible candidate", constant, best_single]
  end
  return ["accepted", best, constant, best_single]
end

# Evaluate a candidate on reserved ids after the training-only selection is
# complete. This compatibility path is logical, not capability-isolated; use
# run_isolated with induce_train and induce_promote_isolated for the enforced
# two-phase protocol.
def induce_discover(target, inputs, train_ids, held_ids, train_limit, held_limit)
  let records = observations(append(inputs, target))
  let training = induce_select(records, train_ids)
  let held = induce_select(records, held_ids)
  if training == none or held == none
    return ["no admissible candidate", "missing observation id"]
  end
  if len(training) < 4 or len(held) == 0
    return ["no admissible candidate", "insufficient evidence"]
  end
  if is_finite(train_limit) == false or is_finite(held_limit) == false
    return ["no admissible candidate", "non-finite error limit"]
  end
  let trained = induce_train(target, inputs, train_ids, train_limit)
  if item(trained, 0) != "accepted"
    return trained
  end
  let selected = item(trained, 1)
  let constant = item(trained, 2)
  let best_single = item(trained, 3)
  let held_stats = induce_stats(held, target, item(selected, 0), item(selected, 1))
  if held_stats == none
    return ["no admissible candidate", selected, constant, best_single]
  end
  if item(held_stats, 0) > held_limit or item(held_stats, 1) > held_limit
    return ["held-out refusal", selected, held_stats, constant, best_single]
  end
  return ["accepted", selected, held_stats, constant, best_single]
end

# Authorized continuation for the isolated two-phase protocol. The first
# argument is the value returned by induce_train. It re-evaluates that exact
# candidate on training and held-out records, then explicitly offers it to the
# Rust admission gate. It never refits or selects another candidate.
def induce_promote_isolated(candidate, model_id, target, inputs, train_ids, held_ids, train_limit, held_limit)
  if item(candidate, 0) != "accepted"
    return candidate
  end
  let selected = item(candidate, 1)
  let records = observations(append(inputs, target))
  let training = induce_select(records, train_ids)
  let held = induce_select(records, held_ids)
  if training == none or held == none
    return ["no admissible candidate", "missing observation id", candidate]
  end
  if len(training) < 4 or len(held) == 0
    return ["no admissible candidate", "insufficient evidence", candidate]
  end
  if is_finite(train_limit) == false or is_finite(held_limit) == false
    return ["no admissible candidate", "non-finite error limit", candidate]
  end
  let features = item(selected, 0)
  let coefficients = item(selected, 1)
  let training_stats = induce_stats(training, target, features, coefficients)
  let held_stats = induce_stats(held, target, features, coefficients)
  if training_stats == none or held_stats == none
    return ["no admissible candidate", candidate]
  end
  if item(training_stats, 0) > train_limit or item(training_stats, 1) > train_limit
    return ["training refusal", candidate, training_stats, held_stats]
  end
  if item(held_stats, 0) > held_limit or item(held_stats, 1) > held_limit
    return ["held-out refusal", candidate, training_stats, held_stats]
  end
  let admitted = admit_model(model_id, target, inputs, features, coefficients, train_ids, held_ids, train_limit, held_limit)
  return ["promotion", admitted, candidate, training_stats, held_stats]
end

# Explicit promotion wrapper. Evaluation alone never writes a model record.
# Calling this separate procedure is the authorization to offer the selected
# candidate to the kernel gate; a refusal is recorded and returned as false.
def induce_discover_admit(model_id, target, inputs, train_ids, held_ids, train_limit, held_limit)
  let report = induce_discover(target, inputs, train_ids, held_ids, train_limit, held_limit)
  if item(report, 0) == "accepted"
    let selected = item(report, 1)
    let admitted = admit_model(model_id, target, inputs, item(selected, 0), item(selected, 1), train_ids, held_ids, train_limit, held_limit)
    return ["promotion", admitted, report]
  end
  return report
end

# A small composable-kernel helper: adding two feature expressions is itself a
# feature expression, and can be supplied to the same evaluator on a later run.
def induce_compose(left, right)
  return ["add", left, right]
end

end
