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
}

#[derive(Debug)]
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
        })
    }

    pub fn has(&self, text: &str) -> bool {
        self.lines.iter().any(|l| l.text.contains(text))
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
            };
            assert_eq!(run.mission().as_deref(), Some("K04"));
        }
    }
}
