//! Small checked integer expressions. No eval, arbitrary Python, files or subprocesses.
use alloc::{
    collections::BTreeMap,
    string::{String, ToString},
    vec::Vec,
};

struct Parser<'a, 'b> {
    tokens: &'a [&'a str],
    vars: &'b BTreeMap<&'a str, i64>,
}

impl Parser<'_, '_> {
    // ------------------------=
    // FUNC: take
    // DESC: Consume a single expected token.
    // ------------------=
    fn take(&mut self, token: &str) -> bool {
        if self.tokens.first() != Some(&token) {
            return false;
        }
        self.tokens = &self.tokens[1..];
        true
    }

    // ------------------------=
    // FUNC: expr
    // DESC: Trace precedence, parentheses, names and a constant-space integer range length.
    // ------------------=
    fn expr(&mut self, precedence: u8, depth: u8) -> Option<i64> {
        if depth > 16 {
            return None;
        }
        let mut a = if self.take("(") {
            let v = self.expr(0, depth + 1)?;
            if !self.take(")") {
                return None;
            }
            v
        } else if self.take("-") {
            self.expr(3, depth + 1)?.checked_neg()?
        } else if self.take("len") {
            if !self.take("(") || !self.take("range") || !self.take("(") {
                return None;
            }
            let mut start = 0;
            let mut stop = self.expr(0, depth + 1)?;
            let mut step = 1;
            if self.take(",") {
                start = stop;
                stop = self.expr(0, depth + 1)?;
                if self.take(",") {
                    step = self.expr(0, depth + 1)?;
                }
            }
            if !self.take(")") || !self.take(")") || step == 0 {
                return None;
            }
            let d = stop.checked_sub(start)?;
            if d.signum() != step.signum() {
                0
            } else {
                (d.checked_abs()? - 1) / step.checked_abs()? + 1
            }
        } else {
            let (&word, tail) = self.tokens.split_first()?;
            self.tokens = tail;
            word.parse::<i64>()
                .ok()
                .or_else(|| self.vars.get(word).copied())?
        };
        while let Some(&op) = self.tokens.first() {
            let p = match op {
                "+" | "-" => 1,
                "*" | "%" => 2,
                _ => break,
            };
            if p < precedence {
                break;
            }
            self.tokens = &self.tokens[1..];
            let b = self.expr(p + 1, depth + 1)?;
            a = match op {
                "+" => a.checked_add(b)?,
                "-" => a.checked_sub(b)?,
                "*" => a.checked_mul(b)?,
                "%" => {
                    let r = a.checked_rem(b)?;
                    if r != 0 && r.signum() != b.signum() {
                        r.checked_add(b)?
                    } else {
                        r
                    }
                }
                _ => return None,
            };
        }
        Some(a)
    }
}

// ------------------------=
// FUNC: evaluate
// DESC: Accept only an optional assignment sequence followed by one expression or print call.
// ------------------=
pub fn evaluate(input: &str) -> Option<i64> {
    if input.len() > 512 || !input.is_ascii() {
        return None;
    }
    let mut tokens = Vec::new();
    let mut tail = input.trim_end_matches('?').trim();
    while !tail.is_empty() {
        let n = tail
            .bytes()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == b'_')
            .count()
            .max(1);
        let (t, rest) = tail.split_at(n);
        tokens.push(t);
        tail = rest.trim_start();
    }
    let mut vars = BTreeMap::new();
    let mut slice = tokens.as_slice();
    while let [name, "=", rest @ ..] = slice {
        if !name.starts_with(|c: char| c.is_ascii_alphabetic())
            || matches!(*name, "print" | "len" | "range")
        {
            return None;
        }
        let mut parser = Parser {
            tokens: rest,
            vars: &vars,
        };
        let v = parser.expr(0, 0)?;
        if !parser.take(";") {
            return None;
        }
        slice = parser.tokens;
        vars.insert(*name, v);
    }
    let mut parser = Parser {
        tokens: slice,
        vars: &vars,
    };
    let print = parser.take("print");
    if print && !parser.take("(") {
        return None;
    }
    let result = parser.expr(0, 0)?;
    if print && !parser.take(")") {
        return None;
    }
    parser.tokens.is_empty().then_some(result)
}

