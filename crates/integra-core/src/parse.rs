//! Lectura de lo que se escribe en una celda.
//!
//! Sintaxis compatible con la de Maxima (`x: 3`, `f(x) := x^2`, `%pi`, `%e`, `%i`,
//! `;` muestra el resultado y `$` lo oculta) y más cómoda:
//! - multiplicación implícita: `2x`, `3(x+1)`, `(x+1)(x-1)`, `2 pi`;
//! - un salto de línea separa órdenes como un `;` (salvo dentro de paréntesis o si la
//!   línea siguiente empieza por un operador como `+` o `*`);
//! - símbolos: `π`, `∞`, `√`, `²`, `³`, `·`, `×`, `÷`, `≤`, `≥`, `≠`;
//! - `|x|` es el valor absoluto.
//!
//! El árbol que sale no está simplificado: lo simplifica la evaluación, que respeta el
//! orden de los factores (el producto de matrices no es conmutativo).

use crate::expr::{Expr, Rel};
use crate::num::Num;

#[derive(Clone, Debug, PartialEq)]
pub struct ParseError {
    pub msg: String,
    /// Posición (en caracteres) donde se ha visto el error.
    pub pos: usize,
}

/// Una orden de la celda y si se muestra su resultado.
#[derive(Clone, Debug, PartialEq)]
pub struct Statement {
    pub expr: Expr,
    pub show: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(Num),
    Ident(String),
    Str(String),
    Op(&'static str),
    Newline,
    End,
}

#[derive(Clone, Debug)]
struct Token {
    tok: Tok,
    pos: usize,
}

fn err<T>(msg: impl Into<String>, pos: usize) -> Result<T, ParseError> {
    Err(ParseError { msg: msg.into(), pos })
}

const OPS: [&str; 32] = [
    ":=", "^^", "**", "<=", ">=", "!=", "/=", "#", "+", "-", "*", "/", "^", "(", ")", "[", "]", ",", ";", "$", ":", "=", "<", ">", "!", "'", ".", "|", "√", "{", "}", "%",
];

/// ¿La celda está escrita como en Maxima (acaba en «;» o «$»)? Entonces una línea que
/// empieza por «-» continúa la anterior, como en Maxima.
fn maxima_style(src: &str) -> bool {
    let mut s = src.trim_end();
    // Quita un comentario final /* … */
    while s.ends_with("*/") {
        match s.rfind("/*") {
            Some(i) => s = s[..i].trim_end(),
            None => break,
        }
    }
    s.ends_with(';') || s.ends_with('$')
}

fn tokenize(src: &str) -> Result<Vec<Token>, ParseError> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    let mut depth: i32 = 0;
    while i < chars.len() {
        let c = chars[i];
        let start = i;
        // Comentarios /* … */
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            let mut j = i + 2;
            while j + 1 < chars.len() && !(chars[j] == '*' && chars[j + 1] == '/') {
                j += 1;
            }
            i = (j + 2).min(chars.len());
            continue;
        }
        if c == '\n' {
            if depth <= 0 {
                out.push(Token { tok: Tok::Newline, pos: i });
            }
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && chars.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let mut j = i;
            while j < chars.len() && chars[j].is_ascii_digit() {
                j += 1;
            }
            let mut is_float = false;
            if j < chars.len() && chars[j] == '.' && chars.get(j + 1).is_none_or(|d| d.is_ascii_digit() || !d.is_alphabetic()) {
                // «2.» también es un decimal; «2.x» no (sería 2·x… se deja al punto).
                if chars.get(j + 1).is_some_and(|d| d.is_ascii_digit()) || chars.get(j + 1).is_none_or(|d| !d.is_alphanumeric() && *d != '(') {
                    is_float = true;
                    j += 1;
                    while j < chars.len() && chars[j].is_ascii_digit() {
                        j += 1;
                    }
                }
            }
            // Exponente: 1e5, 2.5E-3 (pero «2e» o «2ex» es 2·e…)
            if j < chars.len() && (chars[j] == 'e' || chars[j] == 'E') {
                let k = j + 1;
                let k2 = if k < chars.len() && (chars[k] == '+' || chars[k] == '-') { k + 1 } else { k };
                if k2 < chars.len() && chars[k2].is_ascii_digit() {
                    let mut m = k2;
                    while m < chars.len() && chars[m].is_ascii_digit() {
                        m += 1;
                    }
                    if m >= chars.len() || !chars[m].is_alphabetic() {
                        is_float = true;
                        j = m;
                    }
                }
            }
            // «1.5.2»: antes se leía 1.5 · 0.2.
            if is_float && j < chars.len() && chars[j] == '.' && chars.get(j + 1).is_some_and(|d| d.is_ascii_digit()) {
                return err("número mal escrito: tiene dos puntos decimales".to_string(), j);
            }
            let text: String = chars[i..j].iter().collect();
            let num = if is_float {
                match text.parse::<f64>() {
                    Ok(f) => Num::Float(f),
                    Err(_) => return err(format!("número mal escrito: «{text}»"), i),
                }
            } else {
                match text.parse::<num_bigint::BigInt>() {
                    Ok(n) => Num::big(n),
                    Err(_) => return err(format!("número mal escrito: «{text}»"), i),
                }
            };
            out.push(Token { tok: Tok::Num(num), pos: start });
            i = j;
            continue;
        }
        if c.is_alphabetic() || c == '_' || (c == '%' && chars.get(i + 1).is_some_and(|d| d.is_alphanumeric())) {
            let mut j = i + 1;
            while j < chars.len() && ((chars[j].is_alphanumeric() && !"²³¹⁰".contains(chars[j])) || chars[j] == '_') {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect();
            let word = match word.as_str() {
                "%pi" | "π" => "pi".to_string(),
                "%e" => "e".to_string(),
                "%i" => "i".to_string(),
                "∞" | "infinity" | "infinito" | "oo" => "inf".to_string(),
                "%phi" => "phi".to_string(),
                "%gamma" => "gamma_euler".to_string(),
                "%catalan" => "catalan".to_string(),
                _ => word,
            };
            out.push(Token { tok: Tok::Ident(word), pos: start });
            i = j;
            continue;
        }
        if c == '"' {
            let mut j = i + 1;
            let mut s = String::new();
            while j < chars.len() && chars[j] != '"' {
                if chars[j] == '\\' && j + 1 < chars.len() {
                    j += 1;
                }
                s.push(chars[j]);
                j += 1;
            }
            if j >= chars.len() {
                return err("falta cerrar las comillas", i);
            }
            out.push(Token { tok: Tok::Str(s), pos: start });
            i = j + 1;
            continue;
        }
        // Símbolos de un carácter que equivalen a otros
        let mapped: Option<&'static str> = match c {
            '·' | '×' | '⋅' => Some("*"),
            '÷' => Some("/"),
            '−' | '–' => Some("-"),
            '≤' => Some("<="),
            '≥' => Some(">="),
            '≠' => Some("!="),
            '∞' => {
                out.push(Token { tok: Tok::Ident("inf".into()), pos: start });
                i += 1;
                continue;
            }
            'π' => {
                out.push(Token { tok: Tok::Ident("pi".into()), pos: start });
                i += 1;
                continue;
            }
            '²' | '³' => {
                out.push(Token { tok: Tok::Op("^"), pos: start });
                out.push(Token { tok: Tok::Num(Num::int(if c == '²' { 2 } else { 3 })), pos: start });
                i += 1;
                continue;
            }
            _ => None,
        };
        if let Some(op) = mapped {
            out.push(Token { tok: Tok::Op(op), pos: start });
            i += 1;
            continue;
        }
        let rest: String = chars[i..(i + 2).min(chars.len())].iter().collect();
        let op = OPS.iter().find(|op| rest.starts_with(*op));
        match op {
            Some(op) => {
                match *op {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => depth -= 1,
                    _ => {}
                }
                out.push(Token { tok: Tok::Op(op), pos: start });
                i += op.chars().count();
            }
            None => return err(format!("no se entiende el carácter «{c}»"), i),
        }
    }
    out.push(Token { tok: Tok::End, pos: chars.len() });
    Ok(out)
}

