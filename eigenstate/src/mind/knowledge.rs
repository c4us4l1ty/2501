//! Admitted knowledge: dimensioned quantities, relational facts with their
//! origins, rules, and derived definitions that are re-evaluated from the
//! current quantities.

use std::collections::BTreeMap;

use super::expr::{self, Expr};
use super::logic::{self, Atom, Subst};
use super::units::{format_number, parse_magnitude, parse_unit_expr, Quantity};

#[derive(Clone, Debug)]
pub struct Belief {
    pub quantity: Quantity,
    pub number: f64,
    pub unit_text: String,
    pub provenance: String,
}

impl Belief {
    pub fn from_text(number: &str, unit: &str, provenance: &str) -> Result<Belief, String> {
        let magnitude = parse_magnitude(number)?;
        let unit = parse_unit_expr(unit)?;
        Ok(Belief {
            quantity: Quantity::new(magnitude * unit.scale, unit.dims),
            number: magnitude,
            unit_text: unit.text,
            provenance: provenance.to_owned(),
        })
    }

    pub fn same_value_as(&self, other: &Belief) -> bool {
        self.quantity.dims == other.quantity.dims
            && self.quantity.si.to_bits() == other.quantity.si.to_bits()
    }
}

#[derive(Clone, Debug)]
pub struct Definition {
    pub source: String,
    pub expr: Expr,
    pub provenance: String,
}

/// Why a fact is believed. A given fact cites its source; a derived fact
/// cites the rule and the premise facts that produced it.
#[derive(Clone, Debug)]
pub enum Origin {
    Given { provenance: String },
    Derived { rule: String, premises: Vec<String> },
}

#[derive(Clone, Debug)]
pub struct Fact {
    pub key: String,
    pub pred: String,
    pub args: Vec<String>,
    pub origin: Origin,
}

#[derive(Clone, Debug)]
pub struct RuleDef {
    pub name: String,
    pub source: String,
    pub head: Atom,
    pub body: Vec<Atom>,
    pub provenance: String,
}

/// One way a rule body matched the admitted facts.
pub struct Solution {
    pub subst: Subst,
    pub premises: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Knowledge {
    beliefs: BTreeMap<String, Belief>,
    definitions: BTreeMap<String, Definition>,
    facts: BTreeMap<String, Fact>,
    rules: BTreeMap<String, RuleDef>,
    arities: BTreeMap<String, usize>,
    forbidden: BTreeMap<String, String>,
}

impl Knowledge {
    pub fn contains(&self, name: &str) -> bool {
        self.beliefs.contains_key(name) || self.definitions.contains_key(name)
    }

    pub fn belief(&self, name: &str) -> Option<&Belief> {
        self.beliefs.get(name)
    }

    pub fn definition(&self, name: &str) -> Option<&Definition> {
        self.definitions.get(name)
    }

    pub fn set_belief(&mut self, name: &str, belief: Belief) {
        self.beliefs.insert(name.to_owned(), belief);
    }

    pub fn insert_definition(&mut self, name: &str, definition: Definition) {
        self.definitions.insert(name.to_owned(), definition);
    }

    pub fn value_of(&self, name: &str) -> Result<Quantity, String> {
        if let Some(belief) = self.beliefs.get(name) {
            return Ok(belief.quantity);
        }
        match self.definitions.get(name) {
            Some(definition) => expr::evaluate(&definition.expr, self),
            None => Err(format!("unknown name '{name}'")),
        }
    }

    /// Every derived quantity must still evaluate to a finite value. Used to
    /// refuse a revision that would silently break a definition.
    pub fn check_consistency(&self) -> Result<(), String> {
        for name in self.definitions.keys() {
            let value = self.value_of(name)?;
            if !value.si.is_finite() {
                return Err(format!("{name} is no longer finite"));
            }
        }
        Ok(())
    }

    /// The definition with given facts substituted, for a visible derivation.
    pub fn render(&self, expression: &Expr) -> String {
        match expression {
            Expr::Constant(value) => format_number(*value),
            Expr::Name(name) => match self.beliefs.get(name) {
                Some(belief) => format!("{} {}", format_number(belief.number), belief.unit_text),
                None => name.clone(),
            },
            Expr::Binary { op, left, right } => format!(
                "{} {} {}",
                self.render_operand(left),
                op.symbol(),
                self.render_operand(right)
            ),
            Expr::Power { base, exponent } => {
                format!("{}^{exponent}", self.render_operand(base))
            }
        }
    }

