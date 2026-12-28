//! The kernel side of the reasoning language.
//!
//! Rust provides three things: the evaluator that runs `.es` definitions, the
//! builtins that expose admitted state (facts, rules, matching, substitution,
//! list helpers), and the admission gate that every derived fact must pass.
//! The solver and the derivation rounds are `.es` code in `lib/reason.es`.
//!
//! The gate verifies each proof itself. A library can waste rounds, and it can
//! propose a wrong fact, but a fact is admitted only if an admitted rule, with
//! the admitted premises, concludes exactly that fact.

use std::collections::{BTreeMap, BTreeSet};

use super::fit::{check_law, describe_claim, law_key, Law, TOLERANCE};
use super::knowledge::{arg_names, is_variable_name, Fact, Knowledge, Origin, RuleDef};
use super::lang::{BinOp, Expr, Function, Stmt, Value};
use super::logic::{self, Arg, Atom, Subst};
use super::model::{self, Model};
use super::store::Store;
use super::units::format_number;

/// The names that library code may call without defining them.
pub const BUILTINS: [&str; 24] = [
    "facts",
    "rules",
    "match",
    "apply",
    "admit",
    "range",
    "len",
    "item",
    "tail",
    "append",
    "concat",
    "pow",
    "observations",
    "admit_law",
    "facts_for",
    "abs",
    "sqrt",
    "exp",
    "log",
    "is_finite",
    "replace",
    "min",
    "max",
    "admit_model",
];

/// Builtins available while a procedure is running with an isolated
/// observation view. Everything else that can expose knowledge or mutate the
/// store is deliberately unavailable in this phase.
const ISOLATED_BUILTINS: [&str; 16] = [
    "range",
    "len",
    "item",
    "tail",
    "append",
    "concat",
    "pow",
    "abs",
    "sqrt",
    "exp",
    "log",
    "is_finite",
    "replace",
    "min",
    "max",
    "observations",
];

/// Ceiling on evaluation steps for one call from a statement. A runaway
/// definition stops here as an error rather than hanging the run.
const FUEL: u64 = 5_000_000;
/// Ceiling on the values one statement may build or pass, counted in nodes
/// (every list and every atom is one node). It is a node count, not bytes,
/// and it bounds memory as well as time. Without it, a loop such as
/// `set out = concat(out, out)` doubled the list every step and aborted the
/// process with an allocation failure.
const ALLOCATION_BUDGET: u64 = 20_000_000;
const MAX_DEPTH: usize = 64;
const MAX_RANGE: i64 = 100_000;

/// Abstract erasure accounting for evaluator binding overwrites.
///
/// This is a conservative software model, not a measurement of entropy or
/// heat. The encoding is documented in `value_bits`; callers must not interpret
/// the resulting count as a physical Landauer energy measurement.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ErasureCost {
    pub events: u64,
    pub bits: u64,
}

/// The number of nodes in a value: each list and each atom counts one.
fn node_count(value: &Value) -> u64 {
    let mut count = 0_u64;
    let mut pending = vec![value];
    while let Some(next) = pending.pop() {
        count += 1;
        if let Value::List(items) = next {
            pending.extend(items.iter());
        }
    }
    count
}

/// Bits in the abstract encoding used by the erasure counter:
/// a 64-bit length/tag for symbols and lists, 64 bits for integers and
/// binary64 numbers, one bit for booleans, and zero for `none`. List and
/// symbol payloads are included recursively. This is an accounting convention,
/// not a claim that every value has that much physical entropy.
fn value_bits(value: &Value) -> u64 {
    match value {
        Value::Sym(text) => (text.len() as u64).saturating_mul(8).saturating_add(64),
        Value::Int(_) | Value::Num(_) => 64,
        Value::Bool(_) => 1,
        Value::None => 0,
        Value::List(items) => items
            .iter()
            .fold(64_u64, |total, item| total.saturating_add(value_bits(item))),
    }
}

impl ErasureCost {
    fn erase(&mut self, value: &Value) {
        self.events = self.events.saturating_add(1);
        self.bits = self.bits.saturating_add(value_bits(value));
    }
}

/// Records a refused statement or candidate and reports it.
pub fn refuse(store: &Store, provenance: &str, raw: &str, reason: &str) -> Result<bool, String> {
    store.append(&["refused", provenance, raw, reason])?;
    println!("refused: {provenance}: {reason}");
    Ok(true)
}

enum Flow {
    Normal,
    Return(Value),
}

/// One call from a statement. It borrows the knowledge for the call, so the
/// state is changed only through the gate.
pub struct Machine<'a> {
    knowledge: &'a mut Knowledge,
    store: &'a Store,
    provenance: String,
    raw: String,
    refused_keys: BTreeSet<String>,
    refusals: usize,
    fuel: u64,
    allocated: u64,
    depth: usize,
    erasure: ErasureCost,
    /// `None` is the ordinary unrestricted machine. `Some` is the exact set of
    /// observation ids visible to an isolated training procedure.
    observation_ids: Option<BTreeSet<String>>,
}