struct Parser {
    toks: Vec<Token>,
    at: usize,
    /// Profundidad de barras de valor absoluto abiertas.
    bars: u32,
    /// Celda al estilo de Maxima (ver `maxima_style`).
    strict: bool,
}

fn op_is(t: &Tok, s: &str) -> bool {
    matches!(t, Tok::Op(o) if *o == s)
}

/// Palabras de control que cortan una expresión.
fn is_keyword(w: &str) -> bool {
    matches!(w, "and" | "or" | "then" | "else" | "elseif" | "not" | "do" | "thru" | "step" | "while" | "unless" | "in" | "next" | "from")
}

/// Operadores que, al empezar una línea, continúan la orden de la línea anterior.
fn continues(t: &Tok) -> bool {
    match t {
        Tok::Op(o) => matches!(*o, "+" | "*" | "/" | "^" | "**" | "=" | "<" | ">" | "<=" | ">=" | "!=" | "/=" | "#" | ")" | "]" | ","),
        Tok::Ident(w) => is_keyword(w) && w != "not",
        _ => false,
    }
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.at].tok
    }

    fn pos(&self) -> usize {
        self.toks[self.at].pos
    }

    /// Mira el siguiente operador saltando saltos de línea si la línea siguiente
    /// continúa la expresión.
    fn peek_op(&mut self) -> Tok {
        let mut j = self.at;
        while matches!(self.toks[j].tok, Tok::Newline) {
            j += 1;
        }
        if j != self.at && (continues(&self.toks[j].tok) || (self.strict && op_is(&self.toks[j].tok, "-"))) {
            self.at = j;
        }
        self.peek().clone()
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek(), Tok::Newline) {
            self.at += 1;
        }
    }

    fn bump(&mut self) -> Tok {
        let t = self.toks[self.at].tok.clone();
        if !matches!(t, Tok::End) {
            self.at += 1;
        }
        t
    }

    fn expect(&mut self, s: &str) -> Result<(), ParseError> {
        self.skip_newlines();
        if op_is(self.peek(), s) {
            self.bump();
            Ok(())
        } else {
            let what = match self.peek() {
                Tok::End => "el final".to_string(),
                Tok::Op(o) => format!("«{o}»"),
                Tok::Ident(w) => format!("«{w}»"),
                Tok::Num(n) => format!("«{n}»"),
                Tok::Str(s) => format!("«\"{s}\"»"),
                Tok::Newline => "un salto de línea".to_string(),
            };
            err(format!("se esperaba «{s}» y hay {what}"), self.pos())
        }
    }

    fn statements(&mut self) -> Result<Vec<Statement>, ParseError> {
        let mut out = Vec::new();
        loop {
            while matches!(self.peek(), Tok::Newline) || op_is(self.peek(), ";") || op_is(self.peek(), "$") {
                self.bump();
            }
            if matches!(self.peek(), Tok::End) {
                break;
            }
            let mut expr = self.expr()?;
            // «expr, numer» o «expr, x = 2» en una orden: como ev(expr, …) en Maxima.
            if op_is(self.peek(), ",") {
                let mut args = vec![expr];
                while op_is(self.peek(), ",") {
                    self.bump();
                    args.push(self.expr()?);
                }
                expr = Expr::fun("ev", args);
            }
            let show = match self.peek() {
                Tok::Op(";") => {
                    self.bump();
                    true
                }
                Tok::Op("$") => {
                    self.bump();
                    false
                }
                Tok::Newline | Tok::End => true,
                Tok::Op(")") => return err("sobra un «)»", self.pos()),
                Tok::Op("]") => return err("sobra un «]»", self.pos()),
                _ => return err("falta un operador o un «;» entre dos expresiones", self.pos()),
            };
            out.push(Statement { expr, show });
        }
        Ok(out)
    }

    fn expr(&mut self) -> Result<Expr, ParseError> {
        let lhs = self.or()?;
        match self.peek_op() {
            Tok::Op(":") => {
                let p = self.pos();
                self.bump();
                self.skip_newlines();
                let rhs = self.expr()?;
                match &lhs {
                    Expr::Sym(_) => Ok(Expr::fun("assign", vec![lhs, rhs])),
                    Expr::Fun(n, a) if n == "index" => Ok(Expr::fun("assign_index", vec![a[0].clone(), Expr::List(a[1..].to_vec()), rhs])),
                    _ => err("a la izquierda de «:» tiene que ir un nombre de variable", p),
                }
            }
            Tok::Op(":=") => {
                let p = self.pos();
                self.bump();
                self.skip_newlines();
                let rhs = self.expr()?;
                match &lhs {
                    Expr::Sym(_) => Ok(Expr::fun("assign", vec![lhs, rhs])),
                    Expr::Fun(_, args) if args.iter().all(|a| matches!(a, Expr::Sym(_))) => Ok(Expr::fun(":=", vec![lhs, rhs])),
                    _ => err("para definir una función escribe por ejemplo f(x) := x^2", p),
                }
            }
            _ => Ok(lhs),
        }
    }

    fn or(&mut self) -> Result<Expr, ParseError> {
        let mut a = self.and()?;
        while matches!(self.peek_op(), Tok::Ident(ref w) if w == "or") {
            self.bump();
            self.skip_newlines();
            let b = self.and()?;
            a = Expr::fun("or", vec![a, b]);
        }
        Ok(a)
    }

    fn and(&mut self) -> Result<Expr, ParseError> {
        let mut a = self.not()?;
        while matches!(self.peek_op(), Tok::Ident(ref w) if w == "and") {
            self.bump();
            self.skip_newlines();
            let b = self.not()?;
            a = Expr::fun("and", vec![a, b]);
        }
        Ok(a)
    }

    fn not(&mut self) -> Result<Expr, ParseError> {
        if matches!(self.peek(), Tok::Ident(w) if w == "not") {
            self.bump();
            let a = self.not()?;
            return Ok(Expr::fun("not", vec![a]));
        }
        self.relation()
    }

    fn relation(&mut self) -> Result<Expr, ParseError> {
        let a = self.sum()?;
        let rel = match self.peek_op() {
            Tok::Op("=") => Rel::Eq,
            Tok::Op("!=") | Tok::Op("/=") | Tok::Op("#") => Rel::Ne,
            Tok::Op("<") => Rel::Lt,
            Tok::Op("<=") => Rel::Le,
            Tok::Op(">") => Rel::Gt,
            Tok::Op(">=") => Rel::Ge,
            _ => return Ok(a),
        };
        self.bump();
        self.skip_newlines();
        let b = self.sum()?;
        Ok(Expr::Rel(rel, Box::new(a), Box::new(b)))
    }

    fn sum(&mut self) -> Result<Expr, ParseError> {
        let first = self.term()?;
        let mut terms = vec![first];
        loop {
            match self.peek_op() {
                Tok::Op("+") => {
                    self.bump();
                    self.skip_newlines();
                    terms.push(self.term()?);
                }
                Tok::Op("-") => {
                    self.bump();
                    self.skip_newlines();
                    let t = self.term()?;
                    terms.push(negate(t));
                }
                _ => break,
            }
        }
        Ok(if terms.len() == 1 { terms.pop().unwrap_or(Expr::int(0)) } else { Expr::Add(terms) })
    }

    /// ¿Empieza aquí un operando pegado al anterior (multiplicación implícita)?
    fn starts_operand(&self) -> bool {
        match self.peek() {
            Tok::Num(_) => true,
            Tok::Ident(w) => !is_keyword(w),
            Tok::Op("(") | Tok::Op("√") => true,
            // Una barra abre un valor absoluto solo si no hay otro abierto.
            Tok::Op("|") => self.bars == 0,
            _ => false,
        }
    }

    fn term(&mut self) -> Result<Expr, ParseError> {
        let first = self.unary()?;
        let mut factors = vec![first];
        loop {
            match self.peek_op() {
                Tok::Op("*") => {
                    self.bump();
                    self.skip_newlines();
                    factors.push(self.unary()?);
                }
                Tok::Op("/") => {
                    self.bump();
                    self.skip_newlines();
                    let d = self.unary()?;
                    factors.push(Expr::Pow(Box::new(d), Box::new(Expr::int(-1))));
                }
                Tok::Op(".") => {
                    // Producto de matrices (como en Maxima).
                    self.bump();
                    self.skip_newlines();
                    let b = self.unary()?;
                    let a = if factors.len() == 1 { factors.pop().unwrap_or(Expr::int(1)) } else { Expr::Mul(std::mem::take(&mut factors)) };
                    factors = vec![Expr::fun("dot", vec![a, b])];
                }
                _ if self.starts_operand() => {
                    let f = self.power()?;
                    factors.push(f);
                }
                _ => break,
            }
        }
        Ok(if factors.len() == 1 { factors.pop().unwrap_or(Expr::int(1)) } else { Expr::Mul(factors) })
    }

    fn unary(&mut self) -> Result<Expr, ParseError> {
        self.skip_newlines();
        match self.peek() {
            Tok::Op("-") => {
                self.bump();
                let a = self.unary()?;
                Ok(negate(a))
            }
            Tok::Op("+") => {
                self.bump();
                self.unary()
            }
            _ => self.power(),
        }
    }

    fn power(&mut self) -> Result<Expr, ParseError> {
        let base = self.postfix()?;
        if matches!(self.peek(), Tok::Op("^^")) {
            self.bump();
            self.skip_newlines();
            let e = self.unary()?;
            return Ok(Expr::fun("matpow", vec![base, e]));
        }
        if matches!(self.peek(), Tok::Op("^") | Tok::Op("**")) {
            self.bump();
            self.skip_newlines();
            let e = self.unary()?; // derecha: 2^3^2 = 2^9; admite 2^-1
            return Ok(Expr::Pow(Box::new(base), Box::new(e)));
        }
        Ok(base)
    }

    fn postfix(&mut self) -> Result<Expr, ParseError> {
        let mut e = self.primary()?;
        loop {
            match self.peek() {
                Tok::Op("!") => {
                    self.bump();
                    e = Expr::fun("factorial", vec![e]);
                }
                Tok::Op("[") => {
                    self.bump();
                    let idx = self.args("]")?;
                    if idx.is_empty() {
                        return err("falta el índice entre corchetes", self.pos());
                    }
                    let mut a = vec![e];
                    a.extend(idx);
                    e = Expr::fun("index", a);
                }
                Tok::Op("(") if matches!(&e, Expr::Fun(f, _) if f == "lambda") => {
                    self.bump();
                    let a = self.args(")")?;
                    e = Expr::fun("§apply", vec![e, Expr::List(a)]);
                }
                _ => break,
            }
        }
        Ok(e)
    }

    fn args(&mut self, close: &str) -> Result<Vec<Expr>, ParseError> {
        let mut out = Vec::new();
        self.skip_newlines();
        if op_is(self.peek(), close) {
            self.bump();
            return Ok(out);
        }
        loop {
            self.skip_newlines();
            out.push(self.expr()?);
            self.skip_newlines();
            match self.peek() {
                Tok::Op(",") => {
                    self.bump();
                }
                Tok::Op(o) if *o == close => {
                    self.bump();
                    return Ok(out);
                }
                Tok::End => return err(format!("falta cerrar con «{close}»"), self.pos()),
                _ => return err(format!("se esperaba «,» o «{close}»"), self.pos()),
            }
        }
    }

    fn primary(&mut self) -> Result<Expr, ParseError> {
        self.skip_newlines();
        let pos = self.pos();
        match self.bump() {
            Tok::Num(n) => Ok(Expr::Num(n)),
            Tok::Str(s) => Ok(Expr::Str(s)),
            Tok::Ident(w) => {
                match w.as_str() {
                    "true" | "verdadero" => return Ok(Expr::Bool(true)),
                    "false" | "falso" => return Ok(Expr::Bool(false)),
                    "if" | "si" => return self.if_expr(),
                    "for" | "para" => return self.for_loop(),
                    "while" | "unless" | "mientras" => {
                        let negate = w == "unless";
                        let cond = self.expr()?;
                        self.keyword("do")?;
                        let body = self.expr()?;
                        let cond = if negate { Expr::fun("not", vec![cond]) } else { cond };
                        return Ok(Expr::fun("loop", vec![Expr::sym("§none"), Expr::sym("§none"), Expr::sym("§none"), Expr::sym("§none"), cond, body]));
                    }
                    _ => {}
                }
                // pi (2k − 1) es un producto: una constante no es una función.
                let constant = matches!(w.as_str(), "pi" | "%pi" | "π" | "%e" | "%i");
                if op_is(self.peek(), "(") && !constant {
                    self.bump();
                    let args = self.args(")")?;
                    return Ok(Expr::Fun(w, args));
                }
                Ok(Expr::Sym(w))
            }
            Tok::Op("(") => {
                // (a, b, c): se evalúan en orden y vale la última (como en Maxima).
                let items = self.args(")")?;
                match items.len() {
                    0 => err("los paréntesis están vacíos", pos),
                    1 => Ok(items.into_iter().next().unwrap_or(Expr::int(0))),
                    _ => Ok(Expr::fun("progn", items)),
                }
            }
            Tok::Op("[") => {
                let items = self.args("]")?;
                Ok(Expr::List(items))
            }
            Tok::Op("{") => {
                let items = self.args("}")?;
                Ok(Expr::fun("set", items))
            }
            Tok::Op("√") => {
                let a = self.power()?;
                Ok(Expr::fun("sqrt", vec![a]))
            }
            Tok::Op("|") => {
                self.bars += 1;
                let e = self.expr();
                self.bars -= 1;
                let e = e?;
                self.expect("|")?;
                Ok(Expr::fun("abs", vec![e]))
            }
            Tok::Op("'") => {
                // ''(…): se calcula ya, también dentro de una definición con := (Maxima)
                if matches!(self.peek(), Tok::Op("'")) {
                    self.bump();
                    let e = self.postfix()?;
                    return Ok(Expr::fun("§evnow", vec![e]));
                }
                // 'integrate(…) : forma sin evaluar
                let e = self.postfix()?;
                Ok(Expr::fun("quote", vec![e]))
            }
            Tok::Op("%") => Ok(Expr::sym("%")),
            Tok::End => err("la expresión está incompleta", pos),
            Tok::Newline => err("la expresión está incompleta", pos),
            Tok::Op(")") => err("sobra un «)» o falta lo que va antes", pos),
            Tok::Op(o) => err(format!("no se esperaba «{o}» aquí"), pos),
        }
    }

    fn if_expr(&mut self) -> Result<Expr, ParseError> {
        let cond = self.expr()?;
        self.skip_newlines();
        match self.bump() {
            Tok::Ident(w) if w == "then" || w == "entonces" => {}
            _ => return err("falta «then» después de la condición del «if»", self.pos()),
        }
        let a = self.expr()?;
        let save = self.at;
        self.skip_newlines();
        if matches!(self.peek(), Tok::Ident(w) if w == "elseif") {
            self.bump();
            let b = self.if_expr()?;
            return Ok(Expr::fun("if", vec![cond, a, b]));
        }
        if matches!(self.peek(), Tok::Ident(w) if w == "else" || w == "sino") {
            self.bump();
            let b = self.expr()?;
            return Ok(Expr::fun("if", vec![cond, a, b]));
        }
        self.at = save;
        Ok(Expr::fun("if", vec![cond, a]))
    }
}