    fn render_operand(&self, expression: &Expr) -> String {
        match expression {
            Expr::Binary { .. } => format!("({})", self.render(expression)),
            _ => self.render(expression),
        }
    }

    pub fn fact(&self, key: &str) -> Option<&Fact> {
        self.facts.get(key)
    }

    pub fn arity_of(&self, pred: &str) -> Option<usize> {
        self.arities.get(pred).copied()
    }

    pub fn insert_fact(&mut self, fact: Fact) {
        self.arities.insert(fact.pred.clone(), fact.args.len());
        self.facts.insert(fact.key.clone(), fact);
    }

    /// A forbidden atom is an explicit constraint, not a fact. Its absence from
    /// the facts means nothing; its presence blocks any admission of the atom.
    pub fn is_forbidden(&self, key: &str) -> bool {
        self.forbidden.contains_key(key)
    }

    pub fn forbid(&mut self, key: &str, provenance: &str) {
        self.forbidden.insert(key.to_owned(), provenance.to_owned());
    }

    pub fn rule(&self, name: &str) -> Option<&RuleDef> {
        self.rules.get(name)
    }

    pub fn insert_rule(&mut self, rule: RuleDef) {
        for atom in std::iter::once(&rule.head).chain(rule.body.iter()) {
            self.arities.insert(atom.pred.clone(), atom.args.len());
        }
        self.rules.insert(rule.name.clone(), rule);
    }

    /// Every way the goals can be satisfied by the admitted facts, by
    /// backtracking over facts in key order. Premises are listed in goal order.
    pub fn solve(&self, goals: &[Atom]) -> Vec<Solution> {
        let mut out = Vec::new();
        self.solve_from(goals, &Subst::new(), &mut Vec::new(), &mut out);
        out
    }

    fn solve_from(
        &self,
        goals: &[Atom],
        subst: &Subst,
        premises: &mut Vec<String>,
        out: &mut Vec<Solution>,
    ) {
        let Some((goal, rest)) = goals.split_first() else {
            out.push(Solution {
                subst: subst.clone(),
                premises: premises.clone(),
            });
            return;
        };
        for fact in self.facts.values() {
            if fact.pred != goal.pred || fact.args.len() != goal.args.len() {
                continue;
            }
            if let Some(extended) = logic::match_atom(goal, &fact.args, subst) {
                premises.push(fact.key.clone());
                self.solve_from(rest, &extended, premises, out);
                premises.pop();
            }
        }
    }

    /// One forward-chaining round: every rule applied to the current facts.
    /// Returns the new facts only; the caller admits them, so a round never
    /// sees its own output.
    pub fn derive_round(&self) -> Vec<Fact> {
        let mut found: Vec<Fact> = Vec::new();
        for rule in self.rules.values() {
            for solution in self.solve(&rule.body) {
                let Some(key) = rule.head.ground_key(&solution.subst) else {
                    continue;
                };
                if self.facts.contains_key(&key) || found.iter().any(|fact| fact.key == key) {
                    continue;
                }
                let args = key_args(&key);
                found.push(Fact {
                    key,
                    pred: rule.head.pred.clone(),
                    args,
                    origin: Origin::Derived {
                        rule: rule.name.clone(),
                        premises: solution.premises,
                    },
                });
            }
        }
        found
    }

