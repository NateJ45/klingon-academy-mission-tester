//! Finds the function behind an address in `ka.exe` 1.0.2, using the files in `map/`.

const FUNCTIONS: &str = include_str!("../map/functions.tsv");
const RANGES: &str = include_str!("../map/ranges.tsv");
/// Where Windows loads `ka.exe`. It can't be moved, so this is always right.
const BASE: u32 = 0x40_0000;

/// Adds what is known about each `ka.exe+0x...` address to a crash record.
pub fn explain(crash: &str) -> String {
    let mut out = String::new();
    let mut in_calls = false;
    for line in crash.lines() {
        out.push_str(line);
        in_calls |= line.starts_with("likely calls");
        if let Some(offset) = offset(line) {
            // a call's address is where it returns to, which can be the start of the next function
            let at = BASE.wrapping_add(offset).wrapping_sub(in_calls.into());
            out.push_str(&format!("  = {}", describe(at)));
        }
        out.push('\n');
    }
    out
}

fn offset(line: &str) -> Option<u32> {
    let lower = line.to_ascii_lowercase();
    let (_, hex) = lower.split_once("ka.exe+0x")?;
    u32::from_str_radix(hex.split_whitespace().next()?, 16).ok()
}

fn describe(at: u32) -> String {
    let Some(start) = start_of(at) else {
        return "not inside a function the map knows".into();
    };
    let entry = rows(FUNCTIONS).find(|r| address(r[0]) == Some(start));
    let Some([_, name, class, _, file, how]) = entry.as_deref() else {
        return format!("unnamed function {start:08X}");
    };
    let mut text = match *name {
        "" => format!("unnamed function {start:08X}"),
        name => format!("{name} ({start:08X})"),
    };
    if !class.is_empty() && !name.contains(class) {
        text.push_str(&format!(", class {class}"));
    }
    if !file.is_empty() {
        text.push_str(&format!(", from {file}"));
    }
    format!("{text} [{how}]")
}

/// The start of the function that covers this address.
fn start_of(at: u32) -> Option<u32> {
    rows(RANGES).find_map(|r| {
        let (start, last) = (address(r[0])?, address(r.get(1)?)?);
        (start..=last).contains(&at).then_some(start)
    })
}

fn rows(table: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    table
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| l.split('\t').collect())
}

fn address(hex: &str) -> Option<u32> {
    u32::from_str_radix(hex, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_the_function_an_address_is_inside() {
        assert!(describe(0x006B_75D5).starts_with("toggleDeveloperMenu (006B75D0)"));
        assert!(describe(0x0040_1935).starts_with("maybe_Attackers"));
        assert!(describe(0x0040_1935).contains("a guess"));
        assert_eq!(describe(0x10), "not inside a function the map knows");
    }

    #[test]
    fn a_call_is_looked_up_just_before_where_it_returns() {
        // 0x4BF3E0 is the start of the second print function, so a call can't be inside it yet
        let record = "at 0x004bf3e0 ka.exe+0xbf3e0\nlikely calls, newest first:\n  0x004b8d11 ka.exe+0xb8d11\n  0x7700 other.dll+0x1\n";
        let text = explain(record);
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].contains("= debugPrintLevel"));
        assert!(lines[2].contains("= registerScriptCommand"));
        assert_eq!(lines[3], "  0x7700 other.dll+0x1");
    }

    #[test]
    fn every_known_function_has_a_range() {
        let starts: std::collections::HashSet<_> = rows(RANGES).map(|r| r[0]).collect();
        assert!(starts.len() > 8000);
        assert!(rows(FUNCTIONS).all(|r| r.len() == 6 && starts.contains(r[0])));
    }
}
