//! Plays a mission thousands of times in random ways and looks for routes that go wrong.
//!
//! Every run starts from the same save point, just after the briefing. It does a few random
//! things, then plays on the way a sensible player would: visit each system, answer calls,
//! destroy the enemies, move on. A mission that still has no ending after that is broken.

use super::game::{CAMERA, Game};
use std::collections::BTreeMap;
use std::fmt;

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Wait(i32),
    Warp(String),
    Hail(String),
    Scan(String),
    Destroy(String),
    Capture(String),
    Lose(String),
    Cloak(bool),
    /// Destroys every enemy in the system, one after the other.
    Clear,
    /// Which answer to give to the next question, counted from 1.
    Answer(usize),
}
use Act::*;

impl fmt::Display for Act {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Wait(n) => write!(f, "wait {n}"),
            Warp(s) => write!(f, "warp {s}"),
            Hail(s) => write!(f, "hail {s}"),
            Scan(s) => write!(f, "scan {s}"),
            Destroy(s) => write!(f, "destroy {s}"),
            Capture(s) => write!(f, "capture {s}"),
            Lose(s) => write!(f, "lose {s}"),
            Cloak(true) => write!(f, "cloak"),
            Cloak(false) => write!(f, "uncloak"),
            Clear => write!(f, "clear"),
            Answer(n) => write!(f, "answer {n}"),
        }
    }
}

impl std::str::FromStr for Act {
    type Err = String;
    fn from_str(line: &str) -> Result<Act, String> {
        let (word, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        let name = rest.trim().to_string();
        Ok(match (word, name.is_empty()) {
            ("wait", false) => Wait(name.parse().map_err(|_| format!("not a number: {name}"))?),
            ("warp", false) => Warp(name),
            ("hail", false) => Hail(name),
            ("scan", false) => Scan(name),
            ("destroy", false) => Destroy(name),
            ("capture", false) => Capture(name),
            ("lose", false) => Lose(name),
            ("cloak", true) => Cloak(true),
            ("uncloak", true) => Cloak(false),
            ("clear", true) => Clear,
            ("answer", false) => Answer(
                name.parse()
                    .ok()
                    .filter(|&n| n > 0)
                    .ok_or("which answer? give a number")?,
            ),
            _ => return Err(format!("don't know how to \"{}\"", line.trim())),
        })
    }
}

/// Runs the briefing, up to the moment the player gets the controls. `Err` holds a mission that
/// ended or got stuck before that.
#[expect(
    clippy::result_large_err,
    reason = "both cases are a whole game, and there are few"
)]
pub fn save_point(mut game: Game) -> Result<Game, Game> {
    const LONGEST_BRIEFING: usize = 3000;
    game.start();
    for _ in 0..LONGEST_BRIEFING {
        if game.over {
            break;
        }
        game.pass(1.0);
        if game
            .ship(game.player)
            .is_some_and(|_| game.player != CAMERA)
        {
            game.pass(8.0);
            return if game.over { Err(game) } else { Ok(game) };
        }
    }
    Err(game)
}

/// One save point for every way to answer the questions in the briefing, up to a limit.
pub fn save_points(game: &Game) -> Vec<Game> {
    const MOST: usize = 8;
    let mut points = Vec::new();
    let mut waiting = vec![Vec::new()];
    while let Some(answers) = waiting.pop() {
        let mut start = game.clone();
        start.answers = answers.iter().copied().collect();
        let result = save_point(start);
        let (Ok(point) | Err(point)) = &result;
        // Questions past the given ones got the first answer; try their other answers too.
        for (n, &(options, _)) in point.answered.iter().enumerate().skip(answers.len()) {
            for other in 1..options {
                let mut next: Vec<usize> = point.answered[..n].iter().map(|a| a.1).collect();
                next.push(other);
                waiting.push(next);
            }
        }
        points.extend(result.ok());
        if points.len() == MOST {
            break;
        }
    }
    points
}

