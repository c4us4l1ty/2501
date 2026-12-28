# A small executable-model prototype for Eigenstate.
# Numeric arguments and observations use SI values; units are checked when
# observations enter the mind substrate, not inside this reasoning library.
# This is a restricted RK4 damped-oscillator model, not general discovery.
mind model

# Return the value associated with name in an observation's [name, value] pairs.
def value_in(pairs, name)
  for pair in pairs
    if item(pair, 0) == name
      return item(pair, 1)
    end
  end
  return none
end

# Find one admitted observation by its stable id.
def find_observation(records, id)
  for observed in records
    if item(observed, 0) == id
      return observed
    end
  end
  return none
end

# Simulate m*x'' + b*x' + k*x = 0 with classical fourth-order Runge–Kutta.
# The returned trajectory contains [time, position, velocity] at each step.
def simulate(m, b, k, x0, v0, dt, steps)
  let x = x0
  let v = v0
  let t = 0.0
  let trajectory = []
  for i in range(steps + 1)
    set trajectory = append(trajectory, [t, x, v])
    let k1x = v
    let k1v = (0 - b * v - k * x) / m
    let k2x = v + dt * k1v / 2
    let k2v = (0 - b * (v + dt * k1v / 2) - k * (x + dt * k1x / 2)) / m
    let k3x = v + dt * k2v / 2
    let k3v = (0 - b * (v + dt * k2v / 2) - k * (x + dt * k2x / 2)) / m
    let k4x = v + dt * k3v
    let k4v = (0 - b * (v + dt * k3v) - k * (x + dt * k3x)) / m
    set x = x + dt * (k1x + 2 * k2x + 2 * k3x + k4x) / 6
    set v = v + dt * (k1v + 2 * k2v + 2 * k3v + k4v) / 6
    set t = t + dt
  end
  return trajectory
end

# Evaluate selected admitted observations against a simulated trajectory.
# ids names the observations and indices selects their trajectory rows. The
# result is [id, predicted, observed, squared_relative_error] for each pair.
def evaluate(m, b, k, x0, v0, dt, steps, ids, indices)
  let trajectory = simulate(m, b, k, x0, v0, dt, steps)
  let records = observations(["time", "position", "mass"])
  let out = []
  for i in range(len(ids))
    let id = item(ids, i)
    let index = item(indices, i)
    let found = find_observation(records, id)
    if found == none
      set out = append(out, [id, "missing"])
    else
      let pairs = item(found, 1)
      let actual = value_in(pairs, "position")
      let point = item(trajectory, index)
      let predicted = item(point, 1)
      let difference = predicted - actual
      let error = difference * difference / (actual * actual)
      set out = append(out, [id, predicted, actual, error])
    end
  end
  return out
end

end