impl<'a> Machine<'a> {
    pub fn new(
        knowledge: &'a mut Knowledge,
        store: &'a Store,
        provenance: &str,
        raw: &str,
    ) -> Machine<'a> {
        Machine {
            knowledge,
            store,
            provenance: provenance.to_owned(),
            raw: raw.to_owned(),
            refused_keys: BTreeSet::new(),
            refusals: 0,
            fuel: FUEL,
            allocated: 0,
            depth: 0,
            erasure: ErasureCost::default(),
            observation_ids: None,
        }
    }

    /// Construct a training-phase machine. Only the supplied observation ids
    /// can be returned by `observations`; knowledge-exposing and state-changing
    /// builtins are rejected by `builtin`.
    pub fn new_isolated(
        knowledge: &'a mut Knowledge,
        store: &'a Store,
        provenance: &str,
        raw: &str,
        observation_ids: BTreeSet<String>,
    ) -> Machine<'a> {
        let mut machine = Machine::new(knowledge, store, provenance, raw);
        machine.observation_ids = Some(observation_ids);
        machine
    }

    /// Continue a two-phase statement without resetting its per-statement
    /// fuel, allocation, or erasure accounting.
    pub fn new_continuation(
        knowledge: &'a mut Knowledge,
        store: &'a Store,
        provenance: &str,
        raw: &str,
        fuel: u64,
        allocated: u64,
        erasure: ErasureCost,
    ) -> Machine<'a> {
        let mut machine = Machine::new(knowledge, store, provenance, raw);
        machine.fuel = fuel;
        machine.allocated = allocated;
        machine.erasure = erasure;
        machine
    }

    /// Remaining fuel and cumulative allocation for a two-phase statement.
    pub fn remaining_budget(&self) -> (u64, u64) {
        (self.fuel, self.allocated)
    }

    pub fn erasure_cost(&self) -> ErasureCost {
        self.erasure
    }

    pub fn has_function(&self, name: &str) -> bool {
        self.knowledge.function(name).is_some()
    }

    /// Candidates the gate refused during this call.
    pub fn refusals(&self) -> usize {
        self.refusals
    }

    pub fn call(&mut self, name: &str, args: Vec<Value>) -> Result<Value, String> {
        let function = self
            .knowledge
            .function(name)
            .cloned()
            .ok_or_else(|| format!("no definition named '{name}'"))?;
        self.invoke(&function, args)
    }

    fn invoke(&mut self, function: &Function, args: Vec<Value>) -> Result<Value, String> {
        if args.len() != function.params.len() {
            return Err(format!(
                "{} takes {} argument(s), not {}",
                function.name,
                function.params.len(),
                args.len()
            ));
        }
        if self.depth >= MAX_DEPTH {
            return Err(format!(
                "{} calls itself more than {MAX_DEPTH} levels deep",
                function.name
            ));
        }
        let mut env: BTreeMap<String, Value> = function.params.iter().cloned().zip(args).collect();
        self.depth += 1;
        let flow = self.exec_block(&function.body, &mut env);
        self.depth -= 1;
        match flow? {
            Flow::Return(value) => Ok(value),
            Flow::Normal => Ok(Value::None),
        }
    }

    fn erase_value(&mut self, value: &Value) {
        self.erasure.erase(value);
    }

    /// Counts the nodes of a value that a call builds or passes. Stops the
    /// call when the total would exceed ALLOCATION_BUDGET.
    fn charge(&mut self, value: &Value) -> Result<(), String> {
        self.allocated = self.allocated.saturating_add(node_count(value));
        if self.allocated > ALLOCATION_BUDGET {
            return Err(format!(
                "the computation built more than {ALLOCATION_BUDGET} values and was stopped"
            ));
        }
        Ok(())
    }

    fn tick(&mut self) -> Result<(), String> {
        if self.fuel == 0 {
            return Err("the computation limit was reached".to_owned());
        }
        self.fuel -= 1;
        Ok(())
    }

    fn exec_block(
        &mut self,
        statements: &[Stmt],
        env: &mut BTreeMap<String, Value>,
    ) -> Result<Flow, String> {
        for statement in statements {
            if let Flow::Return(value) = self.exec(statement, env)? {
                return Ok(Flow::Return(value));
            }
        }
        Ok(Flow::Normal)
    }

    fn exec(
        &mut self,
        statement: &Stmt,
        env: &mut BTreeMap<String, Value>,
    ) -> Result<Flow, String> {
        self.tick()?;
        match statement {
            Stmt::Let(name, expr) => {
                let previous = env.get(name).cloned();
                let value = self.eval(expr, env)?;
                if let Some(old) = previous {
                    self.erase_value(&old);
                }
                env.insert(name.clone(), value);
                Ok(Flow::Normal)
            }
            Stmt::Set(name, expr) => {
                if !env.contains_key(name) {
                    return Err(format!(
                        "'set' needs a variable made with 'let', and '{name}' is not one"
                    ));
                }
                // `set x = append(x, v)` pushes into the list in place. The general
                // path copies the whole list on every step, which made accumulating
                // n items cost O(n^2). The result is the same either way.
                if let Some(item_expr) = self_append_item(name, expr) {
                    if matches!(env.get(name), Some(Value::List(_))) {
                        let item = self.eval(item_expr, env)?;
                        self.charge(&item)?;
                        if let Some(Value::List(items)) = env.get_mut(name) {
                            items.push(item);
                        }
                        return Ok(Flow::Normal);
                    }
                }
                let previous = env.get(name).cloned();
                let value = self.eval(expr, env)?;
                if let Some(old) = previous {
                    self.erase_value(&old);
                }
                env.insert(name.clone(), value);
                Ok(Flow::Normal)
            }
            Stmt::Return(expr) => Ok(Flow::Return(self.eval(expr, env)?)),
            Stmt::Eval(expr) => {
                self.eval(expr, env)?;
                Ok(Flow::Normal)
            }
            Stmt::If {
                cond,
                then_body,
                else_body,
            } => match self.eval(cond, env)? {
                Value::Bool(true) => self.exec_block(then_body, env),
                Value::Bool(false) => self.exec_block(else_body, env),
                other => Err(format!("'if' needs a boolean, not {}", other.kind())),
            },
            Stmt::For { var, iter, body } => {
                let items = match self.eval(iter, env)? {
                    Value::List(items) => items,
                    other => return Err(format!("'for' needs a list, not {}", other.kind())),
                };
                for item in items {
                    let previous = env.get(var).cloned();
                    if let Some(old) = previous {
                        self.erase_value(&old);
                    }
                    env.insert(var.clone(), item);
                    if let Flow::Return(value) = self.exec_block(body, env)? {
                        return Ok(Flow::Return(value));
                    }
                }
                Ok(Flow::Normal)
            }
        }
    }

    fn eval(&mut self, expr: &Expr, env: &BTreeMap<String, Value>) -> Result<Value, String> {
        self.tick()?;
        match expr {
            Expr::Lit(value) => Ok(value.clone()),
            Expr::Var(name) => env
                .get(name)
                .cloned()
                .ok_or_else(|| format!("'{name}' is not defined here")),
            Expr::List(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(self.eval(item, env)?);
                }
                let list = Value::List(values);
                self.charge(&list)?;
                Ok(list)
            }
            Expr::Call(name, args) => {
                // Arguments are counted because a call copies them. A user
                // definition keeps them alive in its frame. A builtin's result
                // is counted too, since it is a new list.
                let user = self.knowledge.function(name).is_some();
                let mut values = Vec::with_capacity(args.len());
                for arg in args {
                    let value = self.eval(arg, env)?;
                    self.charge(&value)?;
                    values.push(value);
                }
                if user {
                    return self.call_named(name, values);
                }
                let result = self.call_named(name, values)?;
                self.charge(&result)?;
                Ok(result)
            }
            Expr::Not(inner) => match self.eval(inner, env)? {
                Value::Bool(flag) => Ok(Value::Bool(!flag)),
                other => Err(format!("'not' needs a boolean, not {}", other.kind())),
            },
            Expr::Bin(op, left, right) => self.binary(*op, left, right, env),
        }
    }

    fn binary(
        &mut self,
        op: BinOp,
        left: &Expr,
        right: &Expr,
        env: &BTreeMap<String, Value>,
    ) -> Result<Value, String> {
        match op {
            BinOp::And | BinOp::Or => {
                let first = match self.eval(left, env)? {
                    Value::Bool(flag) => flag,
                    other => return Err(format!("'and'/'or' need booleans, not {}", other.kind())),
                };
                if (op == BinOp::And && !first) || (op == BinOp::Or && first) {
                    return Ok(Value::Bool(first));
                }
                match self.eval(right, env)? {
                    Value::Bool(flag) => Ok(Value::Bool(flag)),
                    other => Err(format!("'and'/'or' need booleans, not {}", other.kind())),
                }
            }
            BinOp::Eq | BinOp::Ne => {
                let a = self.eval(left, env)?;
                let b = self.eval(right, env)?;
                // Numeric values compare by value even when one is an integer
                // literal and the other came from a binary64 observation.
                let equal = match (as_number(&a), as_number(&b)) {
                    (Some(x), Some(y)) => x == y,
                    _ => a == b,
                };
                Ok(Value::Bool(equal == (op == BinOp::Eq)))
            }
            BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                let a = self.eval(left, env)?;
                let b = self.eval(right, env)?;
                let (Some(x), Some(y)) = (as_number(&a), as_number(&b)) else {
                    return Err(format!(
                        "ordered comparison needs numbers, not {} and {}",
                        a.kind(),
                        b.kind()
                    ));
                };
                let result = match op {
                    BinOp::Lt => x < y,
                    BinOp::Le => x <= y,
                    BinOp::Gt => x > y,
                    BinOp::Ge => x >= y,
                    _ => unreachable!(),
                };
                Ok(Value::Bool(result))
            }
            BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => {
                let a = self.eval(left, env)?;
                let b = self.eval(right, env)?;
                arithmetic(op, a, b)
            }
        }
    }

    fn call_named(&mut self, name: &str, args: Vec<Value>) -> Result<Value, String> {
        if self.knowledge.function(name).is_some() {
            return self.call(name, args);
        }
        self.builtin(name, &args)
    }

    fn builtin(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        if !BUILTINS.contains(&name) {
            return Err(format!("'{name}' is not defined"));
        }
        if self.observation_ids.is_some() && !ISOLATED_BUILTINS.contains(&name) {
            return Err(format!(
                "builtin '{name}' is not available in an isolated observation view"
            ));
        }
        let wrong = || format!("'{name}' was given arguments of the wrong kind or number");
        match (name, args) {
            ("facts", []) => Ok(Value::List(
                self.knowledge.facts_iter().map(fact_term).collect(),
            )),
            ("rules", []) => Ok(Value::List(
                self.knowledge.rules_iter().map(rule_term).collect(),
            )),
            ("range", [Value::Int(n)]) => {
                if !(0..=MAX_RANGE).contains(n) {
                    return Err(format!("range takes a size from 0 to {MAX_RANGE}"));
                }
                Ok(Value::List((0..*n).map(Value::Int).collect()))
            }
            ("len", [Value::List(items)]) => Ok(Value::Int(items.len() as i64)),
            ("item", [Value::List(items), Value::Int(index)]) => usize::try_from(*index)
                .ok()
                .and_then(|index| items.get(index).cloned())
                .ok_or_else(|| format!("item {index} is out of range")),
            ("tail", [Value::List(items)]) => {
                if items.is_empty() {
                    Err("tail of an empty list".to_owned())
                } else {
                    Ok(Value::List(items[1..].to_vec()))
                }
            }
            ("append", [Value::List(items), item]) => {
                let mut out = items.clone();
                out.push(item.clone());
                Ok(Value::List(out))
            }
            ("concat", [Value::List(a), Value::List(b)]) => {
                let mut out = a.clone();
                out.extend(b.iter().cloned());
                Ok(Value::List(out))
            }
            ("pow", [base, Value::Int(exponent)]) => {
                let base = as_number(base)
                    .ok_or_else(|| format!("pow needs a number, not {}", base.kind()))?;
                if !(-16..=16).contains(exponent) {
                    return Err("pow takes an exponent from -16 to 16".to_owned());
                }
                Ok(Value::Num(base.powi(*exponent as i32)))
            }
            ("abs", [value]) => {
                let number = as_number(value)
                    .ok_or_else(|| format!("abs needs a number, not {}", value.kind()))?;
                Ok(Value::Num(number.abs()))
            }
            ("sqrt", [value]) => {
                let number = as_number(value)
                    .ok_or_else(|| format!("sqrt needs a number, not {}", value.kind()))?;
                if number < 0.0 || !number.is_finite() {
                    return Ok(Value::None);
                }
                Ok(math_or_none(number.sqrt()))
            }
            ("exp", [value]) => {
                let number = as_number(value)
                    .ok_or_else(|| format!("exp needs a number, not {}", value.kind()))?;
                Ok(math_or_none(number.exp()))
            }
            ("log", [value]) => {
                let number = as_number(value)
                    .ok_or_else(|| format!("log needs a number, not {}", value.kind()))?;
                if number <= 0.0 || !number.is_finite() {
                    return Ok(Value::None);
                }
                Ok(math_or_none(number.ln()))
            }
            ("is_finite", [value]) => Ok(Value::Bool(as_number(value).is_some_and(f64::is_finite))),
            ("replace", [Value::List(items), Value::Int(index), value]) => {
                let index = usize::try_from(*index)
                    .ok()
                    .filter(|index| *index < items.len())
                    .ok_or_else(|| format!("replace index {index} is out of range"))?;
                let mut out = items.clone();
                out[index] = value.clone();
                Ok(Value::List(out))
            }
            ("min", [left, right]) | ("max", [left, right]) => {
                let a = as_number(left)
                    .ok_or_else(|| format!("{name} needs numbers, not {}", left.kind()))?;
                let b = as_number(right)
                    .ok_or_else(|| format!("{name} needs numbers, not {}", right.kind()))?;
                let result = if name == "min" { a.min(b) } else { a.max(b) };
                finite_math_result(name, result)
            }
            ("observations", [Value::List(vars)]) => {
                let names = symbols(vars)?;
                let mut out = Vec::new();
                for (id, observation) in self.knowledge.observations_with(&names) {
                    if self
                        .observation_ids
                        .as_ref()
                        .is_some_and(|allowed| !allowed.contains(id))
                    {
                        continue;
                    }
                    let pairs: Vec<Value> = observation
                        .values
                        .iter()
                        .map(|(var, measured)| Value::List(vec![sym(var), Value::Num(measured.si)]))
                        .collect();
                    out.push(Value::List(vec![sym(id), Value::List(pairs)]));
                }
                Ok(Value::List(out))
            }
            (
                "admit_law",
                [Value::Sym(target), Value::List(inputs), Value::List(exponents), constant],
            ) => {
                let constant = as_number(constant).ok_or_else(|| {
                    format!("a constant must be a number, not {}", constant.kind())
                })?;
                let inputs = symbols(inputs)?;
                let exponents = exponents
                    .iter()
                    .map(|value| match value {
                        Value::Int(number) => i32::try_from(*number)
                            .map_err(|_| "an exponent is out of range".to_owned()),
                        other => Err(format!(
                            "an exponent must be an integer, not {}",
                            other.kind()
                        )),
                    })
                    .collect::<Result<Vec<i32>, String>>()?;
                self.admit_law(target, &inputs, &exponents, constant)
            }
            (
                "admit_model",
                [Value::Sym(id), Value::Sym(target), Value::List(inputs), features, Value::List(coefficients), Value::List(training), Value::List(held), train_limit, held_limit],
            ) => {
                let inputs = symbols(inputs)?;
                let coefficients = coefficients
                    .iter()
                    .map(|value| {
                        as_number(value).ok_or_else(|| {
                            format!("model coefficients must be numbers, not {}", value.kind())
                        })
                    })
                    .collect::<Result<Vec<f64>, String>>()?;
                let training = symbols(training)?;
                let held = symbols(held)?;
                let train_limit = as_number(train_limit).ok_or_else(|| {
                    format!(
                        "training limit must be a number, not {}",
                        train_limit.kind()
                    )
                })?;
                let held_limit = as_number(held_limit).ok_or_else(|| {
                    format!("held-out limit must be a number, not {}", held_limit.kind())
                })?;
                self.admit_model(Model {
                    id: id.clone(),
                    target: target.clone(),
                    inputs,
                    features: features.clone(),
                    coefficients,
                    training,
                    held_out: held,
                    train_limit,
                    held_limit,
                    provenance: self.provenance.clone(),
                })
            }
            ("facts_for", [goal, subst]) => facts_for(self.knowledge, goal, subst),
            ("apply", [term, subst]) => apply_term(term, subst),
            ("match", [pattern, term, subst]) => match_term(pattern, term, subst),
            ("admit", [term, Value::Sym(rule), Value::List(premises)]) => {
                self.admit_term(term, rule, premises)
            }
            _ => Err(wrong()),
        }
    }

    /// The admission gate for a derived fact. Returns `admitted`, `known` (it
    /// was already admitted), or `refused`. Every refusal is recorded once per
    /// call, and a refusal never changes the state.
    fn admit_term(
        &mut self,
        term: &Value,
        rule: &str,
        premises: &[Value],
    ) -> Result<Value, String> {
        let (pred, args) = match term_parts(term) {
            Ok(parts) => parts,
            Err(reason) => {
                self.refusals += 1;
                refuse(
                    self.store,
                    &self.provenance,
                    &self.raw,
                    &format!("rule {rule} derives a malformed term: {reason}"),
                )?;
                return Ok(sym("refused"));
            }
        };
        let key = logic::key(&pred, &args);
        if self.knowledge.fact(&key).is_some() {
            return Ok(sym("known"));
        }
        if self.refused_keys.contains(&key) {
            return Ok(sym("refused"));
        }
        match verify_derivation(self.knowledge, &pred, &args, rule, premises) {
            Ok(premise_keys) => self.record(pred, args, rule, premise_keys),
            Err(reason) => {
                self.refused_keys.insert(key);
                self.refusals += 1;
                refuse(self.store, &self.provenance, &self.raw, &reason)?;
                Ok(sym("refused"))
            }
        }
    }

    fn refuse_candidate(&mut self, reason: &str) -> Result<Value, String> {
        self.refusals += 1;
        refuse(self.store, &self.provenance, &self.raw, reason)?;
        Ok(Value::Bool(false))
    }

    /// Number of candidates the gate refused during this call.
    pub fn refusal_count(&self) -> usize {
        self.refusals
    }

    /// The gate for a law.
    ///
    /// A claim is admitted only if `check_law` accepts it against every
    /// observation that measures its variables. The evidence is selected here,
    /// never supplied by the caller. Returns true when the law is now admitted,
    /// including when it already was with the same constant. A refusal is
    /// recorded and changes nothing.
    pub fn admit_law(
        &mut self,
        target: &str,
        inputs: &[String],
        exponents: &[i32],
        constant: f64,
    ) -> Result<Value, String> {
        let key = law_key(target, inputs, exponents);
        let existing = self
            .knowledge
            .law(&key)
            .map(|law| (law.contradicted.clone(), law.constant));
        if let Some((contradicted, admitted_constant)) = existing {
            if let Some(observation) = contradicted {
                let reason = format!(
                    "law {key} was contradicted by observation {observation} and is not admitted again"
                );
                return self.refuse_candidate(&reason);
            }
            if admitted_constant.to_bits() == constant.to_bits() {
                println!("unchanged: law {key} is already admitted");
                return Ok(Value::Bool(true));
            }
            // A restated constant that agrees with the admitted one within the
            // tolerance is the same law, written with less precision. It must
            // still pass the gate on the observations. The admitted constant is
            // kept, since it was the one that was checked.
            let agrees =
                (constant - admitted_constant).abs() <= TOLERANCE * admitted_constant.abs();
            if agrees {
                let mut vars = inputs.to_vec();
                vars.push(target.to_owned());
                let evidence = self.knowledge.observations_with(&vars);
                if check_law(&evidence, target, inputs, exponents, constant).is_ok() {
                    println!(
                        "unchanged: law {key} is already admitted; the claim agrees with its constant {} within the tolerance",
                        format_number(admitted_constant)
                    );
                    return Ok(Value::Bool(true));
                }
            }
            let reason = format!(
                "law {key} is already admitted with constant {}",
                format_number(admitted_constant)
            );
            return self.refuse_candidate(&reason);
        }
        let mut vars = inputs.to_vec();
        vars.push(target.to_owned());
        let evidence = self.knowledge.observations_with(&vars);
        let evidence_ids: Vec<String> = evidence.iter().map(|(id, _)| (*id).to_owned()).collect();
        let largest = match check_law(&evidence, target, inputs, exponents, constant) {
            Ok(largest) => largest,
            Err(reason) => return self.refuse_candidate(&format!("law {key}: {reason}")),
        };
        let inputs_text = inputs.join(",");
        let exponent_text = exponents
            .iter()
            .map(i32::to_string)
            .collect::<Vec<String>>()
            .join(",");
        let constant_text = constant.to_string();
        let evidence_text = evidence_ids.join(";");
        self.store.append(&[
            "law",
            key.as_str(),
            target,
            inputs_text.as_str(),
            exponent_text.as_str(),
            constant_text.as_str(),
            evidence_text.as_str(),
            self.provenance.as_str(),
        ])?;
        println!(
            "admitted: law {} (evidence: {evidence_text}; largest disagreement {:.2}%)",
            describe_claim(target, inputs, exponents, constant),
            largest * 100.0
        );
        let provenance = self.provenance.clone();
        self.knowledge.insert_law(
            &key,
            Law {
                target: target.to_owned(),
                inputs: inputs.to_vec(),
                exponents: exponents.to_vec(),
                constant,
                evidence: evidence_ids,
                provenance,
                contradicted: None,
            },
        );
        Ok(Value::Bool(true))
    }

    /// Admit an executable model only after the kernel has re-evaluated its
    /// cited training and held-out evidence. The `.es` library proposes the
    /// model; this method never fits or searches for one.
    pub fn admit_model(&mut self, candidate: Model) -> Result<Value, String> {
        if self.knowledge.model(&candidate.id).is_some() {
            return self.refuse_candidate(&format!("model {} is already admitted", candidate.id));
        }
        let (training_metrics, held_metrics) = match model::verify_model(self.knowledge, &candidate)
        {
            Ok(metrics) => metrics,
            Err(reason) => {
                return self.refuse_candidate(&format!("model {}: {reason}", candidate.id));
            }
        };
        let fields = model::record_fields(&candidate)?;
        let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
        self.store.append(&fields)?;
        self.knowledge
            .insert_model(candidate.id.clone(), candidate.clone());
        println!(
            "admitted: model {} (training max {:.2}%, held-out max {:.2}%)",
            candidate.id,
            training_metrics.largest * 100.0,
            held_metrics.largest * 100.0
        );
        Ok(Value::Bool(true))
    }

    fn record(
        &mut self,
        pred: String,
        args: Vec<String>,
        rule: &str,
        premise_keys: Vec<String>,
    ) -> Result<Value, String> {
        let key = logic::key(&pred, &args);
        let args_csv = args.join(",");
        let premise_text = premise_keys.join(";");
        self.store.append(&[
            "derived",
            pred.as_str(),
            args_csv.as_str(),
            rule,
            premise_text.as_str(),
        ])?;
        println!("derived: {key} by rule {rule}");
        self.knowledge.insert_fact(Fact {
            key,
            pred,
            args,
            origin: Origin::Derived {
                rule: rule.to_owned(),
                premises: premise_keys,
            },
        });
        Ok(sym("admitted"))
    }
}

