# lib/fit.es: hypothesis fitting for power laws (S2).
#
# A candidate law is target = constant * input_1^e_1 * ... * input_n^e_n, with
# each exponent an integer from -2 to 2. This library proposes candidates in a
# fixed order and asks the kernel gate, admit_law, to decide each one. The gate
# checks dimensions and every observation that measures the variables. A refused
# candidate is recorded as negative knowledge. Nothing here can admit a law the
# gate has not checked.
#
# The constant for each exponent vector is the mean of the constants that the
# observations imply, one per observation that measures all the variables. So
# measurement noise is averaged, not read from one observation. The gate then
# checks every observation against that constant. An observation that disagrees
# beyond the tolerance refutes the law, whichever observation it is. The result
# is "no admissible candidate" when no law fits, never a wrong law.
mind fit

# The SI value that a [variable, value] pair list gives for var.
def value_in(pairs, var)
  for pair in pairs
    if item(pair, 0) == var
      return item(pair, 1)
    end
  end
  return none
end

# The SI values of the inputs, in order, from one observation's pairs.
def input_values(pairs, inputs)
  let out = []
  for name in inputs
    set out = append(out, value_in(pairs, name))
  end
  return out
end

# The product of values[i] to the power exponents[i].
def monomial(values, exponents)
  let out = 1.0
  for i in range(len(values))
    set out = out * pow(item(values, i), item(exponents, i))
  end
  return out
end

# Every vector of n integer exponents from -2 to 2, in a fixed order.
def exponent_vectors(n)
  if n == 0
    return [[]]
  end
  let out = []
  for rest in exponent_vectors(n - 1)
    for e in range(5)
      set out = append(out, append(rest, e - 2))
    end
  end
  return out
end

# Proposes every exponent vector for target from inputs. Returns how many
# candidates the gate accepted, either newly admitted or already admitted.
def fit_laws(target, inputs)
  let vars = append(inputs, target)
  let evidence = observations(vars)
  let accepted = 0
  if len(evidence) == 0
    return 0
  end
  for exps in exponent_vectors(len(inputs))
    let total = 0.0
    for observed in evidence
      let pairs = item(observed, 1)
      set total = total + value_in(pairs, target) / monomial(input_values(pairs, inputs), exps)
    end
    let constant = total / len(evidence)
    if admit_law(target, inputs, exps, constant)
      set accepted = accepted + 1
    end
  end
  return accepted
end
end
