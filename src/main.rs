mod report;
mod run;

use run::{Run, Verdict};
use std::{env, fs, path::Path, process::ExitCode};

const USAGE: &str = "\
ka-tools check <run folder>            did the mission end, stall or crash?
ka-tools report <run folder> [repo]    write report.txt and print a filled-in bug form link

A run folder is what harness/run-game.ps1 leaves behind. Nothing is ever sent.";
const REPO: &str = "Refit-Shipyards/klingon-academy-refit";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let (command, folder, repo) = match args[..] {
        [command @ ("check" | "report"), folder] => (command, Path::new(folder), REPO),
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
        let file = folder.join("report.txt");
        if let Err(e) = fs::write(&file, report::text(&run)) {
            eprintln!("cannot write {}: {e}", file.display());
            return ExitCode::from(2);
        }
        println!(
            "Report: {}\nForm:   {}",
            file.display(),
            report::form_link(repo, &run)
        );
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