fn sym(text: &str) -> Value {
    Value::Sym(text.to_owned())
}

fn as_number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(number) => Some(*number as f64),
        Value::Num(number) => Some(*number),
        _ => None,
    }
}

/// Domain and overflow failures of the transcendental builtins are represented
/// as `none`, allowing an `.es` search to reject a candidate without aborting.
fn math_or_none(value: f64) -> Value {
    if value.is_finite() {
        Value::Num(value)
    } else {
        Value::None
    }
}

/// Other numeric builtins reject non-finite results at the language boundary.
/// Callers can still inspect an intermediate non-finite arithmetic value with
/// `is_finite`, which is useful for rejecting a candidate without admitting it.
fn finite_math_result(name: &str, value: f64) -> Result<Value, String> {
    if value.is_finite() {
        Ok(Value::Num(value))
    } else {
        Err(format!("{name} returned a non-finite number"))
    }
}

/// Integers stay integers under + - *. A division always gives a number, and
/// mixing a number with an integer gives a number.
fn arithmetic(op: BinOp, a: Value, b: Value) -> Result<Value, String> {
    if let (Value::Int(x), Value::Int(y)) = (&a, &b) {
        if op != BinOp::Div {
            let result = match op {
                BinOp::Add => x.checked_add(*y),
                BinOp::Sub => x.checked_sub(*y),
                _ => x.checked_mul(*y),
            };
            return result
                .map(Value::Int)
                .ok_or_else(|| "integer overflow".to_owned());
        }
    }
    let (Some(x), Some(y)) = (as_number(&a), as_number(&b)) else {
        return Err(format!(
            "arithmetic needs numbers, not {} and {}",
            a.kind(),
            b.kind()
        ));
    };
    let result = match op {
        BinOp::Add => x + y,
        BinOp::Sub => x - y,
        BinOp::Mul => x * y,
        BinOp::Div => {
            if y == 0.0 {
                return Err("division by zero".to_owned());
            }
            x / y
        }
        _ => return Err("arithmetic was given a comparison".to_owned()),
    };
    Ok(Value::Num(result))
}

