//! A value in a mission script, and the sums and comparisons the game does with it.

use std::{fmt, rc::Rc};

#[derive(Clone, Debug)]
pub enum Value {
    Int(i32),
    Float(f32),
    Text(Rc<str>),
}
use Value::*;

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Int(n) => write!(f, "{n}"),
            Float(n) => write!(f, "{n:.5}"),
            Text(t) => write!(f, "{t}"),
        }
    }
}

impl From<i32> for Value {
    fn from(n: i32) -> Self {
        Int(n)
    }
}
impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Int(b.into())
    }
}
impl From<&str> for Value {
    fn from(t: &str) -> Self {
        Text(t.into())
    }
}

/// Reads the number at the start of a text, as C's `atoi` does.
pub fn atoi(text: &str) -> i32 {
    let text = text.trim_start();
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+').unwrap_or(text)),
    };
    digits
        .bytes()
        .take_while(u8::is_ascii_digit)
        .fold(0i32, |n, d| {
            n.wrapping_mul(10).wrapping_add((d - b'0').into())
        })
        .wrapping_mul(sign)
}

impl Value {
    pub fn int(&self) -> i32 {
        match self {
            Int(n) => *n,
            Float(n) => *n as i32,
            Text(t) => atoi(t),
        }
    }

    pub fn float(&self) -> f32 {
        match self {
            Int(n) => *n as f32,
            Float(n) => *n,
            Text(t) => atoi(t) as f32,
        }
    }

    pub fn truth(&self) -> bool {
        match self {
            Int(n) => *n != 0,
            Float(n) => *n != 0.0,
            Text(t) => !t.is_empty(),
        }
    }

    /// A text and a number are compared as texts, so `"0"` equals `0`.
    pub fn compare(&self, other: &Value) -> Option<std::cmp::Ordering> {
        match (self, other) {
            (Text(a), Text(b)) => Some(a.as_bytes().cmp(b.as_bytes())),
            (Text(a), b) => Some((**a).cmp(&b.to_string())),
            (a, Text(b)) => Some(a.to_string().as_str().cmp(b)),
            (Int(a), Int(b)) => Some(a.cmp(b)),
            (a, b) => a.float().partial_cmp(&b.float()),
        }
    }

    pub fn add(&self, other: &Value) -> Value {
        match (self, other) {
            (Int(a), Int(b)) => Int(a.wrapping_add(*b)),
            (Text(_), _) | (_, Text(_)) => Text(format!("{self}{other}").into()),
            (a, b) => Float(a.float() + b.float()),
        }
    }

    /// The other sums. `None` is a division by zero, which stops the real game.
    pub fn sum(&self, sign: char, other: &Value) -> Option<Value> {
        if let (Int(a), Int(b)) = (self, other) {
            return Some(Int(match sign {
                '-' => a.wrapping_sub(*b),
                '*' => a.wrapping_mul(*b),
                '/' if *b != 0 => a.wrapping_div(*b),
                '%' if *b != 0 => a.wrapping_rem(*b),
                _ => return None,
            }));
        }
        let (a, b) = (self.float(), other.float());
        Some(Float(match sign {
            '-' => a - b,
            '*' => a * b,
            '/' if b != 0.0 => a / b,
            '%' if b != 0.0 => a % b,
            _ => return None,
        }))
    }
}
