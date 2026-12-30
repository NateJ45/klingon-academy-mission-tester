//! Reads a compiled mission script (`.INT`).
//!
//! The layout is the one Interplay's script compiler has always written, with big-endian numbers:
//! 42 bytes of start-up code, the procedures, a table of names, a table of texts, then code.

use std::{collections::HashMap, rc::Rc};

pub struct Procedure {
    pub name: String,
    pub code: usize,
    pub arguments: usize,
}

pub struct Script {
    pub code: Vec<u8>,
    pub procedures: Vec<Procedure>,
    names: HashMap<u32, Rc<str>>,
    texts: HashMap<u32, Rc<str>>,
    by_name: HashMap<String, usize>,
}

const PROCEDURES: usize = 42;

fn word(code: &[u8], at: usize) -> Result<u32, String> {
    let bytes = code.get(at..at + 4).ok_or("the script is cut short")?;
    Ok(u32::from_be_bytes(bytes.try_into().unwrap()))
}

/// Reads one table of texts. Each is found by its distance from the start of the table.
fn table(code: &[u8], start: usize) -> Result<(HashMap<u32, Rc<str>>, usize), String> {
    let size = word(code, start)?;
    let mut texts = HashMap::new();
    if size == u32::MAX {
        return Ok((texts, start + 4));
    }
    let end = start + 4 + size as usize;
    if end > code.len() {
        return Err("a table of texts runs past the end of the script".into());
    }
    let mut at = start + 4;
    while at + 2 <= end {
        let length = u16::from_be_bytes([code[at], code[at + 1]]) as usize;
        if length == 0 || length == 0xFFFF || at + 2 + length > end {
            break;
        }
        let bytes = &code[at + 2..at + 2 + length];
        let text: String = bytes
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| b as char)
            .collect();
        texts.insert((at + 2 - start) as u32, text.into());
        at += 2 + length;
    }
    Ok((texts, end))
}

impl Script {
    pub fn read(code: Vec<u8>) -> Result<Script, String> {
        let count = word(&code, PROCEDURES)? as usize;
        let names_at = PROCEDURES + 4 + count.saturating_mul(24);
        let (names, end) = table(&code, names_at)?;
        // Four bytes of 0xFF close the names before the texts start.
        let (texts, _) = table(&code, end + 4)?;
        let mut procedures = Vec::with_capacity(count);
        let mut by_name = HashMap::new();
        for i in 0..count {
            let at = PROCEDURES + 4 + i * 24;
            let name = names.get(&word(&code, at)?).map_or("", |n| n).to_string();
            by_name.insert(name.to_lowercase(), i);
            procedures.push(Procedure {
                name,
                code: word(&code, at + 16)? as usize,
                arguments: word(&code, at + 20)? as usize,
            });
        }
        Ok(Script {
            code,
            procedures,
            names,
            texts,
            by_name,
        })
    }

    pub fn find(&self, name: &str) -> Option<usize> {
        self.by_name.get(&name.to_lowercase()).copied()
    }

    pub fn name(&self, offset: u32) -> Option<&Rc<str>> {
        self.names.get(&offset)
    }

    pub fn text(&self, offset: u32) -> Option<&Rc<str>> {
        self.texts.get(&offset)
    }
}

/// The names of a script's variables, in order. A compiled script doesn't keep them, so they come
/// from the one-file source that `tools/preprocess.js` writes.
pub fn variable_names(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut depth;
    let mut skip = false;
    let mut words = words(source).into_iter().peekable();
    // Outside a procedure, `begin` only follows `variable`, `import` or `export`.
    while let Some(word) = words.next() {
        match word.to_lowercase().as_str() {
            "import" | "export" => skip = true,
            "procedure" => {
                // Past the arguments: a `;` means it is only announced here.
                while words
                    .next_if(|w| w != ";" && !w.eq_ignore_ascii_case("begin"))
                    .is_some()
                {}
                if words
                    .next()
                    .is_some_and(|w| w.eq_ignore_ascii_case("begin"))
                {
                    depth = 1;
                    while depth > 0 {
                        match words.next().map(|w| w.to_lowercase()).as_deref() {
                            Some("begin") => depth += 1,
                            Some("end") => depth -= 1,
                            None => break,
                            _ => {}
                        }
                    }
                }
                skip = false;
            }
            "variable" => {
                let block = words.next_if(|w| w.eq_ignore_ascii_case("begin")).is_some();
                let mut fresh = true;
                for w in words.by_ref() {
                    match w.as_str() {
                        ";" if !block => break,
                        ";" | "," => fresh = true,
                        w if block && w.eq_ignore_ascii_case("end") => break,
                        w if fresh => {
                            if !skip {
                                names.push(w.to_string());
                            }
                            fresh = false;
                        }
                        _ => {}
                    }
                }
                skip = false;
            }
            _ => {}
        }
    }
    names
}

/// Splits source into words and signs, leaving out texts and comments.
fn words(source: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            for c in chars.by_ref() {
                if c == '"' {
                    break;
                }
            }
            words.push("\"\"".into());
        } else if c.is_alphanumeric() || c == '_' {
            let mut word = String::from(c);
            while let Some(c) = chars.next_if(|c| c.is_alphanumeric() || *c == '_' || *c == '.') {
                word.push(c);
            }
            words.push(word);
        } else if !c.is_whitespace() {
            words.push(c.into());
        }
    }
    words
}