fn symbols(values: &[Value]) -> Result<Vec<String>, String> {
    values
        .iter()
        .map(|value| match value {
            Value::Sym(text) => Ok(text.clone()),
            other => Err(format!("expected a name, not {}", other.kind())),
        })
        .collect()
}

/// A term is a list of symbols: the predicate, then the arguments.
/// Checks that `rule` concludes exactly `pred(args)` from exactly these
/// premises, which must be admitted. Returns the premise keys in order.
///
/// This is the one proof check. Admission calls it on each candidate, and log
/// replay calls it on each recorded derivation, so a log cannot hold a fact that
/// admission would have refused.
pub fn verify_derivation(
    knowledge: &Knowledge,
    pred: &str,
    args: &[String],
    rule: &str,
    premises: &[Value],
) -> Result<Vec<String>, String> {
    let key = logic::key(pred, args);
    if !pred.starts_with(|c: char| c.is_ascii_lowercase())
        || args.iter().any(|arg| is_variable_name(arg))
    {
        return Err(format!(
            "{key} is not ground: a derived fact may hold only constants"
        ));
    }
    if knowledge.is_forbidden(&key) {
        return Err(format!("rule {rule} derives {key}, which is forbidden"));
    }
    let rule_def: RuleDef = knowledge
        .rule(rule)
        .cloned()
        .ok_or_else(|| format!("no rule named '{rule}' is admitted"))?;
    if rule_def.head.pred != pred {
        return Err(format!(
            "rule {rule} concludes {}, not {pred}",
            rule_def.head.pred
        ));
    }
    if let Some(arity) = knowledge.arity_of(pred) {
        if arity != args.len() {
            return Err(format!(
                "{pred} is used with {arity} argument(s) elsewhere, not {}",
                args.len()
            ));
        }
    }
    if premises.len() != rule_def.body.len() {
        return Err(format!(
            "rule {rule} has {} premise(s), but the proof gives {}",
            rule_def.body.len(),
            premises.len()
        ));
    }
    let mut subst = logic::match_atom(&rule_def.head, args, &Subst::new())
        .ok_or_else(|| format!("{key} does not match the head of rule {rule}"))?;
    let mut keys = Vec::with_capacity(premises.len());
    for (atom, premise) in rule_def.body.iter().zip(premises) {
        let (premise_pred, premise_args) = term_parts(premise)
            .map_err(|reason| format!("a premise of {key} is malformed: {reason}"))?;
        let premise_key = logic::key(&premise_pred, &premise_args);
        if knowledge.fact(&premise_key).is_none() {
            return Err(format!("premise {premise_key} of {key} is not admitted"));
        }
        if atom.pred != premise_pred {
            return Err(format!(
                "premise {premise_key} does not match {} in rule {rule}",
                atom.pred
            ));
        }
        subst = logic::match_atom(atom, &premise_args, &subst)
            .ok_or_else(|| format!("premise {premise_key} does not fit rule {rule}"))?;
        keys.push(premise_key);
    }
    Ok(keys)
}

