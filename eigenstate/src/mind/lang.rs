//! The reasoning sublanguage of `.es`: the part library code uses for
//! inference. It is deliberately small. Values are symbols, integers,
//! booleans, `none`, and lists. A definition is a block closed by `end`, and
//! every statement is one line, like the rest of the mind grammar.
//!
//! The kernel (engine.rs) supplies the builtins and the admission gate. The
//! solver and the derivation rounds are written in this language, in
//! `lib/reason.es`.

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Sym(String),
    Int(i64),
    Num(f64),
    Bool(bool),
    None,
    List(Vec<Value>),
}

impl Value {
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Sym(_) => "a symbol",
            Value::Int(_) => "an integer",
            Value::Num(_) => "a number",
            Value::Bool(_) => "a boolean",
            Value::None => "none",
            Value::List(_) => "a list",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BinOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    Add,
    Sub,
    Mul,
    Div,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Lit(Value),
    Var(String),
    List(Vec<Expr>),
    Call(String, Vec<Expr>),
    Not(Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stmt {
    Let(String, Expr),
    Set(String, Expr),
    Return(Expr),
    Eval(Expr),
    If {
        cond: Expr,
        then_body: Vec<Stmt>,
        else_body: Vec<Stmt>,
    },
    For {
        var: String,
        iter: Expr,
        body: Vec<Stmt>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Function {
    pub name: String,
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
}

pub const RESERVED: [&str; 15] = [
    "let", "set", "return", "if", "else", "for", "in", "end", "def", "and", "or", "not", "true",
    "false", "none",
];

/// Removes a `#` comment, except inside a text literal.
pub fn strip_comment(line: &str) -> &str {
    let mut in_text = false;
    for (index, character) in line.char_indices() {
        match character {
            '"' => in_text = !in_text,
            '#' if !in_text => return &line[..index],
            _ => {}
        }
    }
    line
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Word(String),
    Int(i64),
    Num(f64),
    Text(String),
    Punct(&'static str),
}

fn tokenize(text: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let character = chars[index];
        if character.is_whitespace() {
            index += 1;
        } else if character.is_ascii_alphabetic() || character == '_' {
            let start = index;
            while index < chars.len()
                && (chars[index].is_ascii_alphanumeric() || chars[index] == '_')
            {
                index += 1;
            }
            out.push(Tok::Word(chars[start..index].iter().collect()));
        } else if character.is_ascii_digit() {
            let start = index;
            while index < chars.len() && chars[index].is_ascii_digit() {
                index += 1;
            }
            // A decimal point must be followed by a digit, so `1.` is not a number.
            let mut decimal = false;
            if index + 1 < chars.len() && chars[index] == '.' && chars[index + 1].is_ascii_digit() {
                decimal = true;
                index += 1;
                while index < chars.len() && chars[index].is_ascii_digit() {
                    index += 1;
                }
            }
            let text: String = chars[start..index].iter().collect();
            if decimal {
                let value = text
                    .parse::<f64>()
                    .map_err(|_| format!("'{text}' is not a number"))?;
                out.push(Tok::Num(value));
            } else {
                let value = text
                    .parse::<i64>()
                    .map_err(|_| format!("'{text}' is too large"))?;
                out.push(Tok::Int(value));
            }
        } else if character == '"' {
            let start = index + 1;
            let mut end = start;
            while end < chars.len() && chars[end] != '"' {
                end += 1;
            }
            if end == chars.len() {
                return Err("unterminated text literal".to_owned());
            }
            out.push(Tok::Text(chars[start..end].iter().collect()));
            index = end + 1;
        } else {
            let two: String = chars[index..(index + 2).min(chars.len())].iter().collect();
            let comparison = match two.as_str() {
                "==" => Some("=="),
                "!=" => Some("!="),
                "<=" => Some("<="),
                ">=" => Some(">="),
                _ => None,
            };
            if let Some(punct) = comparison {
                out.push(Tok::Punct(punct));
                index += 2;
            } else {
                let punct = match character {
                    '(' => "(",
                    ')' => ")",
                    '[' => "[",
                    ']' => "]",
                    ',' => ",",
                    '=' => "=",
                    '+' => "+",
                    '-' => "-",
                    '*' => "*",
                    '/' => "/",
                    '<' => "<",
                    '>' => ">",
                    other => return Err(format!("unexpected character '{other}'")),
                };
                out.push(Tok::Punct(punct));
                index += 1;
            }
        }
    }
    Ok(out)
}

struct Parser {
    tokens: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn new(tokens: Vec<Tok>) -> Parser {
        Parser { tokens, pos: 0 }
    }

    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn advance(&mut self) -> Option<Tok> {
        let token = self.tokens.get(self.pos).cloned();
        if token.is_some() {
            self.pos += 1;
        }
        token
    }

    fn eat_punct(&mut self, punct: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Punct(p)) if *p == punct) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_word(&mut self, word: &str) -> bool {
        if matches!(self.peek(), Some(Tok::Word(w)) if w == word) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect_punct(&mut self, punct: &str) -> Result<(), String> {
        if self.eat_punct(punct) {
            Ok(())
        } else {
            Err(format!("expected '{punct}'"))
        }
    }

    fn expect_word(&mut self, word: &str) -> Result<(), String> {
        if self.eat_word(word) {
            Ok(())
        } else {
            Err(format!("expected '{word}'"))
        }
    }

    fn name(&mut self) -> Result<String, String> {
        match self.advance() {
            Some(Tok::Word(word)) if !RESERVED.contains(&word.as_str()) => Ok(word),
            _ => Err("expected a name".to_owned()),
        }
    }

    fn finish(&self) -> Result<(), String> {
        if self.pos == self.tokens.len() {
            Ok(())
        } else {
            Err("unexpected text after the expression".to_owned())
        }
    }

    fn or_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.and_expr()?;
        while self.eat_word("or") {
            let right = self.and_expr()?;
            left = Expr::Bin(BinOp::Or, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn and_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.cmp_expr()?;
        while self.eat_word("and") {
            let right = self.cmp_expr()?;
            left = Expr::Bin(BinOp::And, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn cmp_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.add_expr()?;
        loop {
            let op = if self.eat_punct("==") {
                BinOp::Eq
            } else if self.eat_punct("!=") {
                BinOp::Ne
            } else if self.eat_punct("<=") {
                BinOp::Le
            } else if self.eat_punct(">=") {
                BinOp::Ge
            } else if self.eat_punct("<") {
                BinOp::Lt
            } else if self.eat_punct(">") {
                BinOp::Gt
            } else {
                return Ok(left);
            };
            let right = self.add_expr()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
    }

    fn add_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.mul_expr()?;
        loop {
            let op = if self.eat_punct("+") {
                BinOp::Add
            } else if self.eat_punct("-") {
                BinOp::Sub
            } else {
                return Ok(left);
            };
            let right = self.mul_expr()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
    }

    fn mul_expr(&mut self) -> Result<Expr, String> {
        let mut left = self.unary()?;
        loop {
            let op = if self.eat_punct("*") {
                BinOp::Mul
            } else if self.eat_punct("/") {
                BinOp::Div
            } else {
                return Ok(left);
            };
            let right = self.unary()?;
            left = Expr::Bin(op, Box::new(left), Box::new(right));
        }
    }

    fn unary(&mut self) -> Result<Expr, String> {
        if self.eat_word("not") {
            Ok(Expr::Not(Box::new(self.unary()?)))
        } else {
            self.primary()
        }
    }

    fn primary(&mut self) -> Result<Expr, String> {
        match self.advance() {
            Some(Tok::Int(number)) => Ok(Expr::Lit(Value::Int(number))),
            Some(Tok::Num(number)) => Ok(Expr::Lit(Value::Num(number))),
            Some(Tok::Text(text)) => Ok(Expr::Lit(Value::Sym(text))),
            Some(Tok::Punct("(")) => {
                let inner = self.or_expr()?;
                self.expect_punct(")")?;
                Ok(inner)
            }
            Some(Tok::Punct("[")) => Ok(Expr::List(self.comma_list("]")?)),
            Some(Tok::Word(word)) => {
                if word == "true" {
                    Ok(Expr::Lit(Value::Bool(true)))
                } else if word == "false" {
                    Ok(Expr::Lit(Value::Bool(false)))
                } else if word == "none" {
                    Ok(Expr::Lit(Value::None))
                } else if RESERVED.contains(&word.as_str()) {
                    Err(format!("'{word}' cannot be used as a value here"))
                } else if self.eat_punct("(") {
                    Ok(Expr::Call(word, self.comma_list(")")?))
                } else {
                    Ok(Expr::Var(word))
                }
            }
            _ => Err("expected a value".to_owned()),
        }
    }

    fn comma_list(&mut self, close: &str) -> Result<Vec<Expr>, String> {
        let mut items = Vec::new();
        if self.eat_punct(close) {
            return Ok(items);
        }
        loop {
            items.push(self.or_expr()?);
            if self.eat_punct(close) {
                return Ok(items);
            }
            self.expect_punct(",")?;
        }
    }
}

/// One statement that is not a block opener.
fn parse_simple(text: &str) -> Result<Stmt, String> {
    let mut parser = Parser::new(tokenize(text)?);
    let first = match parser.peek() {
        Some(Tok::Word(word)) => word.clone(),
        _ => String::new(),
    };
    match first.as_str() {
        "let" | "set" => {
            parser.advance();
            let name = parser.name()?;
            parser.expect_punct("=")?;
            let expr = parser.or_expr()?;
            parser.finish()?;
            if first == "let" {
                Ok(Stmt::Let(name, expr))
            } else {
                Ok(Stmt::Set(name, expr))
            }
        }
        "return" => {
            parser.advance();
            let expr = parser.or_expr()?;
            parser.finish()?;
            Ok(Stmt::Return(expr))
        }
        _ => {
            let expr = parser.or_expr()?;
            parser.finish()?;
            Ok(Stmt::Eval(expr))
        }
    }
}

fn parse_if_header(text: &str) -> Result<Expr, String> {
    let mut parser = Parser::new(tokenize(text)?);
    parser.expect_word("if")?;
    let cond = parser.or_expr()?;
    parser.finish()?;
    Ok(cond)
}

fn parse_for_header(text: &str) -> Result<(String, Expr), String> {
    let mut parser = Parser::new(tokenize(text)?);
    parser.expect_word("for")?;
    let var = parser.name()?;
    parser.expect_word("in")?;
    let iter = parser.or_expr()?;
    parser.finish()?;
    Ok((var, iter))
}

#[derive(Clone, Debug)]
struct Line {
    number: usize,
    text: String,
}

fn first_word(text: &str) -> &str {
    text.split(|character: char| character.is_whitespace() || character == '(')
        .next()
        .unwrap_or("")
}

fn at(line: usize, error: String) -> String {
    format!("line {line}: {error}")
}

/// Parses statements until an `else` or `end` line (not consumed) or the end
/// of the lines. The caller decides which terminator is legal there.
fn parse_block(lines: &[Line], pos: &mut usize) -> Result<Vec<Stmt>, String> {
    let mut out = Vec::new();
    while *pos < lines.len() {
        let line = &lines[*pos];
        match first_word(&line.text) {
            "else" | "end" => break,
            "def" => return Err(at(line.number, "definitions cannot be nested".to_owned())),
            "if" => {
                let cond = parse_if_header(&line.text).map_err(|error| at(line.number, error))?;
                *pos += 1;
                let then_body = parse_block(lines, pos)?;
                let mut else_body = Vec::new();
                if *pos < lines.len() && lines[*pos].text == "else" {
                    *pos += 1;
                    else_body = parse_block(lines, pos)?;
                }
                expect_end(lines, pos, line.number)?;
                out.push(Stmt::If {
                    cond,
                    then_body,
                    else_body,
                });
            }
            "for" => {
                let (var, iter) =
                    parse_for_header(&line.text).map_err(|error| at(line.number, error))?;
                *pos += 1;
                let body = parse_block(lines, pos)?;
                expect_end(lines, pos, line.number)?;
                out.push(Stmt::For { var, iter, body });
            }
            _ => {
                out.push(parse_simple(&line.text).map_err(|error| at(line.number, error))?);
                *pos += 1;
            }
        }
    }
    Ok(out)
}

fn expect_end(lines: &[Line], pos: &mut usize, opener: usize) -> Result<(), String> {
    if *pos < lines.len() && lines[*pos].text == "end" {
        *pos += 1;
        Ok(())
    } else {
        Err(at(opener, "this block is missing its 'end'".to_owned()))
    }
}

fn is_word(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// A procedure invocation whose arguments are literal values. The training
/// and continuation invocations of `run_isolated` use the same representation.
#[derive(Clone, Debug, PartialEq)]
pub struct IsolatedInvocation {
    pub training_ids: Vec<String>,
    pub training: (String, Vec<Value>),
    pub continuation: (String, Vec<Value>),
}

impl Parser {
    fn invocation(&mut self) -> Result<(String, Vec<Value>), String> {
        let name = match self.advance() {
            Some(Tok::Word(word))
                if is_word(&word)
                    && !RESERVED.contains(&word.as_str())
                    && word.starts_with(|c: char| c.is_ascii_lowercase()) =>
            {
                word
            }
            _ => return Err("expected a lowercase procedure name".to_owned()),
        };
        self.expect_punct("(")?;
        let mut args = Vec::new();
        if !self.eat_punct(")") {
            loop {
                let expr = self.or_expr()?;
                args.push(literal_value(&expr)?);
                if self.eat_punct(")") {
                    break;
                }
                self.expect_punct(",")?;
            }
        }
        Ok((name, args))
    }
}

/// Parses a procedure invocation used by the top-level `run` statement.
/// Arguments are literal values or lists of literal values; they are not
/// evaluated in an environment because a mind program has no local scope.
pub fn parse_invocation(text: &str) -> Result<(String, Vec<Value>), String> {
    let mut parser = Parser::new(tokenize(text)?);
    let invocation = parser.invocation()?;
    parser.finish()?;
    Ok(invocation)
}

/// Parses `["training", "ids"] train(...) then authorize(...)`.
///
/// The continuation receives the training procedure's return value as its
/// first argument. Keeping the two invocations in one statement makes the
/// data boundary explicit without putting an induction algorithm in Rust.
pub fn parse_isolated_invocation(text: &str) -> Result<IsolatedInvocation, String> {
    let mut parser = Parser::new(tokenize(text)?);
    let ids = parser.or_expr()?;
    let ids = literal_value(&ids)
        .map_err(|error| error.replace("run arguments", "isolated training ids"))?;
    let Value::List(ids) = ids else {
        return Err("isolated training ids must be a list of names".to_owned());
    };
    let training_ids = ids
        .into_iter()
        .map(|value| match value {
            Value::Sym(id) => Ok(id),
            other => Err(format!(
                "isolated training ids must be names, not {}",
                other.kind()
            )),
        })
        .collect::<Result<Vec<String>, String>>()?;
    let training = parser.invocation()?;
    parser.expect_word("then")?;
    let continuation = parser.invocation()?;
    parser.finish()?;
    Ok(IsolatedInvocation {
        training_ids,
        training,
        continuation,
    })
}

fn literal_value(expr: &Expr) -> Result<Value, String> {
    match expr {
        Expr::Lit(value) => Ok(value.clone()),
        Expr::List(items) => {
            let mut values = Vec::with_capacity(items.len());
            for item in items {
                values.push(literal_value(item)?);
            }
            Ok(Value::List(values))
        }
        _ => Err("run arguments must be literal values or lists of literals".to_owned()),
    }
}

/// Parses one literal value, including nested lists. This is used for the
/// serializable feature expressions in admitted model records.
pub fn parse_literal(text: &str) -> Result<Value, String> {
    let mut parser = Parser::new(tokenize(text)?);
    let expr = parser.or_expr()?;
    parser.finish()?;
    literal_value(&expr).map_err(|error| error.replace("run arguments", "literal value"))
}

/// Parses one definition: `def name(params)`, its body, and a final `end`.
/// The text may contain comments and blank lines.
pub fn parse_function(source: &str) -> Result<Function, String> {
    let lines: Vec<Line> = source
        .lines()
        .enumerate()
        .map(|(index, raw)| Line {
            number: index + 1,
            text: strip_comment(raw).trim().to_owned(),
        })
        .filter(|line| !line.text.is_empty())
        .collect();
    let header = lines.first().ok_or_else(|| "empty definition".to_owned())?;
    let rest = header.text.strip_prefix("def ").ok_or_else(|| {
        at(
            header.number,
            "a definition begins with 'def name(params)'".to_owned(),
        )
    })?;
    let open = rest
        .find('(')
        .ok_or_else(|| at(header.number, "expected '(' after the name".to_owned()))?;
    let close = rest
        .rfind(')')
        .filter(|close| *close == rest.len() - 1)
        .ok_or_else(|| {
            at(
                header.number,
                "expected ')' ending the parameter list".to_owned(),
            )
        })?;
    let name = rest[..open].trim().to_owned();
    if !is_word(&name) || !name.starts_with(|c: char| c.is_ascii_lowercase()) {
        return Err(at(
            header.number,
            format!("'{name}' is not a valid function name"),
        ));
    }
    let params_text = &rest[open + 1..close];
    let params: Vec<String> = if params_text.trim().is_empty() {
        Vec::new()
    } else {
        params_text
            .split(',')
            .map(|p| p.trim().to_owned())
            .collect()
    };
    for param in &params {
        if !is_word(param)
            || RESERVED.contains(&param.as_str())
            || param.starts_with(|c: char| c.is_ascii_uppercase())
        {
            return Err(at(
                header.number,
                format!("'{param}' is not a valid parameter name"),
            ));
        }
    }
    let last = lines.last().filter(|_| lines.len() >= 2);
    match last {
        Some(line) if line.text == "end" => {}
        Some(line) => {
            return Err(at(
                line.number,
                format!("definition '{name}' must end with 'end'"),
            ))
        }
        None => {
            return Err(at(
                header.number,
                format!("definition '{name}' must end with 'end'"),
            ))
        }
    }
    let body_lines = &lines[1..lines.len() - 1];
    let mut pos = 0;
    let body = parse_block(body_lines, &mut pos)?;
    if pos < body_lines.len() {
        let stray = &body_lines[pos];
        return Err(at(stray.number, format!("unexpected '{}'", stray.text)));
    }
    Ok(Function { name, params, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_expression(text: &str) -> Result<Expr, String> {
        let mut parser = Parser::new(tokenize(text)?);
        let expr = parser.or_expr()?;
        parser.finish()?;
        Ok(expr)
    }

    const SOLVE: &str = "def solve(goals, subst)\n  if len(goals) == 0\n    return [subst]\n  end\n  let out = []\n  for fact in facts()\n    let s = match(item(goals, 0), fact, subst)\n    if s != none\n      set out = concat(out, solve(tail(goals), s))\n    end\n  end\n  return out\nend\n";

    #[test]
    fn a_definition_parses_with_nested_blocks() {
        let function = parse_function(SOLVE).expect("parses");
        assert_eq!(function.name, "solve");
        assert_eq!(function.params, vec!["goals", "subst"]);
        assert_eq!(function.body.len(), 4);
    }

    #[test]
    fn blocks_must_close() {
        assert!(parse_function("def f()\n  if true\n    return 1\nend\n").is_err());
        assert!(parse_function("def f()\n  return 1\n").is_err());
        assert!(parse_function("def f()\n  return 1\nelse\nend\n").is_err());
    }

    #[test]
    fn definitions_cannot_nest() {
        assert!(parse_function("def f()\n  def g()\n  end\nend\n").is_err());
    }

    #[test]
    fn parameters_must_be_lowercase_names() {
        assert!(parse_function("def f(X)\nend\n").is_err());
        assert!(parse_function("def f(let)\nend\n").is_err());
    }

    #[test]
    fn comments_do_not_hide_text_literals() {
        let function = parse_function("def f()\n  return \"a#b\" # note\nend\n").expect("parses");
        assert_eq!(
            function.body,
            vec![Stmt::Return(Expr::Lit(Value::Sym("a#b".to_owned())))]
        );
    }

    #[test]
    fn arithmetic_binds_as_usual() {
        let expr = parse_expression("a - b * c").expect("parses");
        assert!(
            matches!(expr, Expr::Bin(BinOp::Sub, _, right) if matches!(*right, Expr::Bin(BinOp::Mul, _, _)))
        );
        assert_eq!(
            parse_expression("1.5").expect("parses"),
            Expr::Lit(Value::Num(1.5))
        );
        assert!(
            parse_expression("1.").is_err(),
            "a bare trailing point is not a number"
        );
    }

    #[test]
    fn precedence_puts_comparison_above_boolean_operators() {
        let expr = parse_expression("a == b or not c and d").expect("parses");
        assert!(matches!(expr, Expr::Bin(BinOp::Or, _, _)));
    }
}
