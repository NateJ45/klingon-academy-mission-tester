//! Turns a run into a bug report a player can read, check and send themselves.
//!
//! Nothing is sent from here. The result is a text file and a link that opens the project's
//! bug form with the short answers filled in.

use crate::run::{Run, Verdict};
use std::fmt::Write;

const LAST_LINES: usize = 150;

pub fn text(run: &Run) -> String {
    let mut out = String::from(
        "Klingon Academy bug report\nPlease read this through before you send it.\n\n",
    );
    let _ = writeln!(
        out,
        "Mission: {}",
        run.mission().unwrap_or("not in a mission".into())
    );
    let _ = writeln!(out, "System: {}", run.system().unwrap_or("none yet"));
    let _ = writeln!(out, "Result: {}", summary(run));
    let objectives = run.objectives();
    if !objectives.is_empty() {
        out.push_str("\nObjectives\n");
    }
    for (name, state) in objectives {
        let state = match state {
            0 => "not decided",
            1 | 2 => "passed",
            3 => "partly passed",
            4 => "partly failed",
            _ => "failed",
        };
        let _ = writeln!(out, "  {name}: {state}");
    }
    if let Some(crash) = &run.crash {
        let _ = write!(out, "\nCrash record\n{}", crate::map::explain(crash));
    }
    let from = run.lines.len().saturating_sub(LAST_LINES);
    let _ = writeln!(
        out,
        "\nLast {} log lines (seconds since start)",
        run.lines.len() - from
    );
    for l in &run.lines[from..] {
        let _ = writeln!(out, "{:8.1}  {}", l.seconds, l.text);
    }
    hide_user_names(&out)
}

pub fn summary(run: &Run) -> String {
    if run.marked {
        return "the player marked a bug here".into();
    }
    match run.verdict() {
        Verdict::Crashed => {
            let at = run
                .crash
                .iter()
                .flat_map(|c| c.lines())
                .find(|l| l.starts_with("at "));
            format!("the game crashed {}", at.unwrap_or("at an unknown place"))
        }
        Verdict::Ended => match run.passed() {
            Some(true) => "the mission ended with a pass",
            Some(false) => "the mission ended with a fail",
            None => "the mission reached an ending",
        }
        .into(),
        Verdict::NeverEnded => "the mission never reached an ending".into(),
        Verdict::Unfinished => "no crash was recorded".into(),
    }
}

/// A link to the bug form with the mission and a first line filled in. `repo` is `owner/name`.
pub fn form_link(repo: &str, run: &Run) -> String {
    let place = if run.mission().is_some() {
        "Campaign mission"
    } else {
        "Somewhere else"
    };
    let mut mission = run.mission().unwrap_or_default();
    if let Some(system) = run.system() {
        let _ = write!(mission, ", {system}");
    }
    let what = hide_user_names(&format!("Automatic note: {}.\n\n", summary(run)));
    format!(
        "https://github.com/{repo}/issues/new?template=bug_report.yml&where={}&mission={}&what-happened={}",
        encode(place),
        encode(&mission),
        encode(&what)
    )
}

/// `C:\Users\someone\Games` becomes `C:\Users\...\Games`, with either kind of slash.
pub fn hide_user_names(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(i) = lower[at..].find("users").map(|i| i + at) {
        let after = i + "users".len();
        let slash = |b: Option<&u8>| matches!(b, Some(b'\\' | b'/'));
        let bytes = text.as_bytes();
        if i > 0 && slash(bytes.get(i - 1)) && slash(bytes.get(after)) {
            let name = after + 1;
            let end = text[name..]
                .find(['\\', '/', '\n', '"'])
                .map_or(text.len(), |e| name + e);
            out.push_str(&text[at..name]);
            out.push_str("...");
            at = end;
        } else {
            out.push_str(&text[at..after]);
            at = after;
        }
    }
    out.push_str(&text[at..]);
    out
}

fn encode(text: &str) -> String {
    text.bytes().fold(String::new(), |mut out, b| {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else {
            let _ = write!(out, "%{b:02X}");
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::tests::run;

    #[test]
    fn user_names_are_hidden_with_spaces_and_either_slash() {
        assert_eq!(
            hide_user_names(r"in C:\Users\Jane Doe\Games\ka.exe"),
            r"in C:\Users\...\Games\ka.exe"
        );
        assert_eq!(
            hide_user_names("c:/users/jane/x and C:\\USERS\\bob"),
            "c:/users/.../x and C:\\USERS\\..."
        );
        assert_eq!(hide_user_names("all users agree"), "all users agree");
    }

    #[test]
    fn the_report_hides_names_that_were_in_the_log() {
        let r = run("1 - loading C:\\Users\\jane\\ka\\data.dat");
        assert!(!text(&r).contains("jane"));
    }

    #[test]
    fn the_link_is_safe_to_open() {
        let mut r = run("1 4 SCRIPT DEBUG: K04.SSL(1): x\n2 4 System Entry : De Gaulle...");
        r.crash = Some("code 0xc0000005\nat 0x006f9739 ka.exe+0x2f9739\n".into());
        let link = form_link("owner/name", &r);
        assert!(
            link.contains("where=Campaign%20mission&mission=K04%2C%20De%20Gaulle&what-happened=")
        );
        assert!(link.contains("ka.exe%2B0x2f9739") && !link.contains(' ') && !link.contains('\n'));
    }
}