    /// The proof of a fact, indented by depth. Derived facts only cite premises
    /// that were admitted before them, so the walk always terminates.
    pub fn explain(&self, key: &str, depth: usize, out: &mut Vec<String>) {
        let indent = "  ".repeat(depth);
        match self.facts.get(key) {
            None => out.push(format!("{indent}{key}: not admitted")),
            Some(fact) => match &fact.origin {
                Origin::Given { provenance } => {
                    out.push(format!("{indent}{key}: given at {provenance}"));
                }
                Origin::Derived { rule, premises } => {
                    let at = self
                        .rules
                        .get(rule)
                        .map_or("unknown", |definition| definition.provenance.as_str());
                    out.push(format!("{indent}{key}: by rule {rule} at {at} from"));
                    for premise in premises {
                        self.explain(premise, depth + 1, out);
                    }
                }
            },
        }
    }
}

/// Recovers the argument list from a canonical key `pred(a,b)`.
pub fn key_args(key: &str) -> Vec<String> {
    match key.find('(') {
        Some(open) => key[open + 1..key.len() - 1]
            .split(',')
            .map(str::to_owned)
            .collect(),
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn given(key: &str, args: &[&str]) -> Fact {
        Fact {
            key: key.to_owned(),
            pred: key.split('(').next().unwrap_or(key).to_owned(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
            origin: Origin::Given {
                provenance: "test".to_owned(),
            },
        }
    }

    #[test]
    fn derived_values_follow_revised_facts() {
        let mut knowledge = Knowledge::default();
        knowledge.set_belief(
            "mass",
            Belief::from_text("10", "kg", "test:1").expect("mass"),
        );
        knowledge.set_belief(
            "force",
            Belief::from_text("50", "N", "test:2").expect("force"),
        );
        knowledge.insert_definition(
            "acceleration",
            Definition {
                source: "force / mass".to_owned(),
                expr: expr::parse("force / mass").expect("parses"),
                provenance: "test:3".to_owned(),
            },
        );
        let before = knowledge.value_of("acceleration").expect("value");
        assert!((before.si - 5.0).abs() < 1e-12);
        knowledge.set_belief(
            "force",
            Belief::from_text("100", "N", "test:4").expect("force"),
        );
        let after = knowledge.value_of("acceleration").expect("value");
        assert!((after.si - 10.0).abs() < 1e-12);
        assert!(knowledge.check_consistency().is_ok());
    }

    #[test]
    fn zero_mass_breaks_consistency() {
        let mut knowledge = Knowledge::default();
        knowledge.set_belief(
            "mass",
            Belief::from_text("0", "kg", "test:1").expect("mass"),
        );
        knowledge.set_belief(
            "force",
            Belief::from_text("50", "N", "test:2").expect("force"),
        );
        knowledge.insert_definition(
            "acceleration",
            Definition {
                source: "force / mass".to_owned(),
                expr: expr::parse("force / mass").expect("parses"),
                provenance: "test:3".to_owned(),
            },
        );
        assert!(knowledge.check_consistency().is_err());
    }

    #[test]
    fn rendering_substitutes_given_values() {
        let mut knowledge = Knowledge::default();
        knowledge.set_belief(
            "mass",
            Belief::from_text("10", "kg", "test:1").expect("mass"),
        );
        knowledge.set_belief(
            "force",
            Belief::from_text("50", "N", "test:2").expect("force"),
        );
        assert_eq!(
            knowledge.render(&expr::parse("force / mass").expect("parses")),
            "50 N / 10 kg"
        );
    }

    #[test]
    fn two_rules_chain_through_a_derived_fact() {
        let mut knowledge = Knowledge::default();
        knowledge.insert_fact(given("metal(iron)", &["iron"]));
        knowledge.insert_fact(given("heated(iron)", &["iron"]));
        knowledge.insert_fact(given("structural(iron)", &["iron"]));
        let expands = logic::parse_rule("r1 expands(X) if metal(X), heated(X)").expect("parses");
        let joints =
            logic::parse_rule("r2 joints(X) if expands(X), structural(X)").expect("parses");
        for rule in [expands, joints] {
            knowledge.insert_rule(RuleDef {
                name: rule.name,
                source: String::new(),
                head: rule.head,
                body: rule.body,
                provenance: "test".to_owned(),
            });
        }

        let round1 = knowledge.derive_round();
        assert_eq!(round1.len(), 1, "only expands(iron) is derivable at first");
        for fact in round1 {
            knowledge.insert_fact(fact);
        }
        let round2 = knowledge.derive_round();
        assert_eq!(round2.len(), 1);
        assert_eq!(round2[0].key, "joints(iron)");

        for fact in round2 {
            knowledge.insert_fact(fact);
        }
        let mut proof = Vec::new();
        knowledge.explain("joints(iron)", 0, &mut proof);
        assert_eq!(proof[0], "joints(iron): by rule r2 at test from");
        assert!(proof
            .iter()
            .any(|line| line.contains("expands(iron): by rule r1 at test")));
        assert!(proof
            .iter()
            .any(|line| line.contains("metal(iron): given at test")));
    }

    #[test]
    fn keys_round_trip_their_arguments() {
        assert_eq!(key_args("p(a,b)"), vec!["a", "b"]);
        assert!(key_args("p").is_empty());
    }
}
