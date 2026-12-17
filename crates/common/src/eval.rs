/// Lightweight recursive-descent expression evaluator for NovaLaunch calculator mode.
pub fn eval_expr(input: &str) -> Option<f64> {
    let s = input.trim();
    if s.is_empty() {
        return None;
    }
    let s = s.strip_prefix('=').unwrap_or(s).trim();
    if !s.chars().any(|c| matches!(c, '+' | '-' | '*' | '/' | '^' | '(' | '%'))
        && !s.starts_with("sqrt")
        && !s.starts_with("0x")
        && !s.starts_with("0b")
    {
        return None;
    }
    let tokens = tokenize(s)?;
    let mut pos = 0;
    let val = parse_add_sub(&tokens, &mut pos)?;
    if pos == tokens.len() && val.is_finite() {
        Some(val)
    } else {
        None
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Plus,
    Minus,
    Mul,
    Div,
    Pow,
    Percent,
    LParen,
    RParen,
    Ident(String),
}

fn tokenize(s: &str) -> Option<Vec<Tok>> {
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() || c == '.' {
            if s[i..].starts_with("0x") || s[i..].starts_with("0X") {
                let start = i + 2;
                let mut end = start;
                while end < bytes.len() && (bytes[end] as char).is_ascii_hexdigit() {
                    end += 1;
                }
                let val = u64::from_str_radix(&s[start..end], 16).ok()? as f64;
                out.push(Tok::Num(val));
                i = end;
                continue;
            }
            if s[i..].starts_with("0b") || s[i..].starts_with("0B") {
                let start = i + 2;
                let mut end = start;
                while end < bytes.len() && matches!(bytes[end] as char, '0' | '1') {
                    end += 1;
                }
                let val = u64::from_str_radix(&s[start..end], 2).ok()? as f64;
                out.push(Tok::Num(val));
                i = end;
                continue;
            }
            let start = i;
            while i < bytes.len() && ((bytes[i] as char).is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            let val: f64 = s[start..i].parse().ok()?;
            out.push(Tok::Num(val));
            continue;
        }
        if c.is_ascii_alphabetic() {
            let start = i;
            while i < bytes.len() && (bytes[i] as char).is_ascii_alphanumeric() {
                i += 1;
            }
            let id = s[start..i].to_ascii_lowercase();
            match id.as_str() {
                "pi" => out.push(Tok::Num(std::f64::consts::PI)),
                "e" => out.push(Tok::Num(std::f64::consts::E)),
                _ => out.push(Tok::Ident(id)),
            }
            continue;
        }
        let tok = match c {
            '+' => Tok::Plus,
            '-' => Tok::Minus,
            '*' | '×' => Tok::Mul,
            '/' | '÷' => Tok::Div,
            '^' => Tok::Pow,
            '%' => Tok::Percent,
            '(' => Tok::LParen,
            ')' => Tok::RParen,
            _ => return None,
        };
        out.push(tok);
        i += 1;
    }
    Some(out)
}

fn parse_add_sub(t: &[Tok], p: &mut usize) -> Option<f64> {
    let mut left = parse_mul_div(t, p)?;
    while let Some(op) = t.get(*p) {
        match op {
            Tok::Plus => {
                *p += 1;
                left += parse_mul_div(t, p)?;
            }
            Tok::Minus => {
                *p += 1;
                left -= parse_mul_div(t, p)?;
            }
            _ => break,
        }
    }
    Some(left)
}

fn parse_mul_div(t: &[Tok], p: &mut usize) -> Option<f64> {
    let mut left = parse_pow(t, p)?;
    while let Some(op) = t.get(*p) {
        match op {
            Tok::Mul => {
                *p += 1;
                left *= parse_pow(t, p)?;
            }
            Tok::Div => {
                *p += 1;
                let rhs = parse_pow(t, p)?;
                if rhs == 0.0 {
                    return None;
                }
                left /= rhs;
            }
            _ => break,
        }
    }
    Some(left)
}

fn parse_pow(t: &[Tok], p: &mut usize) -> Option<f64> {
    let base = parse_unary(t, p)?;
    if matches!(t.get(*p), Some(Tok::Pow)) {
        *p += 1;
        let exp = parse_pow(t, p)?;
        Some(base.powf(exp))
    } else {
        Some(base)
    }
}

fn parse_unary(t: &[Tok], p: &mut usize) -> Option<f64> {
    match t.get(*p) {
        Some(Tok::Minus) => {
            *p += 1;
            Some(-parse_unary(t, p)?)
        }
        Some(Tok::Plus) => {
            *p += 1;
            parse_unary(t, p)
        }
        _ => parse_postfix(t, p),
    }
}

fn parse_postfix(t: &[Tok], p: &mut usize) -> Option<f64> {
    let mut val = parse_primary(t, p)?;
    while matches!(t.get(*p), Some(Tok::Percent)) {
        *p += 1;
        val /= 100.0;
    }
    Some(val)
}

fn parse_primary(t: &[Tok], p: &mut usize) -> Option<f64> {
    match t.get(*p)? {
        Tok::Num(n) => {
            *p += 1;
            Some(*n)
        }
        Tok::LParen => {
            *p += 1;
            let v = parse_add_sub(t, p)?;
            if !matches!(t.get(*p), Some(Tok::RParen)) {
                return None;
            }
            *p += 1;
            Some(v)
        }
        Tok::Ident(name) => {
            let name = name.clone();
            *p += 1;
            if !matches!(t.get(*p), Some(Tok::LParen)) {
                return None;
            }
            *p += 1;
            let arg = parse_add_sub(t, p)?;
            if !matches!(t.get(*p), Some(Tok::RParen)) {
                return None;
            }
            *p += 1;
            match name.as_str() {
                "sqrt" => Some(arg.sqrt()),
                "abs" => Some(arg.abs()),
                "sin" => Some(arg.sin()),
                "cos" => Some(arg.cos()),
                "tan" => Some(arg.tan()),
                "ln" => Some(arg.ln()),
                "log" | "log10" => Some(arg.log10()),
                "log2" => Some(arg.log2()),
                "round" => Some(arg.round()),
                "floor" => Some(arg.floor()),
                "ceil" => Some(arg.ceil()),
                _ => None,
            }
        }
        _ => None,
    }
}

pub fn format_calc(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 && v.abs() < 1e15 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{v:.8}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eval_math() {
        assert_eq!(eval_expr("2 + 2 * 10"), Some(22.0));
        assert_eq!(eval_expr("=sqrt(144) + 2^3"), Some(20.0));
        assert_eq!(eval_expr("0xff + 1"), Some(256.0));
        assert_eq!(eval_expr("200 * 15%"), Some(30.0));
        assert_eq!(eval_expr("hello world"), None);
    }
}
