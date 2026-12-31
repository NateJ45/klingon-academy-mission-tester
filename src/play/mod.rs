//! Plays a mission's script without the game.

pub mod explore;
pub mod game;
mod machine;
pub mod script;
pub mod value;

#[cfg(test)]
mod tests;

use game::Game;
use script::Script;
use std::{collections::HashMap, fs, path::Path, process::ExitCode, rc::Rc, thread};

/// The text files beside the menu's script, which hold the shared values.
fn text_files(folder: &Path) -> HashMap<String, Vec<String>> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let texts = entries.filter_map(|e| {
        let name = e.file_name().to_string_lossy().to_lowercase();
        let bytes = name.ends_with(".txt").then(|| fs::read(e.path()).ok())??;
        let lines = String::from_utf8_lossy(&bytes)
            .lines()
            .map(String::from)
            .collect();
        Some((name, lines))
    });
    texts.collect()
}

/// Gets a mission ready to play. The menu's script (`main.int`) sets the values that every
/// mission shares, so it runs first when it's there.
pub fn load(script: &Path, menu: Option<&Path>, source: Option<&Path>) -> Result<Game, String> {
    let read = |p: &Path| fs::read(p).map_err(|e| format!("cannot read {}: {e}", p.display()));
    let open = |p: &Path| Script::read(read(p)?).map_err(|e| format!("{}: {e}", p.display()));
    let names = match source {
        Some(p) => script::variable_names(&String::from_utf8_lossy(&read(p)?)),
        None => Vec::new(),
    };
    let mut game = Game::new(open(script)?, names);
    if let Some(menu) = menu {
        let folder = menu.parent().unwrap_or(Path::new("."));
        let mut menu = Game::new(open(menu)?, Vec::new());
        menu.files = Rc::new(text_files(folder));
        menu.keep_log = false;
        menu.start();
        menu.pass(60.0);
        // A new campaign starts with these, now that the shared values are known.
        menu.call_by_name("ResetGameVariables", &[]);
        game.shared = menu.shared;
    }
    Ok(game)
}

const RUNS: u64 = 2000;

