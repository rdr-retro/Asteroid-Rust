//! Syntax tree for classic scripts. Never execute while parsing an expression.
use std::rc::Rc;
type Parse<T> = Result<T, usize>;
pub(super) type Tree = Rc<Node>;
#[derive(Debug)]
pub(super) enum Node {
    Empty,
    Block(Vec<Tree>),
    Name(String),
    Text(String),
    Pattern(String),
    Num(f64),
    Object(Vec<(String, Tree)>),
    Array(Vec<Tree>),
    Fn(
        String,
        Vec<String>,
        Tree,
        bool,
        Rc<str>,
        std::ops::Range<usize>,
    ),
    Get(Tree, Tree),
    Call(Tree, Vec<Tree>),
    Unary(String, Tree),
    Binary(String, Tree, Tree),
    Cond(Tree, Tree, Tree),
    Decl(String, Vec<(String, Tree)>),
    Return(Tree),
    Throw(Tree),
    Loop(Tree, Tree, Tree, Tree),
    Do(Tree, Tree),
    Label(String, Tree),
    Break(String),
    Continue,
    ForIn(String, Tree, Tree),
    Switch(Tree, Vec<(Option<Tree>, Vec<Tree>)>),
    Try(Tree, String, Tree, Tree),
}
use Node::*;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Id,
    String,
    Number,
    Punct,
    Regex,
    End,
}
struct Token {
    kind: Kind,
    text: String,
    offset: usize,
    newline: bool,
}

fn quoted(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, delimiter: char) -> Option<String> {
    let mut result = Vec::new();
    while let Some(mut c) = chars.next() {
        if c == delimiter {
            return Some(String::from_utf16_lossy(&result));
        }
        if c == '\n' || c == '\r' {
            return None;
        }
        if c == '\\' {
            c = match chars.next()? {
                '\n' => continue,
                '\r' => {
                    chars.next_if_eq(&'\n');
                    continue;
                }
                't' => '\t',
                'n' => '\n',
                'b' => '\u{8}',
                'f' => '\u{c}',
                'r' => '\r',
                'v' => '\u{b}',
                '0' => '\0',
                x @ ('x' | 'u') => {
                    let mut code = 0;
                    for _ in 0..if x == 'x' { 2 } else { 4 } {
                        code = code * 16 + chars.next()?.to_digit(16)?;
                    }
                    result.push(code as u16);
                    continue;
                }
                x => x,
            }
        }
        result.extend_from_slice(c.encode_utf16(&mut [0; 2]));
    }
    None
}

