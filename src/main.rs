mod map;
mod play;
mod report;
mod run;

use run::{Run, Verdict};
use std::{env, fs, path::Path, process::ExitCode};

const USAGE: &str = "\
ka-tools check <run folder>            did the mission end, stall or crash?
ka-tools report <run folder> [repo]    write report.txt and print a filled-in bug form link
ka-tools bugs <play folder>            write a report for each bug marked with Ctrl+F12, and for a crash
ka-tools play <script.int> [steps]     play a mission without the game and print what its script says
ka-tools explore <script.int> [runs]   play it thousands of times in random ways and list how it ends

A run folder is what harness/run-game.ps1 leaves behind. tools/build-plain.js builds the scripts
for play and explore. Nothing is ever sent.";
const REPO: &str = "Refit-Shipyards/klingon-academy-refit";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (command, folder, repo) = match args[..] {
        [command @ ("play" | "explore"), script, ref rest @ ..] => {
            return play::command(command, Path::new(script), rest);
        }
        [command @ ("check" | "report" | "bugs"), folder] => (command, Path::new(folder), REPO),
        ["report", folder, repo] => ("report", Path::new(folder), repo),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let run = match Run::read(folder) {
        Ok(run) => run,
        Err(e) => {
            eprintln!("cannot read game.log in {}: {e}", folder.display());
            return ExitCode::from(2);
        }
    };
    if command == "report" {
        return save_report(&run, folder, "report.txt", repo);
    }
    if command == "bugs" {
        let marks = run.marks();
        for n in 1..=marks {
            let code = save_report(&run.until_mark(n), folder, &format!("bug-{n}.txt"), repo);
            if code != ExitCode::SUCCESS {
                return code;
            }
        }
        if run.crash.is_some() {
            println!("The game crashed.");
            return save_report(&run, folder, "crash-report.txt", repo);
        }
        if marks == 0 {
            println!("No bugs were marked.");
        }
        return ExitCode::SUCCESS;
    }
    let (mission, system) = (
        run.mission().unwrap_or("no mission".into()),
        run.system().unwrap_or("no system"),
    );
    println!("{mission}, last in {system}: {}", report::summary(&run));
    match run.verdict() {
        Verdict::Ended => ExitCode::SUCCESS,
        Verdict::Crashed | Verdict::NeverEnded => ExitCode::from(1),
        Verdict::Unfinished => ExitCode::from(3),
    }
}

fn save_report(run: &Run, folder: &Path, name: &str, repo: &str) -> ExitCode {
    let file = folder.join(name);
    if let Err(e) = fs::write(&file, report::text(run)) {
        eprintln!("cannot write {}: {e}", file.display());
        return ExitCode::from(2);
    }
    println!("Report: {}", file.display());
    println!("Form:   {}", report::form_link(repo, run));
    ExitCode::SUCCESS
}
