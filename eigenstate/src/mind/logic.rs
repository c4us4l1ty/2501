//! Relational terms for the mind language: atoms, variables, rule text, and
//! matching. Facts are ground atoms; rules are Horn clauses; queries are
//! conjunctions of atoms that may contain variables.

use std::collections::BTreeMap;

/// A variable is written with an uppercase first letter; a constant with a
/// lowercase letter or a digit.
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Const(String),
    Var(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Atom {
    pub pred: String,
    pub args: Vec<Arg>,
}

pub type Subst = BTreeMap<String, String>;

impl Atom {
    pub fn variables(&self, out: &mut Vec<String>) {
        for arg in &self.args {
            if let Arg::Var(name) = arg {
                if !out.contains(name) {
                    out.push(name.clone());
                }
            }
        }
    }

    pub fn is_ground(&self) -> bool {
        self.args.iter().all(|arg| matches!(arg, Arg::Const(_)))
    }

    /// The canonical key of this atom under a substitution, or `None` if some
    /// variable is unbound.
    pub fn ground_key(&self, subst: &Subst) -> Option<String> {
        let mut values = Vec::new();
        for arg in &self.args {
            match arg {
                Arg::Const(constant) => values.push(constant.clone()),
                Arg::Var(name) => values.push(subst.get(name)?.clone()),
            }
        }
        Some(key(&self.pred, &values))
    }
}

/// The canonical text of a ground atom: `pred(a,b)`, or `pred` if it has no
/// arguments. Keys identify facts in the store and in proofs.
pub fn key(pred: &str, args: &[String]) -> String {
    if args.is_empty() {
        pred.to_owned()
    } else {
        format!("{pred}({})", args.join(","))
    }
}

fn is_word(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn is_predicate(text: &str) -> bool {
    is_word(text) && text.starts_with(|c: char| c.is_ascii_lowercase())
}

fn parse_arg(raw: &str) -> Result<Arg, String> {
    if !is_word(raw) {
        return Err(format!("'{raw}' is not a valid argument"));
    }
    if raw.starts_with(|c: char| c.is_ascii_uppercase()) {
        Ok(Arg::Var(raw.to_owned()))
    } else {
        Ok(Arg::Const(raw.to_owned()))
    }
}

pub fn parse_atom(text: &str) -> Result<Atom, String> {
    let text = text.trim();
    let (pred, inner) = match text.find('(') {
        Some(open) => {
            if !text.ends_with(')') {
                return Err(format!("'{text}' is missing its closing ')'"));
            }
            (&text[..open], Some(&text[open + 1..text.len() - 1]))
        }
        None => (text, None),
    };
    let pred = pred.trim();
    if !is_predicate(pred) {
        return Err(format!(
            "'{pred}' is not a predicate name (lowercase letter first)"
        ));
    }
    let mut args = Vec::new();
    if let Some(inner) = inner {
        if inner.trim().is_empty() {
            return Err(format!("'{pred}()' has an empty argument list"));
        }
        for raw in split_top_level(inner)? {
            args.push(parse_arg(raw.trim())?);
        }
    }
    Ok(Atom {
        pred: pred.to_owned(),
        args,
    })
}

/// Splits at commas that are not inside parentheses.
pub fn split_top_level(text: &str) -> Result<Vec<&str>, String> {
    let mut parts = Vec::new();
    let mut depth: i32 = 0;
    let mut start = 0;
    for (index, character) in text.char_indices() {
        match character {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth < 0 {
                    return Err("unbalanced ')'".to_owned());
                }
            }
            ',' if depth == 0 => {
                parts.push(&text[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    if depth != 0 {
        return Err("unbalanced '('".to_owned());
    }
    parts.push(&text[start..]);
    Ok(parts)
}

/// A comma-separated conjunction of atoms, as used in rule bodies and queries.
pub fn parse_conjunction(text: &str) -> Result<Vec<Atom>, String> {
    let mut atoms = Vec::new();
    for part in split_top_level(text)? {
        if part.trim().is_empty() {
            return Err("empty atom in conjunction".to_owned());
        }
        atoms.push(parse_atom(part)?);
    }
    Ok(atoms)
}

pub struct ParsedRule {
    pub name: String,
    pub head: Atom,
    pub body: Vec<Atom>,
}

/// Parses `name head(...) if body(...), ...`.
pub fn parse_rule(text: &str) -> Result<ParsedRule, String> {
    let text = text.trim();
    let (name, remainder) = text
        .split_once(char::is_whitespace)
        .ok_or_else(|| "a rule needs a name, a head, and 'if' followed by a body".to_owned())?;
    if !is_predicate(name) {
        return Err(format!("'{name}' is not a valid rule name"));
    }
    let (head_text, body_text) = remainder
        .split_once(" if ")
        .ok_or_else(|| "expected 'if' between the rule head and its body".to_owned())?;
    Ok(ParsedRule {
        name: name.to_owned(),
        head: parse_atom(head_text)?,
        body: parse_conjunction(body_text)?,
    })
}

/// Extends `subst` so that `pattern` matches the ground `values`, or returns
/// `None` if they conflict. A variable repeated inside one atom must bind to
/// the same value everywhere.
pub fn match_atom(pattern: &Atom, values: &[String], subst: &Subst) -> Option<Subst> {
    if pattern.args.len() != values.len() {
        return None;
    }
    let mut bound = subst.clone();
    for (arg, value) in pattern.args.iter().zip(values) {
        match arg {
            Arg::Const(constant) => {
                if constant != value {
                    return None;
                }
            }
            Arg::Var(name) => match bound.get(name) {
                Some(existing) => {
                    if existing != value {
                        return None;
                    }
                }
                None => {
                    bound.insert(name.clone(), value.clone());
                }
            },
        }
    }
    Some(bound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atoms_distinguish_variables_from_constants() {
        let atom = parse_atom("heats(iron, X, 100)").expect("parses");
        assert_eq!(atom.pred, "heats");
        assert_eq!(
            atom.args,
            vec![
                Arg::Const("iron".to_owned()),
                Arg::Var("X".to_owned()),
                Arg::Const("100".to_owned()),
            ]
        );
        assert!(!atom.is_ground());
    }

    #[test]
    fn malformed_atoms_are_rejected() {
        assert!(parse_atom("Metal(iron)").is_err());
        assert!(parse_atom("metal(iron").is_err());
        assert!(parse_atom("metal()").is_err());
        assert!(parse_atom("metal(iron iron)").is_err());
    }

    #[test]
    fn conjunctions_respect_parentheses() {
        let atoms = parse_conjunction("f(a, b), g(c)").expect("parses");
        assert_eq!(atoms.len(), 2);
        assert_eq!(atoms[0].args.len(), 2);
    }

    #[test]
    fn rules_split_name_head_and_body() {
        let rule = parse_rule("r_expands expands(X) if metal(X), heated(X)").expect("parses");
        assert_eq!(rule.name, "r_expands");
        assert_eq!(rule.head.pred, "expands");
        assert_eq!(rule.body.len(), 2);
    }

    #[test]
    fn matching_binds_and_checks_repeated_variables() {
        let pattern = parse_atom("pair(X, X)").expect("parses");
        let same = vec!["a".to_owned(), "a".to_owned()];
        let different = vec!["a".to_owned(), "b".to_owned()];
        let bound = match_atom(&pattern, &same, &Subst::new()).expect("matches");
        assert_eq!(bound.get("X").map(String::as_str), Some("a"));
        assert!(match_atom(&pattern, &different, &Subst::new()).is_none());
    }

    #[test]
    fn matching_rejects_different_arity() {
        let pattern = parse_atom("pair(X)").expect("parses");
        let values = vec!["a".to_owned(), "b".to_owned()];
        assert!(match_atom(&pattern, &values, &Subst::new()).is_none());
    }

    #[test]
    fn ground_keys_are_canonical() {
        let atom = parse_atom("metal(X)").expect("parses");
        let mut subst = Subst::new();
        assert!(atom.ground_key(&subst).is_none());
        subst.insert("X".to_owned(), "iron".to_owned());
        assert_eq!(atom.ground_key(&subst).as_deref(), Some("metal(iron)"));
    }
}