fn tokenize(source: &str) -> Parse<Vec<Token>> {
    let mut s = source;
    let mut out = vec![];
    let mut newline = false;
    loop {
        let before = s;
        s = s.trim_start();
        newline |= before[..before.len() - s.len()].contains(['\r', '\n']);
        let offset = source.len() - s.len();
        if out.len() >= 50000 {
            return Err(offset);
        }
        let Some(c) = s.chars().next() else {
            out.push(Token {
                kind: Kind::End,
                text: String::new(),
                offset,
                newline,
            });
            return Ok(out);
        };
        if s.starts_with("//") {
            s = s.find(['\r', '\n']).map_or("", |i| &s[i..]);
            newline = true;
            continue;
        }
        if let Some(t) = s.strip_prefix("/*") {
            let (comment, tail) = t.split_once("*/").ok_or(offset)?;
            newline |= comment.contains(['\r', '\n']);
            s = tail;
            continue;
        }
        let regex_context = out.last().is_none_or(|t| match t.kind {
            Kind::Punct => !matches!(t.text.as_str(), ")" | "]" | "}" | "++" | "--"),
            Kind::Id => matches!(
                t.text.as_str(),
                "return" | "throw" | "case" | "typeof" | "void"
            ),
            _ => false,
        });
        let (kind, n) = if c == '/' && regex_context {
            let mut in_set = false;
            let mut escaped = false;
            let mut end = None;
            for (i, ch) in s.char_indices().skip(1) {
                if matches!(ch, '\r' | '\n') {
                    return Err(offset);
                }
                if escaped {
                    escaped = false;
                    continue;
                }
                match ch {
                    '\\' => escaped = true,
                    '[' => in_set = true,
                    ']' => in_set = false,
                    '/' if !in_set => {
                        end = Some(i + 1);
                        break;
                    }
                    _ => {}
                }
            }
            let n = end.ok_or(offset)?;
            (
                Kind::Regex,
                n + s[n..].bytes().take_while(u8::is_ascii_alphabetic).count(),
            )
        } else if c == '\'' || c == '"' {
            let mut chars = s[1..].chars().peekable();
            let text = quoted(&mut chars, c).ok_or(offset)?;
            // Scan the source length separately from the decoded UTF-16 value.
            let mut escape = false;
            let end = s[1..]
                .char_indices()
                .find(|&(_, ch)| {
                    if escape {
                        escape = false;
                        return false;
                    }
                    if ch == '\\' {
                        escape = true;
                    }
                    ch == c
                })
                .ok_or(offset)?
                .0
                + 2;
            out.push(Token {
                kind: Kind::String,
                text,
                offset,
                newline,
            });
            newline = false;
            s = &s[end..];
            continue;
        } else if c.is_alphabetic() || c == '_' || c == '$' {
            (
                Kind::Id,
                s.find(|v: char| !(v.is_alphanumeric() || v == '_' || v == '$'))
                    .unwrap_or(s.len()),
            )
        } else if c.is_ascii_digit()
            || c == '.' && s.as_bytes().get(1).is_some_and(u8::is_ascii_digit)
        {
            let mut n = 0;
            let b = s.as_bytes();
            if s.starts_with("0x") || s.starts_with("0X") {
                n = 2;
                while b.get(n).is_some_and(u8::is_ascii_hexdigit) {
                    n += 1;
                }
            } else {
                while b.get(n).is_some_and(u8::is_ascii_digit) {
                    n += 1;
                }
                if b.get(n) == Some(&b'.') {
                    n += 1;
                    while b.get(n).is_some_and(u8::is_ascii_digit) {
                        n += 1;
                    }
                }
                if matches!(b.get(n), Some(b'e' | b'E')) {
                    n += 1;
                    if matches!(b.get(n), Some(b'+' | b'-')) {
                        n += 1;
                    }
                    while b.get(n).is_some_and(u8::is_ascii_digit) {
                        n += 1;
                    }
                }
            }
            (Kind::Number, n)
        } else {
            let op = [
                ">>>=", "===", "!==", ">>>", "<<=", ">>=", "**=", "=>", "&&", "||", "??", "==",
                "!=", "<=", ">=", "++", "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<",
                ">>", "**",
            ]
            .into_iter()
            .find(|x| s.starts_with(x));
            (Kind::Punct, op.map_or(c.len_utf8(), str::len))
        };
        out.push(Token {
            kind,
            text: s[..n].into(),
            offset,
            newline,
        });
        newline = false;
        s = &s[n..];
    }
}

struct Parser {
    source: Rc<str>,
    tokens: Vec<Token>,
    i: usize,
    depth: usize,
}
pub(super) fn parse(s: &str) -> Parse<Tree> {
    let mut p = Parser {
        source: Rc::from(s),
        tokens: tokenize(s)?,
        i: 0,
        depth: 0,
    };
    let mut body = vec![];
    while p.t().kind != Kind::End {
        body.push(p.statement()?);
    }
    Ok(Rc::new(Block(body)))
}