/// Does one thing. `false` means that it isn't possible now, such as hailing a ship that has left.
pub fn perform(game: &mut Game, act: &Act) -> bool {
    let here = |g: &Game, name: &str| {
        let n = g.find_ship(name);
        g.ship(n)
            .filter(|s| s.system == g.system() && !s.hidden && !s.wreck)
            .map(|_| n)
    };
    match act {
        Wait(n) => game.pass(*n as f32),
        Answer(n) => game.answers.push_back(n - 1),
        Warp(system) => {
            let known = game
                .systems()
                .iter()
                .any(|s| s.eq_ignore_ascii_case(system));
            if !known || game.system().eq_ignore_ascii_case(system) {
                return false;
            }
            game.warp(game.player, system);
            game.pass(20.0);
            return game.system().eq_ignore_ascii_case(system);
        }
        // A hail reaches other systems too: the hail list says who can answer.
        Hail(name) => {
            let n = game.find_ship(name);
            if !game.hails.contains(&n) || game.ship(n).is_none() {
                return false;
            }
            game.use_on("Comm", n);
        }
        Scan(name) => match here(game, name) {
            Some(n) => game.use_on("Scanners", n),
            None => return false,
        },
        Destroy(name) => match here(game, name) {
            Some(n) if game.ship(n).is_some_and(|s| !s.invulnerable) => {
                game.hit(n, 60, game.player);
                game.hit(n, 60, game.player);
            }
            _ => return false,
        },
        Capture(name) => match here(game, name) {
            Some(n) => game.capture(n, game.player),
            None => return false,
        },
        Lose(name) => match here(game, name) {
            Some(n) if n != game.player => game.destroy(n, n),
            _ => return false,
        },
        Clear => {
            let enemies = choices(game)
                .into_iter()
                .filter(|a| matches!(a, Destroy(_)));
            let enemies: Vec<Act> = enemies.collect();
            for enemy in &enemies {
                perform(game, enemy);
                game.pass(5.0);
            }
            return !enemies.is_empty();
        }
        Cloak(on) => {
            if game.ship(game.player).is_none_or(|s| s.cloaked == *on) {
                return false;
            }
            game.set_cloak(*on);
        }
    }
    true
}

/// Longer than any mission takes to notice that its work is done.
const LONG_WAIT: f32 = 1500.0;
/// How many ways to look for an ending when a run got none.
pub const WAYS_TRIED: u64 = 12;

/// Everything a player could do right now.
fn choices(game: &Game) -> Vec<Act> {
    let system = game.system();
    let mut acts: Vec<Act> = game
        .systems()
        .into_iter()
        .filter(|s| **s != *system)
        .map(|s| Warp(s.to_string()))
        .collect();
    acts.push(Cloak(game.ship(game.player).is_some_and(|s| !s.cloaked)));
    acts.extend(
        game.hails
            .iter()
            .filter_map(|&n| Some(Hail(game.ship(n)?.name.to_string()))),
    );
    acts.push(Clear);
    acts.push(Clear);
    for (n, ship) in game.present() {
        if n == game.player || ship.system != system || ship.hidden || ship.wreck {
            continue;
        }
        let name = || ship.name.to_string();
        acts.push(Scan(name()));
        if game.is_enemy(ship) {
            acts.push(Destroy(name()));
            acts.push(Destroy(name()));
            if !ship.uncapturable {
                acts.push(Capture(name()));
            }
        } else {
            acts.push(Lose(name()));
        }
    }
    acts
}

/// A sensible trip to the last system that leaves a few things out: a system, a fight, a call.
fn careless(from: &Game, last: &str, dice: &mut Game) -> Vec<Act> {
    let mut acts = Vec::new();
    for system in from.systems() {
        if *system == *last || dice.random(4) == 1 {
            continue;
        }
        acts.push(Warp(system.to_string()));
        acts.push(Wait([5, 90, 300][dice.random(3) as usize - 1]));
        if dice.random(4) > 1 {
            acts.push(Clear);
            acts.push(Wait(30));
        }
    }
    acts.push(Warp(last.to_string()));
    acts
}

/// Plays on sensibly until the mission ends, or there is nothing left to try.
fn play_on(game: &mut Game) {
    const ROUNDS: usize = 3;
    for _ in 0..ROUNDS {
        let mut systems = game.systems();
        let at = systems
            .iter()
            .position(|s| **s == *game.system())
            .unwrap_or(0);
        systems.rotate_left(at);
        for system in systems {
            if game.over {
                return;
            }
            perform(game, &Warp(system.to_string()));
            game.pass(60.0);
            for act in choices(game) {
                if let Hail(_) = act {
                    perform(game, &act);
                    game.pass(10.0);
                }
            }
            game.pass(60.0);
            perform(game, &Clear);
            game.pass(200.0);
        }
    }
    game.pass(5000.0);
}