fn term_parts(value: &Value) -> Result<(String, Vec<String>), String> {
    let Value::List(items) = value else {
        return Err(format!("a term is a list, not {}", value.kind()));
    };
    let mut symbols = Vec::with_capacity(items.len());
    for item in items {
        match item {
            Value::Sym(text) => symbols.push(text.clone()),
            other => return Err(format!("a term holds symbols, not {}", other.kind())),
        }
    }
    let mut parts = symbols.into_iter();
    let pred = parts
        .next()
        .ok_or_else(|| "a term needs a predicate".to_owned())?;
    Ok((pred, parts.collect()))
}

/// A substitution is a list of `[variable, value]` pairs.
fn subst_map(value: &Value) -> Result<Subst, String> {
    let Value::List(pairs) = value else {
        return Err(format!("a substitution is a list, not {}", value.kind()));
    };
    let mut out = Subst::new();
    for pair in pairs {
        match pair {
            Value::List(items) => match items.as_slice() {
                [Value::Sym(name), Value::Sym(bound)] => {
                    out.insert(name.clone(), bound.clone());
                }
                _ => return Err("a substitution pair is [variable, value]".to_owned()),
            },
            other => {
                return Err(format!(
                    "a substitution pair is a list, not {}",
                    other.kind()
                ))
            }
        }
    }
    Ok(out)
}

