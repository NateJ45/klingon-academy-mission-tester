//! Reads what one run of the game left behind: its log and, after a crash, the crash record.

use std::{fs, io, path::Path};

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Verdict {
    Crashed,
    /// The mission reached one of its endings.
    Ended,
    /// The test played every step, but the mission never reached an ending.
    NeverEnded,
    /// The run stopped before the test was over, so it says nothing either way.
    Unfinished,
}

#[derive(Debug, Default)]
pub struct Run {
    pub lines: Vec<Line>,
    pub crash: Option<String>,
    /// Cut short at the moment the player pressed the bug key.
    pub marked: bool,
}

#[derive(Debug, Clone)]
pub struct Line {
    pub seconds: f64,
    pub text: String,
}

impl Run {
    pub fn read(folder: &Path) -> io::Result<Run> {
        let bytes = fs::read(folder.join("game.log"))?;
        let crash = fs::read_to_string(folder.join("crash.txt")).ok();
        Ok(Run {
            lines: parse(&String::from_utf8_lossy(&bytes)),
            crash,
            marked: false,
        })
    }

    /// How many times the player pressed the bug key.
    pub fn marks(&self) -> usize {
        self.lines
            .iter()
            .filter(|l| l.text.starts_with("BUG MARK "))
            .count()
    }

    /// The run as it was when the player pressed the bug key for the `n`th time.
    pub fn until_mark(&self, n: usize) -> Run {
        let mark = format!("BUG MARK {n}");
        let end = self.lines.iter().position(|l| l.text == mark);
        Run {
            lines: self.lines[..end.map_or(self.lines.len(), |i| i + 1)].to_vec(),
            crash: None,
            marked: end.is_some(),
        }
    }

    /// Each objective of the current mission, with its last known state.
    pub fn objectives(&self) -> Vec<(String, i32)> {
        let mut found: Vec<(&str, &str, i32)> = Vec::new();
        for l in &self.lines {
            if l.text.contains("Starting Mission Script") {
                found.clear();
            }
            let Some((_, rest)) = l.text.split_once(": OBJECTIVE ") else {
                continue;
            };
            let (rest, is_text) = match rest.strip_prefix("TEXT ") {
                Some(rest) => (rest, true),
                None => (rest, false),
            };
            let Some((name, value)) = rest.split_once('=') else {
                continue;
            };
            let i = found.iter().position(|o| o.0 == name).unwrap_or_else(|| {
                found.push((name, name, 0));
                found.len() - 1
            });
            if is_text {
                found[i].1 = value;
            } else if let Ok(state) = value.trim().parse() {
                found[i].2 = state;
            }
        }
        // some missions add empty lines to space the list out
        found
            .iter()
            .filter(|o| !o.1.trim().is_empty())
            .map(|o| (o.1.to_string(), o.2))
            .collect()
    }

    pub fn has(&self, text: &str) -> bool {
        self.lines.iter().any(|l| l.text.contains(text))
    }

    /// Whether the mission was passed. Only a test logs this.
    pub fn passed(&self) -> Option<bool> {
        self.lines.iter().rev().find_map(|l| {
            let (_, result) = l.text.split_once("KATEST mission ")?;
            match result.trim() {
                "passed" => Some(true),
                "failed" => Some(false),
                _ => None,
            }
        })
    }

    pub fn verdict(&self) -> Verdict {
        if self.crash.is_some() {
            Verdict::Crashed
        } else if self.has("Mission Ends in") {
            Verdict::Ended
        } else if self.has("KATEST DONE") || self.has("DONE time is up") {
            Verdict::NeverEnded
        } else {
            Verdict::Unfinished
        }
    }

    /// The mission's script name, from the first script line that is not in the shared library.
    pub fn mission(&self) -> Option<String> {
        self.lines.iter().find_map(|l| {
            let text = l.text.strip_prefix("SCRIPT DEBUG: ")?.to_uppercase();
            let (file, _) = text.split_once(".SSL(")?;
            (!file.contains('\\')).then(|| file.to_string())
        })
    }

    /// The last star system the player entered.
    pub fn system(&self) -> Option<&str> {
        self.lines.iter().rev().find_map(|l| {
            let (_, rest) = l.text.split_once("System Entry : ")?;
            Some(rest.trim_end_matches("Done").trim_end_matches('.'))
        })
    }
}

