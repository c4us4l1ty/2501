# A given quantity is not revised by restating it with another value. The second
# statement must be refused, and the first value must stay in force.
mind given_conflict

given body_mass = 10 kg
given body_mass = 20 kg

ask body_mass
end