fn subst_value(subst: &Subst) -> Value {
    Value::List(
        subst
            .iter()
            .map(|(name, bound)| Value::List(vec![sym(name), sym(bound)]))
            .collect(),
    )
}

fn match_term(pattern: &Value, term: &Value, subst: &Value) -> Result<Value, String> {
    let (pattern_pred, pattern_args) = term_parts(pattern)?;
    let (term_pred, term_args) = term_parts(term)?;
    if is_variable_name(&pattern_pred)
        || pattern_pred != term_pred
        || pattern_args.len() != term_args.len()
    {
        return Ok(Value::None);
    }
    if term_args.iter().any(|arg| is_variable_name(arg)) {
        return Err("only ground terms can be matched against a pattern".to_owned());
    }
    let atom = Atom {
        pred: pattern_pred,
        args: pattern_args
            .into_iter()
            .map(|arg| {
                if is_variable_name(&arg) {
                    Arg::Var(arg)
                } else {
                    Arg::Const(arg)
                }
            })
            .collect(),
    };
    let start = subst_map(subst)?;
    Ok(match logic::match_atom(&atom, &term_args, &start) {
        Some(extended) => subst_value(&extended),
        None => Value::None,
    })
}

/// For `append(name, item)`, the expression for `item`. Used by the in-place
/// fast path for `set name = append(name, item)`.
fn self_append_item<'e>(name: &str, expr: &'e Expr) -> Option<&'e Expr> {
    match expr {
        Expr::Call(function, args) if function == "append" && args.len() == 2 => match &args[0] {
            Expr::Var(target) if target == name => Some(&args[1]),
            _ => None,
        },
        _ => None,
    }
}

fn apply_term(term: &Value, subst: &Value) -> Result<Value, String> {
    let (pred, args) = term_parts(term)?;
    let bindings = subst_map(subst)?;
    let mut out = vec![sym(&pred)];
    for arg in args {
        match bindings.get(&arg) {
            Some(bound) if is_variable_name(&arg) => out.push(sym(bound)),
            _ => out.push(sym(&arg)),
        }
    }
    Ok(Value::List(out))
}

/// The admitted facts that could match `goal` under `subst`, in key order. Each
/// variable already bound in `subst` is a constraint, and so is each constant.
fn facts_for(knowledge: &Knowledge, goal: &Value, subst: &Value) -> Result<Value, String> {
    let (pred, args) = term_parts(goal)?;
    let bindings = subst_map(subst)?;
    let mut constraints = Vec::new();
    for (position, arg) in args.iter().enumerate() {
        if is_variable_name(arg) {
            if let Some(bound) = bindings.get(arg) {
                constraints.push((position, bound.clone()));
            }
        } else {
            constraints.push((position, arg.clone()));
        }
    }
    Ok(Value::List(
        knowledge
            .facts_matching(&pred, &constraints)
            .into_iter()
            .map(fact_term)
            .collect(),
    ))
}

fn fact_term(fact: &Fact) -> Value {
    let mut out = vec![sym(&fact.pred)];
    out.extend(fact.args.iter().map(|arg| sym(arg)));
    Value::List(out)
}

fn atom_term(atom: &Atom) -> Value {
    let mut out = vec![sym(&atom.pred)];
    out.extend(arg_names(atom).iter().map(|arg| sym(arg)));
    Value::List(out)
}

fn rule_term(rule: &RuleDef) -> Value {
    Value::List(vec![
        sym(&rule.name),
        atom_term(&rule.head),
        Value::List(rule.body.iter().map(atom_term).collect()),
    ])
}

/// The goals of a query, as terms with their variables.
pub fn goals_value(goals: &[Atom]) -> Value {
    Value::List(goals.iter().map(atom_term).collect())
}

/// One answer from `answers`: a substitution and the premise keys in order.
pub struct Answer {
    pub subst: Subst,
    pub premises: Vec<String>,
}