/// Each line is `<milliseconds> <level> <text>`. Anything else continues the line before it.
fn parse(log: &str) -> Vec<Line> {
    let mut first = None;
    let mut lines: Vec<Line> = Vec::new();
    for raw in log.lines() {
        let mut parts = raw.splitn(3, ' ');
        let time = parts.next().and_then(|t| t.parse::<u32>().ok());
        let level = parts
            .next()
            .is_some_and(|l| l == "-" || l.parse::<u32>().is_ok());
        match (time, level) {
            (Some(ms), true) => {
                let start = *first.get_or_insert(ms);
                let seconds = f64::from(ms.wrapping_sub(start)) / 1000.0;
                lines.push(Line {
                    seconds,
                    text: parts.next().unwrap_or("").to_string(),
                });
            }
            _ => {
                if let Some(last) = lines.last_mut() {
                    last.text.push(' ');
                    last.text.push_str(raw.trim());
                }
            }
        }
    }
    lines
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn run(log: &str) -> Run {
        Run {
            lines: parse(log),
            crash: None,
            marked: false,
        }
    }

    const START: &str = "1000 - Loading\n2500 4 SCRIPT DEBUG: ..\\KALIB\\Mission.ssi(1037): Starting Mission Script...\n\
        3000 4 SCRIPT DEBUG: K04.SSL(100): hello\n4000 4 SCRIPT DEBUG: K04Sys1.ssi(73): (User-defined) System Entry : De Gaulle...\n\
        4001 4 SCRIPT DEBUG: K04Sys1.ssi(99): (User-defined) System Entry : De Gaulle...Done\n";

    #[test]
    fn finds_the_mission_and_system() {
        let r = run(START);
        assert_eq!(r.mission().as_deref(), Some("K04"));
        assert_eq!(r.system(), Some("De Gaulle"));
        assert_eq!(r.lines[1].seconds, 1.5);
    }

    #[test]
    fn tells_the_four_outcomes_apart() {
        assert_eq!(run(START).verdict(), Verdict::Unfinished);
        assert_eq!(
            run(&format!("{START}5000 4 KATEST DONE time is up")).verdict(),
            Verdict::NeverEnded
        );
        let ended = format!(
            "{START}5000 4 K04.SSL(2448): Mission Ends in 20\n6000 4 KATEST DONE time is up"
        );
        assert_eq!(run(&ended).verdict(), Verdict::Ended);
        assert_eq!(run(&ended).passed(), None);
        for (word, passed) in [("passed", true), ("failed", false)] {
            let log = format!("4999 4 K04.SSL(2447): KATEST mission {word}\n{ended}");
            assert_eq!(run(&log).passed(), Some(passed));
        }
        let mut crashed = run(&ended);
        crashed.crash = Some("code 0xc0000005".into());
        assert_eq!(crashed.verdict(), Verdict::Crashed);
    }

    #[test]
    fn a_message_with_a_line_break_stays_together() {
        assert_eq!(run("1 - one\ntwo\n2 - three").lines[0].text, "one two");
    }

    #[test]
    fn finds_the_mission_in_small_or_capital_letters() {
        for name in ["K04.SSL", "k04.ssl"] {
            let run = Run {
                lines: parse(&format!(
                    "5 4 SCRIPT DEBUG: {name}(2448): Mission Ends in 20"
                )),
                crash: None,
                marked: false,
            };
            assert_eq!(run.mission().as_deref(), Some("K04"));
        }
    }

    #[test]
    fn a_bug_mark_keeps_what_came_before_it() {
        let r = run(
            "1 4 SCRIPT DEBUG: Mission.ssi(1): Starting Mission Script...\n\
            2 4 SCRIPT DEBUG: k04.ssl(5): OBJECTIVE TEXT OBJ01=Clear De Gaulle\n\
            3 4 SCRIPT DEBUG: k04.ssl(6): OBJECTIVE OBJ01=2\n4 - BUG MARK 1\n\
            5 4 SCRIPT DEBUG: k04.ssl(6): OBJECTIVE OBJ01=5\n6 - BUG MARK 2\n",
        );
        assert_eq!(r.marks(), 2);
        assert_eq!(r.until_mark(1).lines.len(), 4);
        assert_eq!(
            r.until_mark(1).objectives(),
            [("Clear De Gaulle".into(), 2)]
        );
        assert_eq!(r.objectives(), [("Clear De Gaulle".into(), 5)]);
    }
}