/// How a run came out: what the player gets to see at the end.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Outcome {
    pub ended: bool,
    pub passed: Option<bool>,
    pub objectives: Vec<(String, i32)>,
}

pub fn outcome(game: &Game) -> Outcome {
    let objectives = game.objectives.iter().filter(|o| !o.text.trim().is_empty());
    Outcome {
        ended: game.ended,
        passed: game.variable("bMissionPassed").map(|v| v.truth()),
        objectives: objectives.map(|o| (o.name.to_string(), o.state)).collect(),
    }
}

/// A fresh game for this run. Only the very first run answers every question the first way.
fn ready(from: &[Game], seed: u64) -> Game {
    let mut game = from[seed as usize % from.len()].clone();
    game.set_seed(seed);
    game.guess = seed > 0;
    game
}

fn play(from: &[Game], acts: &[Act], seed: u64) -> Game {
    let mut game = ready(from, seed);
    for act in acts {
        perform(&mut game, act);
    }
    play_on(&mut game);
    game
}

#[derive(Clone, Default)]
pub struct Route {
    /// The answers given on the way, the briefing's first. All first answers count as none.
    pub answers: Vec<usize>,
    pub acts: Vec<Act>,
    /// When the run got no ending: what could still be done afterwards to get one.
    pub way_out: Option<Vec<Act>>,
}

impl Route {
    fn note_answers(&mut self, game: &Game) {
        self.answers = game.answered.iter().map(|a| a.1).collect();
        while self.answers.last() == Some(&0) {
            self.answers.pop();
        }
    }
}

#[derive(Default)]
pub struct Findings {
    pub runs: u32,
    pub outcomes: BTreeMap<Outcome, (u32, Route)>,
    /// Where the mission ends when it is played plainly.
    pub last_system: String,
    /// Routes that reach the last system, wait there, and get no ending.
    pub stuck: BTreeMap<Outcome, (u32, Route)>,
    pub problems: BTreeMap<String, (u32, Route)>,
    pub unknown: Vec<&'static str>,
}

/// Leaves out every step that isn't needed for the same result.
fn shorten(route: &mut Route, same: impl Fn(&[Act]) -> bool) {
    let mut n = route.acts.len();
    while n > 0 {
        n -= 1;
        let act = route.acts.remove(n);
        if !same(&route.acts) {
            route.acts.insert(n, act);
        }
    }
}

/// Plays the runs with these numbers. The same numbers always give the same runs.
/// Does random things, until the mission is over or the steps run out.
fn roam(game: &mut Game, dice: &mut Game, steps: i32) -> Vec<Act> {
    let mut acts = Vec::new();
    while !game.over && (acts.len() as i32) < steps {
        let options = choices(game);
        let mut act = options[dice.random(options.len() as i32) as usize - 1].clone();
        if dice.random(3) == 1 {
            act = Wait([5, 30, 90, 300][dice.random(4) as usize - 1]);
        }
        perform(game, &act);
        acts.push(act);
    }
    acts
}

/// Something the player can still do from here that ends the mission, if a few tries find one.
/// Every try ends with a last round through all the systems, so an empty list means just that.
fn way_out(game: &Game, seed: u64) -> Option<Vec<Act>> {
    let ends = |acts: &[Act]| {
        let mut game = game.clone();
        for act in acts {
            perform(&mut game, act);
        }
        play_on(&mut game);
        game.ended
    };
    let mut dice = game.clone();
    (0..WAYS_TRIED).find_map(|n| {
        dice.set_seed(seed ^ (n << 32) ^ 0x0DD);
        let acts = roam(&mut game.clone(), &mut dice, if n == 0 { 0 } else { 12 });
        ends(&acts).then(|| {
            let mut route = Route {
                acts,
                ..Route::default()
            };
            shorten(&mut route, ends);
            route.acts
        })
    })
}