/// `play` runs a mission once and prints what the script says; `explore` tries many ways.
pub fn command(command: &str, script: &Path, rest: &[&str]) -> ExitCode {
    match run(command, script, rest) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

fn run(command: &str, script: &Path, rest: &[&str]) -> Result<ExitCode, String> {
    let menu = Path::new("game-data/main.int");
    let source = script.with_file_name("plain.ssw");
    let ready = || {
        load(
            script,
            menu.exists().then_some(menu),
            source.exists().then_some(source.as_path()),
        )
    };
    if command == "explore" {
        let runs = rest.first().map_or(Ok(RUNS), |n| n.parse());
        let runs = runs.map_err(|_| "how many runs? give a number")?;
        let threads = thread::available_parallelism()
            .map_or(2, |n| n.get() / 2)
            .max(1) as u64;
        ready()?;
        let share = runs.div_ceil(threads);
        let found = thread::scope(|scope| {
            let work = |n: u64| {
                let mut game = ready().ok()?;
                game.keep_log = false;
                let from = explore::save_points(&game);
                if from.is_empty() {
                    return None;
                }
                Some(explore::explore(
                    &from,
                    n * share..((n + 1) * share).min(runs),
                ))
            };
            let all: Vec<_> = (0..threads).map(|n| scope.spawn(move || work(n))).collect();
            all.into_iter()
                .map(|t| t.join().ok().flatten())
                .collect::<Vec<_>>()
        });
        let mut total = explore::Findings::default();
        for found in found {
            total.add(found.ok_or("the mission never gave the player the controls")?);
        }
        return Ok(print(&total));
    }
    let mut game = ready()?;
    // Without a file of steps, the script just runs, which suits a build with a test in it.
    let steps = match rest.first() {
        Some(file) => {
            Some(fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?)
        }
        None => None,
    };
    if let (Some(file), Some(commands)) = (rest.first(), &steps)
        && file.ends_with(".live")
    {
        // The build has live control in it, which reads its commands from this file.
        let lines = commands.lines().map(String::from).collect();
        Rc::make_mut(&mut game.files).insert("ka-live.txt".into(), lines);
        game.start();
        game.pass(5000.0);
    } else if let Some(steps) = steps {
        let lines = steps.lines().map(|l| l.split('#').next().unwrap_or(""));
        let acts: Result<Vec<explore::Act>, String> = lines
            .filter(|l| !l.trim().is_empty())
            .map(str::parse)
            .collect();
        let mut acts = acts?;
        // The first answers may be for questions in the briefing.
        let opening = acts
            .iter()
            .take_while(|a| matches!(a, explore::Act::Answer(_)));
        for answer in acts.drain(..opening.count()).collect::<Vec<_>>() {
            explore::perform(&mut game, &answer);
        }
        game = match explore::save_point(game) {
            Ok(game) => game,
            Err(game) => {
                println!("{}", game.log.join("\n"));
                return Err("the mission never gave the player the controls".into());
            }
        };
        for act in acts {
            let done = explore::perform(&mut game, &act);
            game.note(format!("[{}] {act}", if done { "does" } else { "cannot" }));
        }
    } else {
        game.start();
        game.pass(5000.0);
    }
    println!("{}", game.log.join("\n"));
    println!("\n{}", describe(&explore::outcome(&game)));
    for problem in &game.problems {
        println!("  problem: {problem}");
    }
    for (n, ship) in game.present() {
        let marks = [
            (n == game.player, "the player"),
            (game.is_enemy(ship), "enemy"),
            (ship.hidden, "hidden"),
            (ship.cloaked, "cloaked"),
            (ship.wreck, "wreck"),
            (ship.invulnerable, "invulnerable"),
        ];
        let marks: Vec<&str> = marks.iter().filter(|m| m.0).map(|m| m.1).collect();
        println!(
            "  {} {} in {}: {}",
            ship.index,
            ship.name,
            ship.system,
            marks.join(", ")
        );
    }
    Ok(ExitCode::from(u8::from(!game.ended)))
}

fn describe(outcome: &explore::Outcome) -> String {
    let result = match (outcome.ended, outcome.passed) {
        (false, _) => "NEVER ENDS",
        (true, Some(true)) => "ends, passed",
        (true, Some(false)) => "ends, failed",
        (true, None) => "ends",
    };
    let state = |n: i32| match n {
        0 => "undecided",
        1 | 2 => "passed",
        3 => "partly passed",
        4 => "partly failed",
        _ => "failed",
    };
    let objectives = outcome.objectives.iter();
    let objectives: Vec<String> = objectives
        .map(|(name, n)| format!("{name} {}", state(*n)))
        .collect();
    format!("{result}: {}", objectives.join(", "))
}

fn print(found: &explore::Findings) -> ExitCode {
    let route = |r: &explore::Route| {
        let answers = r.answers.iter().map(|&n| explore::Act::Answer(n + 1));
        let all = answers.chain(r.acts.iter().cloned());
        let acts: Vec<String> = all.map(|a| a.to_string()).collect();
        if acts.is_empty() {
            "just plays on".into()
        } else {
            acts.join("; ")
        }
    };
    println!(
        "{} runs, {} different outcomes",
        found.runs,
        found.outcomes.len()
    );
    let mut outcomes: Vec<_> = found.outcomes.iter().collect();
    outcomes.sort_by_key(|(o, (n, _))| (o.ended, std::cmp::Reverse(*n)));
    let way_out = |r: &explore::Route| match &r.way_out {
        None => format!("DEAD END: {} tries found no ending", explore::WAYS_TRIED),
        Some(acts) if acts.is_empty() => "one more round through every system ends it".into(),
        Some(acts) => {
            let acts: Vec<String> = acts.iter().map(|a| a.to_string()).collect();
            format!(
                "this still ends it, with a last round through every system: {}",
                acts.join("; ")
            )
        }
    };
    for (outcome, (n, r)) in &outcomes {
        println!("\n{n:5} x {}\n        {}", describe(outcome), route(r));
        if !outcome.ended {
            println!("        {}", way_out(r));
        }
    }
    if !found.stuck.is_empty() {
        println!(
            "\nReaches {}, where the mission normally ends, and nothing happens:",
            found.last_system
        );
    }
    let mut stuck: Vec<_> = found.stuck.iter().collect();
    stuck.sort_by_key(|(_, (n, _))| std::cmp::Reverse(*n));
    for (outcome, (n, r)) in stuck {
        println!(
            "\n{n:5} x {}\n        {}\n        {}",
            describe(outcome),
            route(r),
            way_out(r)
        );
    }
    if !found.problems.is_empty() {
        println!("\nProblems in the script:");
    }
    for (problem, (n, r)) in &found.problems {
        println!("{n:5} x {problem}\n        {}", route(r));
    }
    if !found.unknown.is_empty() {
        println!(
            "\nAnswered with 0, because the pretend game doesn't know them: {}",
            found.unknown.join(", ")
        );
    }
    ExitCode::from(u8::from(found.outcomes.keys().any(|o| !o.ended)))
}