impl Parser {
    fn keyword(&mut self, w: &str) -> Result<(), ParseError> {
        self.skip_newlines();
        match self.peek() {
            Tok::Ident(x) if x == w => {
                self.bump();
                Ok(())
            }
            _ => err(format!("falta «{w}»"), self.pos()),
        }
    }

    fn peek_word(&mut self) -> Option<String> {
        self.skip_newlines();
        match self.peek() {
            Tok::Ident(w) => Some(w.clone()),
            _ => None,
        }
    }

    /// for i: 1 thru 10 [step 2] do …   ·   for i: 0 while cond do …
    /// for x in lista do …               ·   for i from 1 thru n do …
    /// Se guarda como loop(var, desde, paso, hasta, condición, cuerpo) o
    /// for_in(var, lista, cuerpo).
    fn for_loop(&mut self) -> Result<Expr, ParseError> {
        let pos = self.pos();
        let var = match self.bump() {
            Tok::Ident(v) if !is_keyword(&v) => Expr::Sym(v),
            _ => return err("después de «for» va el nombre de la variable", pos),
        };
        let none = || Expr::sym("§none");
        if self.peek_word().as_deref() == Some("in") {
            self.bump();
            let list = self.expr()?;
            self.keyword("do")?;
            let body = self.expr()?;
            return Ok(Expr::fun("for_in", vec![var, list, body]));
        }
        let mut start = Expr::int(1);
        match self.peek() {
            Tok::Op(":") | Tok::Op("=") => {
                self.bump();
                start = self.sum()?;
            }
            Tok::Ident(w) if w == "from" => {
                self.bump();
                start = self.sum()?;
            }
            _ => {}
        }
        let (mut step, mut thru, mut cond) = (none(), none(), none());
        loop {
            match self.peek_word().as_deref() {
                Some("step") => {
                    self.bump();
                    step = self.sum()?;
                }
                Some("next") => {
                    self.bump();
                    let n = self.sum()?;
                    step = Expr::fun("§next", vec![n]);
                }
                Some("thru") => {
                    self.bump();
                    thru = self.sum()?;
                }
                Some("while") => {
                    self.bump();
                    cond = self.expr()?;
                }
                Some("unless") => {
                    self.bump();
                    let c = self.expr()?;
                    cond = Expr::fun("not", vec![c]);
                }
                Some("do") => {
                    self.bump();
                    break;
                }
                _ => return err("en un «for» falta «thru», «while» o «do»", self.pos()),
            }
        }
        let body = self.expr()?;
        Ok(Expr::fun("loop", vec![var, start, step, thru, cond, body]))
    }
}