pub fn explore(from: &[Game], runs: std::ops::Range<u64>) -> Findings {
    let mut found = Findings::default();
    let plain = play(from, &[], 0);
    if plain.ended {
        found.last_system = plain.visited.to_string();
    }
    for seed in runs {
        let mut dice = from[0].clone();
        dice.set_seed(seed ^ 0xD1CE);
        let mut game = ready(from, seed);
        let mut acts = Vec::new();
        // The first run has no random steps at all, to see whether a plain playthrough works.
        let heads_home = plain.ended && seed % 2 == 1;
        let steps = if seed == 0 { 0 } else { dice.random(14) };
        if heads_home {
            acts = careless(&from[0], &found.last_system, &mut dice);
            for act in &acts {
                perform(&mut game, act);
            }
        }
        if !heads_home {
            acts = roam(&mut game, &mut dice, steps);
        }
        found.runs += 1;
        // These count only as a check for getting stuck, because going back for what was missed
        // may still help.
        if heads_home && !game.over {
            game.pass(LONG_WAIT);
            if !game.over && *game.system() == *found.last_system {
                let key = outcome(&game);
                let from_here = |acts: &[Act]| {
                    let mut game = ready(from, seed);
                    for act in acts {
                        perform(&mut game, act);
                    }
                    game.pass(LONG_WAIT);
                    game
                };
                let same =
                    |g: &Game| !g.over && *g.system() == *found.last_system && outcome(g) == key;
                let entry = found.stuck.entry(key.clone());
                entry.and_modify(|o| o.0 += 1).or_insert_with(|| {
                    let mut route = Route {
                        acts: acts.clone(),
                        way_out: way_out(&game, seed),
                        ..Route::default()
                    };
                    shorten(&mut route, |acts| same(&from_here(acts)));
                    route.note_answers(&from_here(&route.acts));
                    (1, route)
                });
            }
        }
        play_on(&mut game);
        let route = Route {
            acts,
            ..Route::default()
        };
        let key = outcome(&game);
        found
            .outcomes
            .entry(key.clone())
            .and_modify(|o| o.0 += 1)
            .or_insert_with(|| {
                let mut route = route.clone();
                if !key.ended {
                    route.way_out = way_out(&game, seed);
                }
                shorten(&mut route, |acts| outcome(&play(from, acts, seed)) == key);
                route.note_answers(&play(from, &route.acts, seed));
                (1, route)
            });
        for problem in game.problems.difference(&from[0].problems) {
            found
                .problems
                .entry(problem.clone())
                .and_modify(|p| p.0 += 1)
                .or_insert_with(|| {
                    let mut route = route.clone();
                    shorten(&mut route, |acts| {
                        play(from, acts, seed).problems.contains(problem)
                    });
                    route.note_answers(&play(from, &route.acts, seed));
                    (1, route)
                });
        }
        for name in game.unknown {
            if !found.unknown.contains(&name) {
                found.unknown.push(name);
            }
        }
    }
    found
}

impl Findings {
    pub fn add(&mut self, other: Findings) {
        self.runs += other.runs;
        for (key, (n, route)) in other.outcomes {
            keep_shorter(&mut self.outcomes, key, n, route);
        }
        for (key, (n, route)) in other.stuck {
            keep_shorter(&mut self.stuck, key, n, route);
        }
        if self.last_system.is_empty() {
            self.last_system = other.last_system;
        }
        for (key, (n, route)) in other.problems {
            keep_shorter(&mut self.problems, key, n, route);
        }
        self.unknown.extend(other.unknown);
        self.unknown.sort_unstable();
        self.unknown.dedup();
    }
}

fn keep_shorter<K: Ord>(all: &mut BTreeMap<K, (u32, Route)>, key: K, n: u32, route: Route) {
    all.entry(key)
        .and_modify(|old| {
            old.0 += n;
            let length = |r: &Route| r.acts.len() + r.answers.len();
            if length(&route) < length(&old.1) {
                old.1 = Route {
                    way_out: old.1.way_out.take(),
                    ..route.clone()
                };
            }
            old.1.way_out = old.1.way_out.take().or_else(|| route.way_out.clone());
        })
        .or_insert((n, route));
}
