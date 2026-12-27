//! Expressions over named quantities.
//!
//! An expression may contain names, dimensionless numbers, `+ - * /`,
//! parentheses, and integer powers. Literals with units are allowed only in
//! `given` and `revise`, so every unit enters the system at one checked point.

use super::knowledge::Knowledge;
use super::units::{Dims, Quantity};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    pub fn symbol(self) -> char {
        match self {
            Op::Add => '+',
            Op::Sub => '-',
            Op::Mul => '*',
            Op::Div => '/',
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Constant(f64),
    Name(String),
    Binary {
        op: Op,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Power {
        base: Box<Expr>,
        exponent: i32,
    },
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(f64),
    Identifier(String),
    Symbol(char),
}

fn tokenize(text: &str) -> Result<Vec<Token>, String> {
    let characters: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if character.is_whitespace() {
            index += 1;
        } else if character.is_ascii_digit() || character == '.' {
            let start = index;
            while index < characters.len()
                && (characters[index].is_ascii_digit() || characters[index] == '.')
            {
                index += 1;
            }
            let literal: String = characters[start..index].iter().collect();
            let value = literal
                .parse::<f64>()
                .map_err(|_| format!("malformed number '{literal}'"))?;
            tokens.push(Token::Number(value));
        } else if character.is_ascii_alphabetic() || character == '_' {
            let start = index;
            while index < characters.len()
                && (characters[index].is_ascii_alphanumeric() || characters[index] == '_')
            {
                index += 1;
            }
            tokens.push(Token::Identifier(characters[start..index].iter().collect()));
        } else if "+-*/^()".contains(character) {
            tokens.push(Token::Symbol(character));
            index += 1;
        } else {
            return Err(format!("unexpected character '{character}'"));
        }
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
}

impl Parser {
    fn take_symbol(&mut self, symbol: char) -> bool {
        if self.tokens.get(self.position) == Some(&Token::Symbol(symbol)) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn expression(&mut self) -> Result<Expr, String> {
        let mut left = self.term()?;
        loop {
            let op = if self.take_symbol('+') {
                Op::Add
            } else if self.take_symbol('-') {
                Op::Sub
            } else {
                break;
            };
            let right = self.term()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn term(&mut self) -> Result<Expr, String> {
        let mut left = self.power()?;
        loop {
            let op = if self.take_symbol('*') {
                Op::Mul
            } else if self.take_symbol('/') {
                Op::Div
            } else {
                break;
            };
            let right = self.power()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn power(&mut self) -> Result<Expr, String> {
        let base = self.atom()?;
        if !self.take_symbol('^') {
            return Ok(base);
        }
        let exponent = match self.tokens.get(self.position) {
            Some(Token::Number(value))
                if value.fract() == 0.0 && (0.0..=12.0).contains(value) =>
            {
                *value as i32
            }
            _ => return Err("an exponent must be an integer from 0 to 12".to_owned()),
        };
        self.position += 1;
        Ok(Expr::Power {
            base: Box::new(base),
            exponent,
        })
    }

    fn atom(&mut self) -> Result<Expr, String> {
        let token = self
            .tokens
            .get(self.position)
            .cloned()
            .ok_or_else(|| "unexpected end of expression".to_owned())?;
        self.position += 1;
        match token {
            Token::Number(value) => Ok(Expr::Constant(value)),
            Token::Identifier(name) => Ok(Expr::Name(name)),
            Token::Symbol('(') => {
                let inner = self.expression()?;
                if self.take_symbol(')') {
                    Ok(inner)
                } else {
                    Err("missing ')'".to_owned())
                }
            }
            Token::Symbol(symbol) => Err(format!("unexpected '{symbol}'")),
        }
    }
}

pub fn parse(text: &str) -> Result<Expr, String> {
    let tokens = tokenize(text)?;
    if tokens.is_empty() {
        return Err("missing expression".to_owned());
    }
    let mut parser = Parser {
        tokens,
        position: 0,
    };
    let expression = parser.expression()?;
    if parser.position != parser.tokens.len() {
        return Err(format!(
            "unexpected input after token {}",
            parser.position
        ));
    }
    Ok(expression)
}

/// Every name the expression refers to, in order of appearance.
pub fn names(expression: &Expr, out: &mut Vec<String>) {
    match expression {
        Expr::Constant(_) => {}
        Expr::Name(name) => out.push(name.clone()),
        Expr::Binary { left, right, .. } => {
            names(left, out);
            names(right, out);
        }
        Expr::Power { base, .. } => names(base, out),
    }
}

pub fn evaluate(expression: &Expr, knowledge: &Knowledge) -> Result<Quantity, String> {
    match expression {
        Expr::Constant(value) => Ok(Quantity::new(*value, Dims::NONE)),
        Expr::Name(name) => knowledge.value_of(name),
        Expr::Binary { op, left, right } => {
            let left = evaluate(left, knowledge)?;
            let right = evaluate(right, knowledge)?;
            match op {
                Op::Add => left.plus(right),
                Op::Sub => left.minus(right),
                Op::Mul => Ok(left.times(right)),
                Op::Div => {
                    if right.si == 0.0 {
                        Err("division by zero".to_owned())
                    } else {
                        Ok(left.over(right))
                    }
                }
            }
        }
        Expr::Power { base, exponent } => Ok(evaluate(base, knowledge)?.powi(*exponent)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mind::knowledge::{Belief, Definition};

    fn knowledge_with_mass_and_force() -> Knowledge {
        let mut knowledge = Knowledge::default();
        knowledge.set_belief(
            "mass",
            Belief::from_text("10", "kg", "test:1").expect("mass"),
        );
        knowledge.set_belief(
            "force",
            Belief::from_text("50", "N", "test:2").expect("force"),
        );
        knowledge
    }

    #[test]
    fn multiplication_binds_tighter_than_addition() {
        let knowledge = Knowledge::default();
        let expression = parse("1 + 2 * 3").expect("parses");
        let value = evaluate(&expression, &knowledge).expect("evaluates");
        assert!((value.si - 7.0).abs() < 1e-12);
    }

    #[test]
    fn parentheses_override_precedence() {
        let knowledge = Knowledge::default();
        let expression = parse("(1 + 2) * 3").expect("parses");
        let value = evaluate(&expression, &knowledge).expect("evaluates");
        assert!((value.si - 9.0).abs() < 1e-12);
    }

    #[test]
    fn force_over_mass_has_acceleration_dimensions() {
        let knowledge = knowledge_with_mass_and_force();
        let expression = parse("force / mass").expect("parses");
        let value = evaluate(&expression, &knowledge).expect("evaluates");
        assert!((value.si - 5.0).abs() < 1e-12);
        assert_eq!(value.dims, Dims([0, 1, -2]));
    }

    #[test]
    fn adding_mass_to_acceleration_is_refused() {
        let mut knowledge = knowledge_with_mass_and_force();
        knowledge.insert_definition(
            "acceleration",
            Definition {
                source: "force / mass".to_owned(),
                expr: parse("force / mass").expect("parses"),
                provenance: "test:3".to_owned(),
            },
        );
        let expression = parse("mass + acceleration").expect("parses");
        assert!(evaluate(&expression, &knowledge).is_err());
    }

    #[test]
    fn malformed_expressions_are_rejected() {
        assert!(parse("").is_err());
        assert!(parse("force /").is_err());
        assert!(parse("(force").is_err());
        assert!(parse("force force").is_err());
        assert!(parse("force^2.5").is_err());
        assert!(parse("10 kg").is_err());
    }

    #[test]
    fn names_are_collected_in_order() {
        let expression = parse("force / mass + drag").expect("parses");
        let mut found = Vec::new();
        names(&expression, &mut found);
        assert_eq!(found, vec!["force", "mass", "drag"]);
    }
}
