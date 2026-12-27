# Run as a separate process after chain.es: the derived facts and their
# proofs must come back from the log, not from re-deriving.
mind chain_restart

query has_property(X, conducts_electricity)
explain has_property(copper, conducts_electricity)
end
