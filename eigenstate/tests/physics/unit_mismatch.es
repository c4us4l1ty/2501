# Adding a force to a mass is dimensionally meaningless. It must be refused, and
# no answer may be given for it.
mind unit_mismatch

given push = 50 N
given body_mass = 10 kg

define nonsense = push + body_mass

ask nonsense
end