impl Parser {
    fn t(&self) -> &Token {
        &self.tokens[self.i]
    }
    fn op(&self) -> &str {
        if matches!(self.t().kind, Kind::Id | Kind::Punct) {
            &self.t().text
        } else {
            ""
        }
    }
    fn eat(&mut self, op: &str) -> bool {
        if self.op() == op {
            self.i += 1;
            true
        } else {
            false
        }
    }
    fn need(&mut self, op: &str) -> Parse<()> {
        if self.eat(op) {
            Ok(())
        } else {
            Err(self.t().offset)
        }
    }
    fn id(&mut self) -> Parse<String> {
        if self.t().kind != Kind::Id {
            return Err(self.t().offset);
        }
        self.i += 1;
        Ok(self.tokens[self.i - 1].text.clone())
    }
    fn end(&mut self) -> Parse<()> {
        if self.eat(";") || self.t().newline || self.op() == "}" || self.t().kind == Kind::End {
            Ok(())
        } else {
            Err(self.t().offset)
        }
    }
    fn enter(&mut self) -> Parse<()> {
        if self.depth >= 192 {
            return Err(self.t().offset);
        }
        self.depth += 1;
        Ok(())
    }
    fn statement(&mut self) -> Parse<Tree> {
        self.enter()?;
        let node = self.stmt()?;
        self.depth -= 1;
        Ok(node)
    }
    fn block(&mut self) -> Parse<Tree> {
        if self.op() != "{" {
            return Err(self.t().offset);
        }
        self.statement()
    }
    fn declarations(&mut self) -> Parse<Node> {
        let kind = self.id()?;
        let mut entries = vec![];
        loop {
            let k = self.id()?;
            let value = if self.eat("=") {
                self.expr(2)?
            } else if kind == "const" {
                return Err(self.t().offset);
            } else {
                Rc::new(Empty)
            };
            entries.push((k, value));
            if !self.eat(",") {
                break;
            }
        }
        Ok(Decl(kind, entries))
    }
    fn stmt(&mut self) -> Parse<Tree> {
        if self.t().kind == Kind::Id
            && self.tokens[self.i + 1].text == ":"
            && self.tokens[self.i + 1].kind == Kind::Punct
        {
            let label = self.id()?;
            self.need(":")?;
            return Ok(Rc::new(Label(label, self.statement()?)));
        }
        if self.eat("switch") {
            self.need("(")?;
            let value = self.expr(1)?;
            self.need(")")?;
            self.need("{")?;
            let mut cases = Vec::new();
            while !self.eat("}") {
                let key = if self.eat("default") {
                    None
                } else {
                    self.need("case")?;
                    Some(self.expr(1)?)
                };
                self.need(":")?;
                let mut statements = vec![];
                while !matches!(self.op(), "case" | "default" | "}") {
                    statements.push(self.statement()?);
                }
                cases.push((key, statements));
            }
            return Ok(Rc::new(Switch(value, cases)));
        }
        if self.eat(";") {
            return Ok(Rc::new(Empty));
        }
        if self.eat("{") {
            let mut body = vec![];
            while !self.eat("}") {
                body.push(self.statement()?);
            }
            return Ok(Rc::new(Block(body)));
        }
        if self.eat("function") {
            let name = self.id()?;
            let fun = self.function(name.clone(), self.tokens[self.i - 2].offset)?;
            return Ok(Rc::new(Decl("function".into(), vec![(name, fun)])));
        }
        if self.eat("if") {
            self.need("(")?;
            let cond = self.expr(1)?;
            self.need(")")?;
            let yes = self.statement()?;
            let no = if self.eat("else") {
                self.statement()?
            } else {
                Rc::new(Empty)
            };
            return Ok(Rc::new(Cond(cond, yes, no)));
        }
        if self.eat("try") {
            let body = self.block()?;
            let (name, catch) = if self.eat("catch") {
                self.need("(")?;
                let k = self.id()?;
                self.need(")")?;
                (k, self.block()?)
            } else {
                (String::new(), Rc::new(Empty))
            };
            let finally = if self.eat("finally") {
                self.block()?
            } else if name.is_empty() {
                return Err(self.t().offset);
            } else {
                Rc::new(Empty)
            };
            return Ok(Rc::new(Try(body, name, catch, finally)));
        }
        if self.eat("do") {
            let body = self.statement()?;
            self.need("while")?;
            self.need("(")?;
            let cond = self.expr(1)?;
            self.need(")")?;
            self.eat(";");
            return Ok(Rc::new(Do(body, cond)));
        }
        let for_loop = self.eat("for");
        if for_loop || self.eat("while") {
            self.need("(")?;
            if for_loop {
                let save = self.i;
                if matches!(self.op(), "var" | "let" | "const") {
                    self.i += 1
                }
                if let Ok(name) = self.id() {
                    if self.eat("in") {
                        let object = self.expr(1)?;
                        self.need(")")?;
                        return Ok(Rc::new(ForIn(name, object, self.statement()?)));
                    }
                }
                self.i = save;
            }
            let init = if !for_loop || self.op() == ";" {
                Rc::new(Empty)
            } else if matches!(self.op(), "var" | "let" | "const") {
                Rc::new(self.declarations()?)
            } else {
                self.expr(1)?
            };
            if for_loop {
                self.need(";")?;
            }
            let cond = if for_loop && self.op() == ";" {
                Rc::new(Num(1.))
            } else {
                self.expr(1)?
            };
            if for_loop {
                self.need(";")?;
            }
            let next = if !for_loop || self.op() == ")" {
                Rc::new(Empty)
            } else {
                self.expr(1)?
            };
            self.need(")")?;
            return Ok(Rc::new(Loop(init, cond, next, self.statement()?)));
        }
        let st = if matches!(self.op(), "const" | "var" | "let") {
            self.declarations()?
        } else if self.eat("return") {
            Return(
                if self.t().newline || matches!(self.op(), ";" | "}") || self.t().kind == Kind::End
                {
                    Rc::new(Empty)
                } else {
                    self.expr(1)?
                },
            )
        } else if self.eat("throw") {
            Throw(self.expr(1)?)
        } else if self.eat("break") {
            Break(if self.t().kind == Kind::Id && !self.t().newline {
                self.id()?
            } else {
                String::new()
            })
        } else if self.eat("continue") {
            Continue
        } else {
            let expr = self.expr(1)?;
            self.end()?;
            return Ok(expr);
        };
        self.end()?;
        Ok(Rc::new(st))
    }
    fn params(&mut self) -> Parse<Vec<String>> {
        let mut args = vec![];
        if !self.eat(")") {
            loop {
                args.push(self.id()?);
                if self.eat(")") {
                    break;
                }
                self.need(",")?;
            }
        }
        Ok(args)
    }
    fn function(&mut self, name: String, start: usize) -> Parse<Tree> {
        self.need("(")?;
        let params = self.params()?;
        let body = self.block()?;
        Ok(Rc::new(Fn(
            name,
            params,
            body,
            false,
            self.source.clone(),
            start..self.tokens[self.i - 1].offset + 1,
        )))
    }
    fn arrow(&mut self, params: Vec<String>, start: usize) -> Parse<Tree> {
        let body = if self.op() == "{" {
            self.block()?
        } else {
            Rc::new(Return(self.expr(2)?))
        };
        Ok(Rc::new(Fn(
            String::new(),
            params,
            body,
            true,
            self.source.clone(),
            start..self.t().offset,
        )))
    }
    fn atom(&mut self) -> Parse<Tree> {
        let start = self.t().offset;
        if self.eat("(") {
            let save = self.i;
            if let Ok(params) = self.params() {
                if self.eat("=>") {
                    return self.arrow(params, start);
                }
            }
            self.i = save;
            let x = self.expr(1)?;
            self.need(")")?;
            return Ok(x);
        }
        if self.eat("function") {
            let name = if self.t().kind == Kind::Id {
                self.id()?
            } else {
                String::new()
            };
            return self.function(name, start);
        }
        if self.eat("[") {
            let mut elems = vec![];
            while !self.eat("]") {
                if self.eat(",") {
                    elems.push(Rc::new(Empty));
                    continue;
                }
                elems.push(self.expr(2)?);
                if self.eat("]") {
                    break;
                }
                self.need(",")?;
            }
            return Ok(Rc::new(Array(elems)));
        }
        if self.eat("{") {
            let mut fields = vec![];
            while !self.eat("}") {
                if !matches!(self.t().kind, Kind::Id | Kind::String | Kind::Number) {
                    return Err(self.t().offset);
                }
                let key = self.t().text.clone();
                self.i += 1;
                let val = if self.eat(":") {
                    self.expr(2)?
                } else {
                    Rc::new(Name(key.clone()))
                };
                fields.push((key, val));
                if self.eat("}") {
                    break;
                }
                self.need(",")?;
            }
            return Ok(Rc::new(Object(fields)));
        }
        if matches!(
            self.op(),
            "!" | "~" | "-" | "+" | "++" | "--" | "typeof" | "void" | "delete" | "new"
        ) {
            let op = self.op().to_owned();
            self.i += 1;
            let min = if op == "new" { 17 } else { 16 };
            return Ok(Rc::new(Unary(op, self.expr(min)?)));
        }
        let text = self.t().text.clone();
        let kind = self.t().kind;
        if kind == Kind::End {
            return Err(start);
        }
        self.i += 1;
        Ok(Rc::new(match kind {
            Kind::Number => Num(if text.starts_with("0x") || text.starts_with("0X") {
                u64::from_str_radix(&text[2..], 16).map_err(|_| start)? as f64
            } else {
                text.parse().map_err(|_| start)?
            }),
            Kind::String => Text(text),
            Kind::Regex => Pattern(text),
            Kind::Id if self.eat("=>") => return self.arrow(vec![text], start),
            Kind::Id => Name(text),
            _ => return Err(start),
        }))
    }
    fn expr(&mut self, min: u8) -> Parse<Tree> {
        self.enter()?;
        let mut x = self.atom()?;
        for _ in 0..96 {
            if self.eat(".") {
                x = Rc::new(Get(x, Rc::new(Text(self.id()?))));
                continue;
            }
            if self.eat("[") {
                let key = self.expr(1)?;
                self.need("]")?;
                x = Rc::new(Get(x, key));
                continue;
            }
            if self.eat("(") {
                let mut args = vec![];
                if !self.eat(")") {
                    loop {
                        args.push(self.expr(2)?);
                        if self.eat(")") {
                            break;
                        }
                        self.need(",")?;
                    }
                }
                x = Rc::new(Call(x, args));
                if min == 17 {
                    self.depth -= 1;
                    return Ok(x);
                }
                continue;
            }
            if !self.t().newline && matches!(self.op(), "++" | "--") {
                let op = format!("post{}", self.op());
                self.i += 1;
                x = Rc::new(Unary(op, x));
                continue;
            }
            let prec = match self.op() {
                "," => 1,
                "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "&=" | "|=" | "^=" | "<<=" | ">>="
                | ">>>=" => 2,
                "?" => 3,
                "||" | "??" => 4,
                "&&" => 5,
                "|" => 6,
                "^" => 7,
                "&" => 8,
                "==" | "!=" | "===" | "!==" => 9,
                "<" | ">" | "<=" | ">=" | "in" | "instanceof" => 10,
                "<<" | ">>" | ">>>" => 11,
                "+" | "-" => 12,
                "*" | "/" | "%" => 13,
                "**" => 14,
                _ => 0,
            };
            if prec < min {
                self.depth -= 1;
                return Ok(x);
            }
            let op = self.op().to_owned();
            self.i += 1;
            if op == "?" {
                let yes = self.expr(2)?;
                self.need(":")?;
                let no = self.expr(2)?;
                x = Rc::new(Cond(x, yes, no));
            } else {
                let rhs = self.expr(if matches!(prec, 2 | 14) {
                    prec
                } else {
                    prec + 1
                })?;
                x = Rc::new(Binary(op, x, rhs));
            }
        }
        Err(self.t().offset)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_expressions() {
        for script in [
            "(function(){var yes=false;(function(){yes&&run('a',2E3);}).call(this);})();",
            "function f(x){return x?{n:x+1}:null} const a=[1,2].map(n=>n*2);",
            "try { for(let n=0;n<3;n++) f(n) } catch(e) { throw e; }",
            r#"document.title='\u00f1' + "\x41"; // comment"#,
        ] {
            parse(script).unwrap();
        }
    }
    #[test]
    fn reject_invalid() {
        for script in [
            "if(x){",
            "/*",
            "let x=;",
            "x 'text'",
            "a(,)",
            "const x;",
            "function x( {",
        ] {
            assert!(parse(script).is_err(), "{script}");
        }
        assert!(parse(&"(".repeat(2000)).is_err());
    }
}
