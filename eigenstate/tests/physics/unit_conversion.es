# Inputs in kilometres and seconds. The definition is computed in SI and
# reported in the unit asked for.
mind unit_conversion

given covered = 2 km
given duration = 4 s

define mean_speed = covered / duration

ask mean_speed : m/s
end
