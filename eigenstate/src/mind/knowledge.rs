//! Admitted knowledge: given facts with dimensions and provenance, plus
//! derived definitions that are always re-evaluated from the current facts.

use std::collections::BTreeMap;

use super::expr::{self, Expr};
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

#[derive(Clone, Debug, Default)]
pub struct Knowledge {
    beliefs: BTreeMap<String, Belief>,
    definitions: BTreeMap<String, Definition>,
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
        knowledge.set_belief(
            "mass",
            Belief::from_text("0", "kg", "test:4").expect("mass"),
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
        assert_eq!(knowledge.render(&Expr::Constant(2.0)), "2");
    }
}