fn negate(e: Expr) -> Expr {
    match e {
        Expr::Num(n) => Expr::Num(n.neg()),
        other => Expr::Mul(vec![Expr::int(-1), other]),
    }
}

/// Lee todas las órdenes de una celda.
pub fn parse(src: &str) -> Result<Vec<Statement>, ParseError> {
    let toks = tokenize(src)?;
    let mut p = Parser { toks, at: 0, bars: 0, strict: maxima_style(src) };
    p.statements()
}

/// Lee una sola expresión (para los asistentes y las pruebas).
pub fn parse_expr(src: &str) -> Result<Expr, ParseError> {
    let mut s = parse(src)?;
    match s.len() {
        1 => Ok(s.remove(0).expr),
        0 => err("no hay nada escrito", 0),
        _ => err("hay más de una orden", 0),
    }
}

/// Palabra (identificador) que termina justo en `cursor` (en caracteres): para el
/// autocompletado. Devuelve su inicio y el texto.
pub fn word_before(src: &str, cursor: usize) -> Option<(usize, String)> {
    let chars: Vec<char> = src.chars().collect();
    let end = cursor.min(chars.len());
    let mut start = end;
    while start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_' || chars[start - 1] == '%') {
        start -= 1;
    }
    if start == end || chars[start].is_ascii_digit() {
        return None;
    }
    Some((start, chars[start..end].iter().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> Expr {
        parse_expr(s).unwrap_or_else(|e| panic!("{s}: {}", e.msg))
    }

    #[test]
    fn precedencias() {
        let x = Expr::sym("x");
        // -x^2 = -(x^2)
        assert_eq!(p("-x^2"), Expr::Mul(vec![Expr::int(-1), Expr::Pow(Box::new(x.clone()), Box::new(Expr::int(2)))]));
        // 2^3^2 = 2^(3^2)
        assert_eq!(p("2^3^2"), Expr::Pow(Box::new(Expr::int(2)), Box::new(Expr::Pow(Box::new(Expr::int(3)), Box::new(Expr::int(2))))));
        // 2x^2 = 2·x²
        assert_eq!(p("2x^2"), Expr::Mul(vec![Expr::int(2), Expr::Pow(Box::new(x.clone()), Box::new(Expr::int(2)))]));
        assert_eq!(p("2^-1"), Expr::Pow(Box::new(Expr::int(2)), Box::new(Expr::int(-1))));
    }

    #[test]
    fn sintaxis_de_maxima_y_comoda() {
        assert_eq!(p("%pi"), Expr::pi());
        assert_eq!(p("π"), Expr::pi());
        assert!(matches!(p("a: 3"), Expr::Fun(ref n, _) if n == "assign"));
        assert!(matches!(p("f(x) := x^2"), Expr::Fun(ref n, _) if n == ":="));
        assert!(matches!(p("x^2 = 4"), Expr::Rel(Rel::Eq, _, _)));
        assert_eq!(p("x²"), Expr::Pow(Box::new(Expr::sym("x")), Box::new(Expr::int(2))));
        assert!(matches!(p("|x - 1|"), Expr::Fun(ref n, _) if n == "abs"));
        assert!(matches!(p("5!"), Expr::Fun(ref n, _) if n == "factorial"));
        assert!(matches!(p("(x+1)(x-1)"), Expr::Mul(ref v) if v.len() == 2));
        assert!(matches!(p("1.5e3"), Expr::Num(Num::Float(f)) if f == 1500.0));
        assert!(matches!(p("2e"), Expr::Mul(_)));
    }

    #[test]
    fn varias_ordenes() {
        let s = parse("a: 3$\nb: 4\na + b;").unwrap();
        assert_eq!(s.len(), 3);
        assert!(!s[0].show && s[1].show && s[2].show);
        // Una línea que empieza por «+» continúa la anterior.
        let s = parse("1\n+ 2").unwrap();
        assert_eq!(s.len(), 1);
        // Dentro de paréntesis los saltos de línea no cuentan.
        let s = parse("f(1,\n 2)").unwrap();
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn programas_como_en_maxima() {
        let src = "block(\n[a:1,b:2,x],\nfor n:0 thru 10 do\n(\nx:(a+b)/2,\nif f(x)=0 then (print(\"exacta\",x),break)\nelse if f(a)*f(x)<0 then b:x\nelse a:x\n));";
        let s = parse(src).unwrap();
        assert_eq!(s.len(), 1);
        // En modo Maxima un salto de línea no corta la orden.
        let s = parse("f(x):=\nx^2\n- 1;\nf(2);").unwrap();
        assert_eq!(s.len(), 2);
        let s = parse("float(%), numer;").unwrap();
        assert!(matches!(s[0].expr, Expr::Fun(ref n, _) if n == "ev"));
        assert!(matches!(p("for x in [1, 2] do print(x)"), Expr::Fun(ref n, _) if n == "for_in"));
        assert!(matches!(p("while x < 3 do x: x + 1"), Expr::Fun(ref n, _) if n == "loop"));
    }

    #[test]
    fn errores_en_espanol() {
        assert!(parse("(1 + 2").unwrap_err().msg.contains("«)»"));
        assert!(parse("1 +").is_err());
        assert!(parse("3 @ 4").unwrap_err().msg.contains("carácter"));
    }

    #[test]
    fn palabra_para_autocompletar() {
        assert_eq!(word_before("integ", 5), Some((0, "integ".into())));
        assert_eq!(word_before("2 + sin", 7), Some((4, "sin".into())));
        assert_eq!(word_before("2 + ", 4), None);
    }
}