// ------------------------=
// FUNC: infer
// DESC: Infer a unique positional correspondence, or an exact integral affine transformation.
// ------------------=
pub fn infer(question: &str) -> Option<String> {
    let q = question.to_lowercase();
    if let Some(answer) = crate::geometry::solve(&q).or_else(|| crate::quantity::solve(&q)) {
        return Some(answer);
    }
    if let Some(body) = q
        .trim_end_matches('?')
        .strip_prefix("what is the remainder when ")
    {
        let (a, b) = body.split_once(" is divided by ")?;
        return a
            .parse::<i64>()
            .ok()?
            .checked_rem_euclid(b.parse().ok()?)
            .map(|x| x.to_string());
    }
    if q.contains("python") || q.starts_with("print(") || q.starts_with("len(range(") {
        let expression = question
            .split_once([':', '?'])
            .filter(|(a, _)| a.to_lowercase().contains("python"))
            .map_or(question, |v| v.1)
            .trim();
        return evaluate(expression).map(|v| v.to_string());
    }
    let words: Vec<_> = question
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    if q.contains("permutation") || q.contains("same swap") {
        let [a, _, b, .., c] = words.as_slice() else {
            return None;
        };
        if a.len() != b.len()
            || a.len() != c.len()
            || a.len() < 2
            || !matches!(words[1], "becomes" | "maps" | "to")
        {
            return None;
        }
        let mut value = String::new();
        for ch in b.chars() {
            if a.matches(ch).count() != 1 || b.matches(ch).count() != 1 {
                return None;
            }
            value.push(c.as_bytes()[a.find(ch)?] as char);
        }
        return Some(value);
    }
    if q.split(|c: char| !c.is_ascii_alphabetic())
        .any(|s| matches!(s, "linear" | "affine"))
    {
        if q.replace("->", "").contains('-')
            || q.as_bytes()
                .windows(3)
                .any(|w| w[0].is_ascii_digit() && w[1] == b'.' && w[2].is_ascii_digit())
        {
            return None;
        }
        let values: Vec<_> = words
            .iter()
            .filter(|s| s.bytes().all(|c| c.is_ascii_digit()))
            .map(|s| s.parse::<i64>().ok())
            .collect::<Option<_>>()?;
        if values.len() < 5 || values.len() % 2 != 1 {
            return None;
        }
        let dx = values[2].checked_sub(values[0])?;
        let dy = values[3].checked_sub(values[1])?;
        let predict = |x: i64| -> Option<i64> {
            let y = x.checked_sub(values[0])?.checked_mul(dy)?;
            if y.checked_rem(dx)? != 0 {
                return None;
            }
            values[1].checked_add(y.checked_div(dx)?)
        };
        for w in values.chunks_exact(2) {
            if predict(w[0])? != w[1] {
                return None;
            }
        }
        return Some(predict(*values.last()?)?.to_string());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    // ------------------------=
    // FUNC: bounded
    // DESC: Exercise negative steps, operator precedence, invalid syntax, overflow and untrusted calls.
    // ------------------=
    #[test]
    fn bounded() {
        for (s, n) in [
            ("a=14;b=a-2;print(b*3+4)", 40),
            ("len(range(31, 1, -6))", 5),
            ("print(13 % -4)", -3),
            ("len(range(9))", 9),
        ] {
            assert_eq!(evaluate(s), Some(n));
        }
        for s in [
            "print(open('x'))",
            "9223372036854775807+1",
            "exit()",
            "x=1;",
            "len(range(3, 1, 0))",
            "1 % 0",
            "print(2);print(3)",
        ] {
            assert_eq!(evaluate(s), None);
        }
        assert_eq!(
            infer("Assume an affine law: 2 to 7, 4 to 11, 9 to ?")
                .unwrap()
                .parse::<i32>(),
            Ok(21)
        );
        assert!(infer("Assume a linear law: 2 to 7, 4 to 11, 8 to 23, 9 to ?").is_none());
    }
}