pub fn answers_from(value: &Value) -> Result<Vec<Answer>, String> {
    let Value::List(solutions) = value else {
        return Err(format!("answers must be a list, not {}", value.kind()));
    };
    let mut out = Vec::with_capacity(solutions.len());
    for solution in solutions {
        let Value::List(parts) = solution else {
            return Err("an answer must be a list".to_owned());
        };
        let [subst, Value::List(premises)] = parts.as_slice() else {
            return Err("an answer is [substitution, premises]".to_owned());
        };
        let mut keys = Vec::with_capacity(premises.len());
        for premise in premises {
            let (pred, args) = term_parts(premise)?;
            keys.push(logic::key(&pred, &args));
        }
        out.push(Answer {
            subst: subst_map(subst)?,
            premises: keys,
        });
    }
    Ok(out)
}

/// The outcome of `derive_rounds`: its status and the productive rounds.
pub fn derive_outcome(value: &Value) -> Result<(String, i64), String> {
    match value {
        Value::List(parts) => match parts.as_slice() {
            [Value::Sym(status), Value::Int(rounds)] => Ok((status.clone(), *rounds)),
            _ => Err("derive_rounds must return [status, rounds]".to_owned()),
        },
        other => Err(format!(
            "derive_rounds must return a list, not {}",
            other.kind()
        )),
    }
}

/// Renders a value returned by an admitted `.es` procedure for a top-level
/// `run` statement. Non-finite numbers are rejected rather than printed as
/// misleading model results.
pub fn value_text(value: &Value) -> Result<String, String> {
    match value {
        Value::Sym(text) => Ok(text.clone()),
        Value::Int(number) => Ok(number.to_string()),
        Value::Num(number) => {
            if !number.is_finite() {
                return Err("the evaluation returned a non-finite number".to_owned());
            }
            Ok(format_number(*number))
        }
        Value::Bool(flag) => Ok(if *flag { "true" } else { "false" }.to_owned()),
        Value::None => Ok("none".to_owned()),
        Value::List(items) => {
            let mut parts = Vec::with_capacity(items.len());
            for item in items {
                parts.push(value_text(item)?);
            }
            Ok(format!("[{}]", parts.join(", ")))
        }
    }
}

