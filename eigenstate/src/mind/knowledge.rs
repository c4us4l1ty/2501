//! Admitted knowledge: dimensioned quantities, relational facts with their
//! origins, rules, `.es` definitions, and the derived quantities that are
//! re-evaluated from the current values.
//!
//! This module holds state and answers questions about it. It does not search
//! or derive. Inference is in `lib/reason.es`, and admission is in engine.rs.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use super::expr::{self, Expr};
use super::fit::{Law, Observation};
use super::lang::Function;
use super::logic::{Arg, Atom};
use super::model::Model;
use super::units::{format_number, parse_magnitude, parse_unit_expr, Dims, Quantity};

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
        let si = magnitude * unit.scale;
        // A huge unit exponent can overflow the scale, and zero times infinity
        // is NaN. Either would be stored and replayed, so it is refused here.
        if !si.is_finite() {
            return Err(format!("{number} {} is not a finite quantity", unit.text));
        }
        Ok(Belief {
            quantity: Quantity::new(si, unit.dims),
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
/// cites the rule and the premise facts that the gate checked.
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

#[derive(Clone, Debug, Default)]
pub struct Knowledge {
    beliefs: BTreeMap<String, Belief>,
    definitions: BTreeMap<String, Definition>,
    facts: BTreeMap<String, Fact>,
    /// Fact keys by predicate, and by (predicate, argument position, value).
    /// Facts are never removed, so the index only grows with `insert_fact`.
    by_pred: BTreeMap<String, BTreeSet<String>>,
    by_arg: BTreeMap<(String, usize, String), BTreeSet<String>>,
    rules: BTreeMap<String, RuleDef>,
    functions: BTreeMap<String, (String, Rc<Function>)>,
    arities: BTreeMap<String, usize>,
    forbidden: BTreeMap<String, String>,
    observations: BTreeMap<String, Observation>,
    laws: BTreeMap<String, Law>,
    models: BTreeMap<String, Model>,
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

    pub fn value_of(&self, name: &str) -> Result<crate::mind::units::Quantity, String> {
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

    /// Admitted facts in key order. Deterministic, so proofs are reproducible.
    pub fn facts_iter(&self) -> impl Iterator<Item = &Fact> {
        self.facts.values()
    }

    pub fn arity_of(&self, pred: &str) -> Option<usize> {
        self.arities.get(pred).copied()
    }

    pub fn insert_fact(&mut self, fact: Fact) {
        self.arities.insert(fact.pred.clone(), fact.args.len());
        self.by_pred
            .entry(fact.pred.clone())
            .or_default()
            .insert(fact.key.clone());
        for (position, arg) in fact.args.iter().enumerate() {
            self.by_arg
                .entry((fact.pred.clone(), position, arg.clone()))
                .or_default()
                .insert(fact.key.clone());
        }
        self.facts.insert(fact.key.clone(), fact);
    }

    /// The admitted facts with this predicate whose arguments include each
    /// `(position, value)` constraint, in key order. This is a superset of the
    /// facts that match a pattern with those constants: the caller still runs
    /// `match` on each one, so the index can narrow a search but never admit.
    pub fn facts_matching(&self, pred: &str, constraints: &[(usize, String)]) -> Vec<&Fact> {
        let mut smallest: Option<&BTreeSet<String>> = None;
        for (position, value) in constraints {
            let keys = match self
                .by_arg
                .get(&(pred.to_owned(), *position, value.clone()))
            {
                Some(keys) => keys,
                None => return Vec::new(),
            };
            if smallest.is_none_or(|best| keys.len() < best.len()) {
                smallest = Some(keys);
            }
        }
        let keys = match smallest.or_else(|| self.by_pred.get(pred)) {
            Some(keys) => keys,
            None => return Vec::new(),
        };
        keys.iter().filter_map(|key| self.facts.get(key)).collect()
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

    pub fn rules_iter(&self) -> impl Iterator<Item = &RuleDef> {
        self.rules.values()
    }

    pub fn insert_rule(&mut self, rule: RuleDef) {
        for atom in std::iter::once(&rule.head).chain(rule.body.iter()) {
            self.arities.insert(atom.pred.clone(), atom.args.len());
        }
        self.rules.insert(rule.name.clone(), rule);
    }

    pub fn observation(&self, id: &str) -> Option<&Observation> {
        self.observations.get(id)
    }

    pub fn insert_observation(&mut self, id: &str, observation: Observation) {
        self.observations.insert(id.to_owned(), observation);
    }

    /// Build the disposable state for an isolated training call. Only `.es`
    /// functions and the explicitly named observations are copied. In
    /// particular, facts, rules, laws, models, beliefs, and every other
    /// observation are absent from this view, so they cannot leak indirectly
    /// through a knowledge builtin.
    pub fn isolated_observation_view(&self, allowed: &BTreeSet<String>) -> Knowledge {
        Knowledge {
            functions: self.functions.clone(),
            observations: self
                .observations
                .iter()
                .filter(|(id, _)| allowed.contains(*id))
                .map(|(id, observation)| (id.clone(), observation.clone()))
                .collect(),
            ..Knowledge::default()
        }
    }

    /// Observations that measure every one of `vars`, in id order.
    pub fn observations_with(&self, vars: &[String]) -> Vec<(&str, &Observation)> {
        self.observations
            .iter()
            .filter(|(_, observation)| vars.iter().all(|var| observation.values.contains_key(var)))
            .map(|(id, observation)| (id.as_str(), observation))
            .collect()
    }

    /// The dimensions a variable has, fixed by the first observation that measures it.
    pub fn dims_of(&self, var: &str) -> Option<Dims> {
        self.observations
            .values()
            .find_map(|observation| observation.values.get(var).map(|measured| measured.dims))
    }

    pub fn law(&self, key: &str) -> Option<&Law> {
        self.laws.get(key)
    }

    pub fn insert_law(&mut self, key: &str, law: Law) {
        self.laws.insert(key.to_owned(), law);
    }

    /// All admitted laws, usable or contradicted, in key order.
    pub fn laws(&self) -> Vec<(&str, &Law)> {
        self.laws
            .iter()
            .map(|(key, law)| (key.as_str(), law))
            .collect()
    }

    /// Usable laws whose variables all lie within `vars`: the ones a new
    /// observation over `vars` could contradict.
    pub fn laws_over(&self, vars: &[String]) -> Vec<(String, Law)> {
        self.laws
            .iter()
            .filter(|(_, law)| {
                law.contradicted.is_none()
                    && law
                        .inputs
                        .iter()
                        .chain(std::iter::once(&law.target))
                        .all(|var| vars.contains(var))
            })
            .map(|(key, law)| (key.clone(), law.clone()))
            .collect()
    }

    pub fn contradict(&mut self, key: &str, observation: &str) -> Result<(), String> {
        match self.laws.get_mut(key) {
            Some(law) => {
                law.contradicted = Some(observation.to_owned());
                Ok(())
            }
            None => Err(format!("law {key} is not admitted")),
        }
    }

    pub fn model(&self, id: &str) -> Option<&Model> {
        self.models.get(id)
    }

    pub fn insert_model(&mut self, id: String, model: Model) {
        self.models.insert(id, model);
    }

    /// Admitted executable models in id order.
    pub fn models(&self) -> Vec<(&str, &Model)> {
        self.models
            .iter()
            .map(|(id, model)| (id.as_str(), model))
            .collect()
    }

    /// The `.es` definition with this name, if one has been admitted.
    pub fn function(&self, name: &str) -> Option<&Rc<Function>> {
        self.functions.get(name).map(|(_, function)| function)
    }

    pub fn function_source(&self, name: &str) -> Option<&str> {
        self.functions.get(name).map(|(source, _)| source.as_str())
    }

    pub fn insert_function(&mut self, name: &str, source: String, function: Rc<Function>) {
        self.functions.insert(name.to_owned(), (source, function));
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

/// True for a variable: a name that starts with an uppercase letter.
pub fn is_variable_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_uppercase())
}

/// The arguments of an atom as plain names, for building keys.
pub fn arg_names(atom: &Atom) -> Vec<String> {
    atom.args
        .iter()
        .map(|arg| match arg {
            Arg::Const(name) | Arg::Var(name) => name.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn variables_are_uppercase_names() {
        assert!(is_variable_name("X"));
        assert!(!is_variable_name("copper"));
        assert!(!is_variable_name("100"));
    }

    #[test]
    fn a_given_value_that_is_not_finite_is_refused() {
        // The scale overflows to infinity, and zero times infinity is NaN. Neither
        // may be stored, because replay would keep it.
        assert!(Belief::from_text("0", "km^2147483647", "test:1").is_err());
        assert!(Belief::from_text("1", "km^2147483647", "test:1").is_err());
    }
}
