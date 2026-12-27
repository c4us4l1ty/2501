# lib/reason.es: generic inference rules for the mind substrate.
#
# Rules are data. The Rust kernel only matches them and admits what they
# derive through the gate; no inference is hard-coded in Rust. Every head
# variable appears in its body, which the kernel checks at admission.
mind reason

rule isa_transitive is_a(X, Z) if is_a(X, Y), is_a(Y, Z)
rule inherit_property has_property(X, P) if is_a(X, Y), has_property(Y, P)
rule part_of_transitive part_of(X, Z) if part_of(X, Y), part_of(Y, Z)

end