/// The printed form of a query goal under an answer's substitution.
pub fn answer_text(goals: &[Atom], subst: &Subst) -> Vec<String> {
    goals
        .iter()
        .map(|goal| goal.ground_key(subst).unwrap_or_else(|| goal.pred.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::lang::parse_function;
    use super::*;

    fn store_in(name: &str) -> Store {
        let directory =
            std::env::temp_dir().join(format!("eigenstate-engine-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        Store::open(&directory).expect("store opens")
    }

    fn admit_fact(knowledge: &mut Knowledge, key: &str, pred: &str, args: &[&str]) {
        knowledge.insert_fact(Fact {
            key: key.to_owned(),
            pred: pred.to_owned(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
            origin: Origin::Given {
                provenance: "test".to_owned(),
            },
        });
    }

    fn knowledge_with_transitivity() -> Knowledge {
        let mut knowledge = Knowledge::default();
        let parsed = logic::parse_rule("isa_transitive is_a(X, Z) if is_a(X, Y), is_a(Y, Z)")
            .expect("rule parses");
        knowledge.insert_rule(RuleDef {
            name: parsed.name,
            source: String::new(),
            head: parsed.head,
            body: parsed.body,
            provenance: "test".to_owned(),
        });
        admit_fact(
            &mut knowledge,
            "is_a(copper,metal)",
            "is_a",
            &["copper", "metal"],
        );
        admit_fact(
            &mut knowledge,
            "is_a(metal,conductor)",
            "is_a",
            &["metal", "conductor"],
        );
        knowledge
    }

    fn triple(pred: &str, a: &str, b: &str) -> Value {
        Value::List(vec![sym(pred), sym(a), sym(b)])
    }

    #[test]
    fn a_valid_proof_is_admitted() {
        let store = store_in("valid");
        let mut knowledge = knowledge_with_transitivity();
        let mut machine = Machine::new(&mut knowledge, &store, "test:1", "derive 1");
        let premises = vec![
            triple("is_a", "copper", "metal"),
            triple("is_a", "metal", "conductor"),
        ];
        let outcome = machine
            .admit_term(
                &triple("is_a", "copper", "conductor"),
                "isa_transitive",
                &premises,
            )
            .expect("gate runs");
        assert_eq!(outcome, sym("admitted"));
        assert!(knowledge.fact("is_a(copper,conductor)").is_some());
    }

    #[test]
    fn erasure_accounting_counts_overwritten_bindings() {
        let store = store_in("erasure");
        let mut knowledge = Knowledge::default();
        let source = "def f()\n  let x = 1\n  let x = 2\n  set x = 3\n  return x\nend\n";
        let function = parse_function(source).expect("parses");
        knowledge.insert_function("f", source.to_owned(), std::rc::Rc::new(function));
        let mut machine = Machine::new(&mut knowledge, &store, "test:erasure", "run f()");
        assert_eq!(machine.call("f", Vec::new()).expect("runs"), Value::Int(3));
        let cost = machine.erasure_cost();
        assert_eq!(cost.events, 2);
        assert_eq!(cost.bits, 128);
        assert_eq!(value_bits(&Value::Bool(true)), 1);
        assert_eq!(value_bits(&Value::Sym("ab".to_owned())), 80);
    }

    #[test]
    fn numeric_builtins_and_replace_round_trip() {
        let result = run_definition(
            "numeric-builtins",
            "def f()\n  let x = replace([1, 2], 1, 3)\n  return [x, 2 < 3, 3 >= 3, abs(0 - 2), sqrt(4), exp(0), log(1), min(2, 3), max(2, 3), is_finite(1), is_finite(none)]\nend\n",
        )
        .expect("numeric builtins run");
        assert_eq!(
            result,
            Value::List(vec![
                Value::List(vec![Value::Int(1), Value::Int(3)]),
                Value::Bool(true),
                Value::Bool(true),
                Value::Num(2.0),
                Value::Num(2.0),
                Value::Num(1.0),
                Value::Num(0.0),
                Value::Num(2.0),
                Value::Num(3.0),
                Value::Bool(true),
                Value::Bool(false),
            ])
        );
    }

    #[test]
    fn a_forged_conclusion_is_refused_and_leaves_no_trace() {
        let store = store_in("forged");
        let mut knowledge = knowledge_with_transitivity();
        let mut machine = Machine::new(&mut knowledge, &store, "test:2", "derive 1");
        // The premises support copper-conductor, not copper-gold.
        let premises = vec![
            triple("is_a", "copper", "metal"),
            triple("is_a", "metal", "conductor"),
        ];
        let outcome = machine
            .admit_term(
                &triple("is_a", "copper", "gold"),
                "isa_transitive",
                &premises,
            )
            .expect("gate runs");
        assert_eq!(outcome, sym("refused"));
        assert_eq!(machine.refusals(), 1);
        assert!(knowledge.fact("is_a(copper,gold)").is_none());
    }

    #[test]
    fn premises_that_were_never_admitted_are_refused() {
        let store = store_in("unadmitted");
        let mut knowledge = knowledge_with_transitivity();
        let mut machine = Machine::new(&mut knowledge, &store, "test:3", "derive 1");
        let premises = vec![
            triple("is_a", "copper", "glass"),
            triple("is_a", "glass", "conductor"),
        ];
        let outcome = machine
            .admit_term(
                &triple("is_a", "copper", "conductor"),
                "isa_transitive",
                &premises,
            )
            .expect("gate runs");
        assert_eq!(outcome, sym("refused"));
        assert!(knowledge.fact("is_a(copper,conductor)").is_none());
    }

    #[test]
    fn a_definition_runs_with_recursion_and_loops() {
        let store = store_in("eval");
        let mut knowledge = Knowledge::default();
        let source = "def build(n)\n  let out = []\n  for i in range(n)\n    set out = append(out, i)\n  end\n  return out\nend\n";
        let function = parse_function(source).expect("parses");
        knowledge.insert_function("build", source.to_owned(), std::rc::Rc::new(function));
        let mut machine = Machine::new(&mut knowledge, &store, "test:4", "");
        let result = machine.call("build", vec![Value::Int(3)]).expect("runs");
        assert_eq!(
            result,
            Value::List(vec![Value::Int(0), Value::Int(1), Value::Int(2)])
        );
    }

    fn run_definition(name: &str, source: &str) -> Result<Value, String> {
        let store = store_in(name);
        let mut knowledge = Knowledge::default();
        let function = parse_function(source).expect("parses");
        knowledge.insert_function("f", source.to_owned(), std::rc::Rc::new(function));
        let mut machine = Machine::new(&mut knowledge, &store, "test:append", "");
        machine.call("f", Vec::new())
    }

    #[test]
    fn set_append_in_place_matches_the_copying_path() {
        // The fast path must agree with the general path on aliasing: the item is
        // read before the push, so appending the list to itself nests the old value.
        let alias = run_definition(
            "alias",
            "def f()\n  let out = [1, 2]\n  set out = append(out, out)\n  return out\nend\n",
        )
        .expect("runs");
        assert_eq!(
            alias,
            Value::List(vec![
                Value::Int(1),
                Value::Int(2),
                Value::List(vec![Value::Int(1), Value::Int(2)]),
            ])
        );
        // Appending to a non-list is still refused, with the builtin's message.
        let refused = run_definition(
            "nonlist",
            "def f()\n  let n = 1\n  set n = append(n, 2)\n  return n\nend\n",
        );
        assert!(refused
            .expect_err("refused")
            .contains("'append' was given arguments of the wrong kind"),);
    }

    #[test]
    fn matching_and_applying_round_trip() {
        let pattern = Value::List(vec![sym("is_a"), sym("X"), sym("metal")]);
        let term = triple("is_a", "copper", "metal");
        let empty = Value::List(vec![]);
        let subst = match_term(&pattern, &term, &empty).expect("matches");
        assert_eq!(
            subst,
            Value::List(vec![Value::List(vec![sym("X"), sym("copper")])])
        );
        let rebuilt = apply_term(&pattern, &subst).expect("applies");
        assert_eq!(rebuilt, term);
        let clash = match_term(&pattern, &triple("is_a", "copper", "glass"), &empty).expect("runs");
        assert_eq!(clash, Value::None);
    }

    /// The index must propose exactly the facts a full scan would match. This is
    /// the property the solver relies on: an indexed search finds the same
    /// answers as the scan it replaced.
    #[test]
    fn facts_for_proposes_exactly_the_facts_a_full_scan_matches() {
        let mut knowledge = Knowledge::default();
        // A small deterministic generator, so the test is reproducible.
        let mut seed: u64 = 0x2501_0000_0000_0001;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let constants = ["a", "b", "c", "d"];
        for _ in 0..400 {
            let pred = if next() % 2 == 0 { "p" } else { "q" };
            let arity = 1 + (next() % 3) as usize;
            let args: Vec<String> = (0..arity)
                .map(|_| constants[(next() % 4) as usize].to_owned())
                .collect();
            let key = logic::key(pred, &args);
            knowledge.insert_fact(Fact {
                key,
                pred: pred.to_owned(),
                args,
                origin: Origin::Given {
                    provenance: "test".to_owned(),
                },
            });
        }
        let variables = ["X", "Y", "Z"];
        let mut total_matches = 0;
        for _ in 0..500 {
            let pred = if next() % 2 == 0 { "p" } else { "q" };
            let arity = 1 + (next() % 3) as usize;
            let mut goal = vec![sym(pred)];
            for _ in 0..arity {
                let pick = next() % 7;
                goal.push(if pick < 3 {
                    sym(variables[pick as usize])
                } else {
                    sym(constants[(pick as usize) % 4])
                });
            }
            // Bind some of the variables, as a solver would part way through a body.
            let mut pairs = Vec::new();
            for variable in variables {
                if next() % 2 == 0 {
                    let value = constants[(next() % 4) as usize];
                    pairs.push(Value::List(vec![sym(variable), sym(value)]));
                }
            }
            let subst = Value::List(pairs);
            let goal = Value::List(goal);

            let indexed = match facts_for(&knowledge, &goal, &subst).expect("proposes") {
                Value::List(items) => items,
                other => panic!("facts_for returned {other:?}"),
            };
            let matches =
                |term: &Value| match_term(&goal, term, &subst).expect("matches") != Value::None;
            let proposed: Vec<Value> = indexed
                .iter()
                .filter(|term| matches(term))
                .cloned()
                .collect();
            let scanned: Vec<Value> = knowledge
                .facts_iter()
                .map(fact_term)
                .filter(&matches)
                .collect();
            assert_eq!(proposed, scanned, "goal {goal:?} under {subst:?}");
            total_matches += scanned.len();
        }
        // Guards against passing vacuously: the goals must really match facts.
        assert!(total_matches > 500, "only {total_matches} matches");
    }
}
