//! A pretend Klingon Academy: just enough of the game for a mission script to run in.
//!
//! It keeps ships, systems, teams, timers and objectives, and calls the script when something
//! happens. It has no flying, no fighting and no pictures. Copying a `Game` is a save point.

use super::machine::{self, Thread};
use super::script::Script;
use super::value::Value;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

/// The numbers the scripts use.
pub const FRIEND: i32 = 0;
pub const NEUTRAL: i32 = 1;
pub const ENEMY: i32 = 2;
const USED: i32 = 2;
const CLOAK_IS_ON: i32 = 2;
const END_OF_MISSION_MENU: i32 = 4;
pub const CAMERA: i32 = 1;
const NORMAL_SPEED: f32 = 1.2;
/// Game seconds between the order to warp and arriving.
const WARP_TIME: f32 = 12.0;

pub struct Command {
    pub name: &'static str,
    pub arguments: usize,
    pub gives_value: bool,
}

/// Every command a script can give, from the list this repo keeps.
pub fn commands() -> Rc<HashMap<u16, Command>> {
    let list = include_str!("../../map/commands.tsv");
    let commands = list
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|line| {
            let mut parts = line.split('\t');
            let number = u16::from_str_radix(parts.next()?, 16).ok()?;
            let command = Command {
                name: parts.next()?,
                arguments: parts.next()?.parse().ok()?,
                gives_value: parts.next()? == "yes",
            };
            Some((number, command))
        });
    Rc::new(commands.collect())
}

#[derive(Clone, Default)]
pub struct Ship {
    pub name: Rc<str>,
    pub index: Rc<str>,
    pub class: Rc<str>,
    pub system: Rc<str>,
    pub place: [f32; 3],
    pub team: i32,
    pub hull: i32,
    pub hidden: bool,
    pub invulnerable: bool,
    pub uncapturable: bool,
    pub cloaked: bool,
    pub wreck: bool,
    pub gone: bool,
    pub planet: bool,
    /// Its "destroyed" handler is running. Its handle still works, but looking for ships skips it:
    /// the missions count on that when they check for "none left" there.
    dying: bool,
    warping: bool,
    course: Rc<str>,
    leader: i32,
    killer: i32,
}

#[derive(Clone)]
pub struct Objective {
    pub name: Rc<str>,
    pub text: Rc<str>,
    pub state: i32,
}

/// One thing said in a conversation, with where each answer leads: the name of another reply, or
/// a procedure.
#[derive(Clone)]
struct Reply {
    name: Value,
    text: String,
    options: Vec<Value>,
}

#[derive(Clone)]
struct Speech {
    text: String,
    time: f32,
    done: i32,
    wanted: i32,
}

#[derive(Clone)]
enum What {
    Call(i32),
    Resume(Thread),
    Then(i32),
    SpeechOver(i32),
    Arrive(i32, Rc<str>),
    Destroy(i32),
}

#[derive(Clone)]
struct Event {
    at: f32,
    order: u64,
    what: What,
}

#[derive(Clone)]
pub struct Game {
    pub script: Rc<Script>,
    commands: Rc<HashMap<u16, Command>>,
    pub names: Rc<Vec<String>>,
    pub variables: Vec<Value>,
    pub variables_from: Option<usize>,
    pub shared: HashMap<String, Value>,
    /// Text files the scripts read, by file name in small letters.
    pub files: Rc<HashMap<String, Vec<String>>>,
    pub time: f32,
    pub steps: u64,
    pub over: bool,
    /// The mission reached its closing menu.
    pub ended: bool,
    pub ships: Vec<Ship>,
    pub player: i32,
    pub objectives: Vec<Objective>,
    pub hails: Vec<i32>,
    systems: Vec<Rc<str>>,
    /// The last system the player came to. It stays known after the mission has cleaned up.
    pub visited: Rc<str>,
    entry: HashMap<String, i32>,
    exit: HashMap<String, i32>,
    /// Handlers by event name: "damage", "death", "boarded", "prewarp", "warped", and the
    /// ship system for "use Comm" or "activate Cloak".
    handlers: HashMap<String, i32>,
    relations: HashMap<(i32, i32), i32>,
    neutral_team: i32,
    events: Vec<Event>,
    order: u64,
    speeches: VecDeque<Speech>,
    speaking: bool,
    talk: Vec<Reply>,
    talk_at: Option<usize>,
    talk_number: u32,
    /// Answers for the next questions, counted from 0. Without them it is the first answer, or
    /// any answer when `guess` is on.
    pub answers: VecDeque<usize>,
    pub guess: bool,
    /// For each question so far: how many answers there were, and which one was given.
    pub answered: Vec<(usize, usize)>,
    seed: u64,
    depth: u32,
    pub keep_log: bool,
    pub log: Vec<String>,
    /// Things that went wrong, each once, with the procedure it happened in.
    pub problems: BTreeSet<String>,
    /// Commands this pretend game knows nothing about, and answers with 0.
    pub unknown: BTreeSet<&'static str>,
}

impl Game {
    pub fn new(script: Script, names: Vec<String>) -> Game {
        let camera = Ship {
            name: "external camera".into(),
            hull: 100,
            team: -1,
            ..Ship::default()
        };
        Game {
            script: Rc::new(script),
            commands: commands(),
            names: Rc::new(names),
            variables: Vec::new(),
            variables_from: None,
            shared: HashMap::new(),
            files: Rc::default(),
            time: 0.0,
            steps: 0,
            over: false,
            ended: false,
            // Handle 0 means "no ship", so the list starts with a gap.
            ships: vec![
                Ship {
                    gone: true,
                    ..Ship::default()
                },
                camera,
            ],
            player: 0,
            objectives: Vec::new(),
            hails: Vec::new(),
            systems: Vec::new(),
            visited: "".into(),
            entry: HashMap::new(),
            exit: HashMap::new(),
            handlers: HashMap::new(),
            relations: HashMap::new(),
            neutral_team: -1,
            events: Vec::new(),
            order: 0,
            speeches: VecDeque::new(),
            speaking: false,
            talk: Vec::new(),
            talk_at: None,
            talk_number: 0,
            answers: VecDeque::new(),
            guess: false,
            answered: Vec::new(),
            seed: 1,
            depth: 0,
            keep_log: true,
            log: Vec::new(),
            problems: BTreeSet::new(),
            unknown: BTreeSet::new(),
        }
    }

    // ---- what the instructions need ----

    pub fn command(&self, number: u16) -> Option<Command> {
        self.commands.get(&number).map(|c| Command { ..*c })
    }

    /// The first critical section sets the script's variables up. They live apart from then on.
    pub fn take_variables(&mut self, stack: &mut Vec<Value>) {
        if let Some(from) = self.variables_from.take() {
            // The last value is the number of arguments for the start procedure.
            let arguments = stack.pop();
            self.variables = stack.split_off(from.min(stack.len()));
            stack.extend(arguments);
        }
    }

    pub fn store(&mut self, n: usize, value: Value) -> Result<(), String> {
        *self
            .variables
            .get_mut(n)
            .ok_or("changed a variable that isn't there")? = value;
        Ok(())
    }

    /// A variable by name, if the names are known.
    pub fn variable(&self, name: &str) -> Option<&Value> {
        let n = self
            .names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(name))?;
        self.variables.get(n)
    }

    pub fn note(&mut self, text: String) {
        if self.keep_log {
            self.log.push(text);
        }
    }

    fn problem(&mut self, procedure: usize, text: &str) {
        let name = self.procedure_name(procedure);
        self.problems.insert(format!("{name}: {text}"));
    }

    fn procedure_name(&self, n: usize) -> String {
        let procedure = self.script.procedures.get(n);
        procedure.map_or("start-up".into(), |p| p.name.clone())
    }

    fn event(&mut self, delay: f32, what: What) {
        self.order += 1;
        self.events.push(Event {
            at: self.time + delay.max(0.0),
            order: self.order,
            what,
        });
    }

    pub fn after(&mut self, delay: f32, procedure: i32) {
        self.event(delay, What::Call(procedure));
    }

    pub fn resume_after(&mut self, delay: f32, thread: Thread) {
        self.event(delay, What::Resume(thread));
    }

    pub fn cancel(&mut self, procedure: i32) {
        self.events
            .retain(|e| !matches!(e.what, What::Call(p) if p == procedure));
    }

    pub fn cancel_all(&mut self) {
        self.events
            .retain(|e| !matches!(e.what, What::Call(_) | What::Resume(_)));
    }

    // ---- running ----

    /// Runs the script's set-up and its start procedure.
    pub fn start(&mut self) {
        self.run(Thread::first());
    }

    fn run(&mut self, thread: Thread) -> Option<Value> {
        if self.over {
            return None;
        }
        let name = thread.name;
        self.depth += 1;
        let result = if self.depth > 50 {
            Err("events set each other off without end".into())
        } else {
            machine::run(self, thread)
        };
        self.depth -= 1;
        result.unwrap_or_else(|e| {
            self.problem(name, &e);
            None
        })
    }

    /// Calls a procedure the way the game does, with as many arguments as it takes.
    pub fn call(&mut self, procedure: i32, arguments: &[Value]) -> Option<Value> {
        let n = usize::try_from(procedure).ok().filter(|&n| n > 0)?;
        let p = self.script.procedures.get(n)?;
        let mut all = arguments.to_vec();
        all.resize(p.arguments, Value::Int(0));
        self.run(Thread::call(p.code, n, all))
    }

    pub fn call_by_name(&mut self, name: &str, arguments: &[Value]) -> Option<Value> {
        let n = self.script.find(name)?;
        self.call(n as i32, arguments)
    }

    /// Calls a handler that may say "no" by giving back FALSE.
    fn ask(&mut self, handler: &str, arguments: &[Value]) -> bool {
        match self.handlers.get(handler) {
            Some(&procedure) => self.call(procedure, arguments).is_none_or(|v| v.truth()),
            None => true,
        }
    }

    /// Lets this much game time pass, or less if the mission ends.
    pub fn pass(&mut self, seconds: f32) {
        let end = self.time + seconds;
        while !self.over {
            let next = (0..self.events.len()).min_by(|&a, &b| {
                let (a, b) = (&self.events[a], &self.events[b]);
                a.at.total_cmp(&b.at).then(a.order.cmp(&b.order))
            });
            let Some(next) = next.filter(|&n| self.events[n].at <= end) else {
                break;
            };
            let event = self.events.swap_remove(next);
            self.time = self.time.max(event.at);
            self.happen(event.what);
        }
        self.time = self.time.max(end);
    }

    fn happen(&mut self, what: What) {
        match what {
            What::Call(procedure) => {
                self.call(procedure, &[]);
            }
            What::Then(procedure) => {
                self.call(procedure, &[0.into()]);
            }
            What::Resume(thread) => {
                self.run(thread);
            }
            What::SpeechOver(done) => {
                self.speaking = false;
                self.call(done, &[0.into()]);
                self.next_speech();
            }
            What::Arrive(ship, system) => self.arrive(ship, system),
            What::Destroy(ship) => self.destroy(ship, ship),
        }
    }

    fn next_speech(&mut self) {
        while !self.speaking && !self.over {
            let Some(speech) = self.speeches.pop_front() else {
                return;
            };
            if speech.wanted > 0
                && !self
                    .call(speech.wanted, &[0.into()])
                    .is_none_or(|v| v.truth())
            {
                continue;
            }
            self.note(format!("[says] {}", speech.text));
            self.speaking = true;
            self.event(speech.time, What::SpeechOver(speech.done));
        }
    }

    // ---- conversations ----

    pub fn talk_start(&mut self) -> u32 {
        self.talk.clear();
        self.talk_at = None;
        self.talk_number += 1;
        self.talk_number
    }

    pub fn talk_reply(&mut self, name: Value, text: &Value) {
        self.talk.push(Reply {
            name,
            text: text.to_string(),
            options: Vec::new(),
        });
    }

    pub fn talk_option(&mut self, target: Value) {
        if let Some(reply) = self.talk.last_mut() {
            reply.options.push(target);
        }
    }

    /// Takes a conversation one step on. Gives back how long the next line takes, or nothing
    /// when the conversation is over.
    pub fn talk_on(&mut self, number: u32) -> Option<f32> {
        // An answer may have opened a conversation of its own.
        if number != self.talk_number {
            return None;
        }
        let next = match self.talk_at.and_then(|n| self.talk.get(n)) {
            None => 0,
            Some(reply) => {
                let options = reply.options.clone();
                if options.is_empty() {
                    self.talk.clear();
                    return None;
                }
                let target = options[self.answer(options.len())].clone();
                match target {
                    Value::Int(procedure) => {
                        self.talk.clear();
                        self.talk_at = None;
                        self.call(procedure, &[]);
                        if number != self.talk_number {
                            return None;
                        }
                        0
                    }
                    name => {
                        let name = name.to_string();
                        let at = self.talk.iter().position(|r| r.name.to_string() == name);
                        at.unwrap_or(usize::MAX)
                    }
                }
            }
        };
        let text = self.talk.get(next)?.text.clone();
        self.note(format!("[says] {text}"));
        self.talk_at = Some(next);
        Some(3.0)
    }

    fn answer(&mut self, options: usize) -> usize {
        if options < 2 {
            return 0;
        }
        let answer = match self.answers.pop_front() {
            Some(n) => n.min(options - 1),
            None if self.guess => self.random(options as i32) as usize - 1,
            None => 0,
        };
        self.answered.push((options, answer));
        self.note(format!("[answers] number {} of {options}", answer + 1));
        answer
    }

    // ---- ships ----

    pub fn ship(&self, handle: i32) -> Option<&Ship> {
        let ship = self.ships.get(usize::try_from(handle).ok()?)?;
        (!ship.gone).then_some(ship)
    }

    fn ship_mut(&mut self, handle: i32) -> Option<&mut Ship> {
        let ship = self.ships.get_mut(usize::try_from(handle).ok()?)?;
        (!ship.gone).then_some(ship)
    }

    /// Every ship still there, without the camera.
    pub fn present(&self) -> impl Iterator<Item = (i32, &Ship)> {
        let ships = self.ships.iter().enumerate().skip(2);
        ships
            .filter(|(_, s)| !s.gone && !s.planet && !s.dying)
            .map(|(n, s)| (n as i32, s))
    }

    /// Whether one of the script's lists holds this name: the ships still to come are in one.
    fn is_listed(&self, name: &str) -> bool {
        let name = format!("#{}#", name.to_lowercase());
        let holds = |v: &Value| matches!(v, Value::Text(t) if t.to_lowercase().contains(&name));
        self.variables.iter().any(holds)
    }

    /// A planet, moon or star. The map of a system isn't in the script, so a name that isn't a
    /// ship's counts as one of these.
    fn planet(&mut self, name: Rc<str>) -> i32 {
        let same = |s: &Ship| s.name.eq_ignore_ascii_case(&name);
        if let Some(n) = self.ships.iter().position(same) {
            return if self.ships[n].planet { n as i32 } else { 0 };
        }
        if self.is_listed(&name) {
            return 0;
        }
        self.ships.push(Ship {
            name,
            hull: 100,
            team: -1,
            planet: true,
            invulnerable: true,
            ..Ship::default()
        });
        self.ships.len() as i32 - 1
    }

    pub fn find_ship(&self, name: &str) -> i32 {
        if name.eq_ignore_ascii_case("external camera") {
            return CAMERA;
        }
        let mut ships = self.present();
        let found = ships.find(|(_, s)| s.name.eq_ignore_ascii_case(name));
        found.map_or(0, |(n, _)| n)
    }

    fn by_index(&self, index: &str) -> i32 {
        let found = self.present().find(|(_, s)| *s.index == *index);
        found.map_or(0, |(n, _)| n)
    }

    /// The next ship after this one whose index fits a mask such as `1111????`.
    fn by_mask(&self, after: i32, mask: &str) -> i32 {
        let found = self
            .present()
            .find(|(n, s)| *n > after && fits(&s.index, mask));
        found.map_or(0, |(n, _)| n)
    }

    pub fn relation(&self, a: i32, b: i32) -> i32 {
        if a == b {
            return FRIEND;
        }
        let known = self.relations.get(&(a.min(b), a.max(b))).copied();
        known.unwrap_or(if a == self.neutral_team || b == self.neutral_team {
            NEUTRAL
        } else {
            ENEMY
        })
    }

    pub fn is_enemy(&self, ship: &Ship) -> bool {
        let player = self.ship(self.player);
        player.is_some_and(|p| self.relation(p.team, ship.team) == ENEMY)
    }

    pub fn system(&self) -> Rc<str> {
        self.ship(self.player)
            .map_or("".into(), |s| s.system.clone())
    }

    /// The systems the mission reacts to, in the order it set them up.
    pub fn systems(&self) -> Vec<Rc<str>> {
        self.systems.clone()
    }

    fn distance(&self, a: i32, b: i32) -> Option<f32> {
        let (a, b) = (self.ship(a)?, self.ship(b)?);
        let squares = a.place.iter().zip(b.place).map(|(a, b)| (a - b) * (a - b));
        (a.system == b.system).then(|| squares.sum::<f32>().sqrt())
    }

    /// A ship sets off for another system, with its wingmen.
    pub fn warp(&mut self, handle: i32, system: &str) {
        let Some(ship) = self.ship_mut(handle).filter(|s| !s.warping && !s.wreck) else {
            return;
        };
        if ship.system.eq_ignore_ascii_case(system) {
            return;
        }
        ship.course = system.into();
        if !self.ask("prewarp", &[handle.into()]) {
            return;
        }
        if let Some(ship) = self.ship_mut(handle) {
            ship.warping = true;
        }
        self.event(WARP_TIME, What::Arrive(handle, system.into()));
        let wing: Vec<i32> = self
            .present()
            .filter(|(_, s)| s.leader == handle)
            .map(|(n, _)| n)
            .collect();
        for n in wing {
            let together = self.ship(n).map(|s| &s.system) == self.ship(handle).map(|s| &s.system);
            if together {
                self.warp(n, system);
            }
        }
    }

    fn arrive(&mut self, handle: i32, system: Rc<str>) {
        let Some(ship) = self.ship_mut(handle) else {
            return;
        };
        ship.warping = false;
        self.move_to(handle, system);
        self.ask("warped", &[handle.into()]);
    }

    /// Puts a ship in a system. When it is the player's, the script hears about it.
    pub fn move_to(&mut self, handle: i32, system: Rc<str>) {
        let Some(ship) = self.ship_mut(handle) else {
            return;
        };
        let old = std::mem::replace(&mut ship.system, system.clone());
        if handle == self.player && old != system {
            self.change_system(&old, &system);
        }
    }

    fn change_system(&mut self, old: &str, new: &str) {
        if !new.is_empty() && self.player != CAMERA {
            self.visited = new.into();
        }
        if let Some(&procedure) = self.exit.get(&old.to_lowercase()) {
            self.call(procedure, &[]);
        }
        if let Some(&procedure) = self.entry.get(&new.to_lowercase()) {
            self.call(procedure, &[]);
        }
    }

    pub fn destroy(&mut self, handle: i32, killer: i32) {
        let Some(ship) = self.ship_mut(handle) else {
            return;
        };
        if ship.wreck {
            ship.gone = true;
            return;
        }
        if ship.dying {
            return;
        }
        ship.killer = killer;
        ship.hull = 0;
        ship.dying = true;
        let dies = self.ask("death", &[handle.into()]);
        if let Some(ship) = self.ships.get_mut(handle as usize) {
            ship.gone |= dies;
            ship.dying = false;
        }
    }

    /// Damages a ship the way a hit does. At no hull left, it is destroyed.
    pub fn hit(&mut self, handle: i32, amount: i32, from: i32) {
        let safe = self.ship(handle).is_none_or(|s| s.invulnerable);
        if safe {
            return;
        }
        self.ask(
            "damage",
            &[handle.into(), amount.into(), 1.into(), from.into()],
        );
        if let Some(ship) = self.ship_mut(handle) {
            ship.hull = (ship.hull - amount).max(0);
            if ship.hull == 0 {
                self.destroy(handle, from);
            }
        }
    }

    pub fn use_on(&mut self, what: &str, target: i32) {
        self.ask(&format!("use {what}"), &[target.into(), USED.into()]);
    }

    pub fn set_cloak(&mut self, on: bool) {
        let state = if on { USED } else { 0 };
        if self.ask("activate Cloak", &[state.into()])
            && let Some(ship) = self.ship_mut(self.player)
        {
            ship.cloaked = on;
        }
    }

    /// Marines take a ship. Only the first take-over counts in most missions.
    pub fn capture(&mut self, handle: i32, by: i32) {
        const CAPTURED: i32 = i32::MIN;
        if self.ship(handle).is_some_and(|s| !s.uncapturable) {
            self.ask(
                "boarded",
                &[handle.into(), by.into(), (CAPTURED | 10).into()],
            );
        }
    }

    pub fn random(&mut self, below: i32) -> i32 {
        // xorshift: the same seed always gives the same game.
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        1 + (self.seed % below.max(1) as u64) as i32
    }

    pub fn set_seed(&mut self, seed: u64) {
        self.seed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    }

    // ---- the commands ----

    pub fn run_command(
        &mut self,
        name: &'static str,
        a: &[Value],
        procedure: usize,
    ) -> Option<Value> {
        let text = |n: usize| -> Rc<str> {
            match &a[n] {
                Value::Text(t) => t.clone(),
                other => other.to_string().into(),
            }
        };
        let int = |n: usize| a[n].int();
        if name.starts_with("aicommandwith") {
            self.order(&text(0), &a[1..], procedure);
            return None;
        }
        // Commands about one ship: say so when that ship isn't there.
        let about_ship = name.starts_with("ship") && !name.starts_with("shipfind")
            || matches!(
                name,
                "addhail" | "moveto" | "moveobject" | "getsystemname" | "getshipstat" | "getpos"
            );
        let excused = matches!(
            name,
            "shipsetplayer"
                | "shipgetstatus"
                | "ship_isinmask"
                | "shipdamagehandler"
                | "shipdeathhandler"
                | "shipgetname"
        );
        if about_ship && !excused && self.ship(int(0)).is_none() {
            self.problem(procedure, &format!("{name} on a ship that isn't there"));
        }
        let ship = |g: &Game| g.ship(int(0)).cloned().unwrap_or_default();
        Some(match name {
            "debug" => {
                if self.keep_log {
                    let text = text(0).to_string();
                    self.log.push(text);
                }
                return None;
            }
            // texts and numbers
            "strlen" => (text(0).len() as i32).into(),
            "atoi" => int(0).into(),
            "random" => self.random(int(0)).into(),
            "tokenize" => tokenize(&text(0), &a[1], &a[2]),
            "getnthwordinstring" => {
                let whole = text(0);
                let word = whole.split_whitespace().nth(int(1).max(0) as usize);
                word.unwrap_or("").into()
            }
            "getsubstring" => {
                let whole = text(0);
                let from = (int(1).max(0) as usize).min(whole.len());
                // the character at the end position is part of the answer
                let end = (int(2) + 1).clamp(from as i32, whole.len() as i32) as usize;
                whole.get(from..end).unwrap_or("").into()
            }
            "getlinefromfile" => {
                let path = text(0).to_lowercase();
                let file = self.files.get(path.rsplit('\\').next().unwrap_or(""));
                let line = file.and_then(|f| f.get(int(1).max(1) as usize - 1));
                line.map_or("EOF", |l| l).into()
            }
            // timers
            "addtimedelaycallback" => {
                self.after(a[1].float(), int(0));
                return None;
            }
            "deletetimedelaycallback" => {
                self.cancel(int(0));
                return None;
            }
            "deletealltimedelaycallbacks" => {
                self.cancel_all();
                return None;
            }
            // ships
            "loadshipstate" | "loadship" | "loadshipat" => {
                self.ships.push(Ship {
                    class: text(0),
                    hull: 100,
                    team: -1,
                    ..Ship::default()
                });
                (self.ships.len() as i32 - 1).into()
            }
            "deleteobject" => {
                if let Some(ship) = self.ship_mut(int(0)) {
                    ship.gone = true;
                }
                self.hails.retain(|&h| h != int(0));
                return None;
            }
            "validshiphandle" => self.ship(int(0)).is_some().into(),
            "findobj" => match self.find_ship(&text(0)) {
                0 => self.planet(text(0)).into(),
                n => n.into(),
            },
            "iscelestial" => ship(self).planet.into(),
            "shipfindbyindex" => self.by_index(&text(0)).into(),
            "shipfindfirst" => self.by_mask(0, &text(0)).into(),
            "shipfindnext" => self.by_mask(int(0), &text(1)).into(),
            "shipgetname" => ship(self).name.to_string().as_str().into(),
            "shipgetindex" => match ship(self).index {
                index if index.is_empty() => 0.into(),
                index => Value::Text(index),
            },
            "getshipclass" => Value::Text(ship(self).class),
            "getsystemname" => Value::Text(ship(self).system),
            "shipgetjamteam" => ship(self).team.into(),
            "getteambyindex" => {
                let found = self.by_index(&text(0));
                self.ship(found).map_or(0, |s| s.team).into()
            }
            "getpos" => Value::Float(ship(self).place[int(1).clamp(0, 2) as usize]),
            "getobjradius" => 100.into(),
            "shipcheckresource" => self.ship(int(0)).is_some().into(),
            "getshipstat" if text(1).eq_ignore_ascii_case("hull") => ship(self).hull.into(),
            "getshipstat" | "getshippower" => {
                (if self.ship(int(0)).is_some() { 100 } else { 0 }).into()
            }
            "countpeople" => match (self.ship(int(0)).is_some(), int(1), int(2)) {
                (true, 0, 0) => 300.into(),
                (true, 1, 0) => 40.into(),
                _ => 0.into(),
            },
            "shipgetresflags" => {
                let on = ship(self).cloaked && text(1).eq_ignore_ascii_case("cloak");
                (if on { CLOAK_IS_ON } else { 0 }).into()
            }
            "getkillcredit" => ship(self).killer.into(),
            "shipgetwarpname" => Value::Text(ship(self).course),
            "shipgetstatus" => {
                let index = text(0);
                // The latest ship with this index counts: never made, destroyed, wreck, active.
                let last = self.ships.iter().skip(2).rfind(|s| s.index == index);
                match last {
                    None => 0,
                    Some(s) if s.gone => 1,
                    Some(s) if s.wreck => 2,
                    Some(_) => 3,
                }
                .into()
            }
            "ship_isinmask" => {
                let (index, mask) = (ship(self).index, format!("{:?<8}", text(1)));
                fits(&index, &mask).into()
            }
            "getNearestEnemy" => {
                let me = ship(self);
                let near = self.present().filter(|(n, s)| {
                    *n != int(0)
                        && s.system == me.system
                        && !s.wreck
                        && self.relation(me.team, s.team) == ENEMY
                });
                let near = near.min_by(|a, b| {
                    let far = |n| self.distance(int(0), n).unwrap_or(f32::MAX);
                    far(a.0).total_cmp(&far(b.0))
                });
                near.map_or(0, |(n, _)| n).into()
            }
            "objectrange" => {
                let near = self
                    .distance(int(0), int(1))
                    .is_some_and(|d| d <= a[2].float());
                near.into()
            }
            "getteamrelationship" => self.relation(int(0), int(1)).into(),
            "makeuncapturable" => {
                if let Some(ship) = self.ship_mut(int(0)) {
                    ship.uncapturable = true;
                }
                1.into()
            }
            "shipname"
            | "shipsetindex"
            | "shipsethidden"
            | "shipsetjamteam"
            | "shipsetinvulnerable"
            | "setwarpname"
            | "moveobject" => {
                if let Some(ship) = self.ship_mut(int(0)) {
                    match name {
                        "shipname" => ship.name = text(1),
                        "shipsetindex" => ship.index = text(1),
                        "shipsethidden" => ship.hidden = int(1) != 0,
                        "shipsetjamteam" => ship.team = int(1),
                        "shipsetinvulnerable" => ship.invulnerable = int(1) != 0,
                        "setwarpname" => ship.course = text(1),
                        _ => ship.place = [1, 2, 3].map(|n| a[n].float()),
                    }
                }
                return None;
            }
            "moveto" => {
                self.move_to(int(0), text(1));
                return None;
            }
            "shipsetplayer" => {
                let old = self.system();
                self.player = int(0);
                self.note(format!(
                    "[player] ship {} at {:.0} seconds",
                    self.player, self.time
                ));
                let new = self.system();
                if old != new {
                    self.change_system("", &new);
                }
                return None;
            }
            "setteamrelationship" => {
                let key = (int(0).min(int(1)), int(0).max(int(1)));
                self.relations.insert(key, int(2));
                return None;
            }
            "setneutralteam" => {
                self.neutral_team = int(0);
                return None;
            }
            "addhail" | "removehail" => {
                self.hails.retain(|&h| h != int(1));
                if name == "addhail" {
                    self.hails.push(int(1));
                }
                return None;
            }
            "blowshipup" | "shipwarpcorebreach" => {
                self.event(1.0, What::Destroy(int(0)));
                return None;
            }
            "shiphulkifyship" => {
                if self.ship(int(0)).is_some_and(|s| !s.wreck) {
                    self.ask("death", &[int(0).into()]);
                    if let Some(ship) = self.ship_mut(int(0)) {
                        ship.wreck = true;
                    }
                }
                return None;
            }
            // events
            "registersolarsystem" => {
                if !self.systems.contains(&text(0)) {
                    self.systems.push(text(0));
                }
                self.entry.insert(text(0).to_lowercase(), int(1));
                return None;
            }
            "regsolarsystemexit" => {
                self.exit.insert(text(0).to_lowercase(), int(1));
                return None;
            }
            "shipdamagehandler" | "shipdeathhandler" | "boardedhandler" => {
                let what = name.trim_start_matches("ship").trim_end_matches("handler");
                self.handlers.insert(what.into(), int(1));
                return None;
            }
            "setprewarp" => {
                self.handlers.insert("prewarp".into(), int(0));
                return None;
            }
            "setwarpcomplete" => {
                self.handlers.insert("warped".into(), int(0));
                return None;
            }
            "setusehandler" => {
                self.handlers.insert(format!("use {}", text(1)), int(2));
                return None;
            }
            "setactivatehandler" => {
                self.handlers
                    .insert(format!("activate {}", text(1)), int(2));
                return None;
            }
            "mmsayreply" => {
                self.talk_reply(a[0].clone(), &a[1]);
                return None;
            }
            "mmsayoption" => {
                self.talk_option(a[1].clone());
                return None;
            }
            // speech and pictures: they take time, then the script goes on
            "addhuddialog" => {
                self.speeches.push_back(Speech {
                    text: text(1).to_string(),
                    time: a[3].float(),
                    done: int(5),
                    wanted: int(6),
                });
                if !self.speaking {
                    self.next_speech();
                }
                return None;
            }
            "addlbxdialog" | "addlbxtitle" | "addlbxstardate" => {
                self.event(3.0, What::Then(int(a.len() - 1)));
                return None;
            }
            // objectives
            "shipaddobjective" => {
                self.objectives.push(Objective {
                    name: text(1),
                    text: text(2),
                    state: 0,
                });
                return None;
            }
            "shipsetobjectivestate" => {
                let name = text(1);
                let new = int(2);
                let found = self.objectives.iter_mut().find(|o| o.name == name);
                let old = found.map(|o| std::mem::replace(&mut o.state, new));
                match old {
                    None => self.problem(procedure, &format!("no objective called {name}")),
                    Some(1 | 2) if new >= 5 => {
                        self.problem(procedure, &format!("{name} had passed and now fails"));
                    }
                    _ => {}
                }
                return None;
            }
            "mainmenu" => {
                if int(5) == END_OF_MISSION_MENU {
                    self.over = true;
                    self.ended = true;
                }
                return None;
            }
            "getgamespeed" => Value::Float(NORMAL_SPEED),
            "getexperience" => Value::Float(1.0),
            _ => {
                let gives = self
                    .commands
                    .values()
                    .any(|c| c.name == name && c.gives_value);
                if gives {
                    self.unknown.insert(name);
                }
                0.into()
            }
        })
    }

    /// An order to a ship. The ones that only change how it flies are left out.
    fn order(&mut self, order: &str, a: &[Value], procedure: usize) {
        let handle = a[0].int();
        if self.ship(handle).is_none() {
            self.problem(
                procedure,
                &format!("order {order} to a ship that isn't there"),
            );
            return;
        }
        match order {
            "WarpToLocationInAnotherSystem" => self.warp(handle, &a[1].to_string()),
            "Cloak" | "StayCloaked" | "Uncloak" | "StayUncloaked" => {
                let on = matches!(order, "Cloak" | "StayCloaked");
                if handle == self.player && self.ship(handle).is_some_and(|s| s.cloaked != on) {
                    self.set_cloak(on);
                }
                if let Some(ship) = self.ship_mut(handle) {
                    ship.cloaked = on;
                }
            }
            "AddWingman" => {
                let leader = a[1].int();
                self.ship_mut(handle).unwrap().leader = leader;
            }
            "DeleteWingman" => self.ship_mut(handle).unwrap().leader = 0,
            "MoveShipToUnoccupiedSpaceNear" => {
                self.ship_mut(handle).unwrap().place = [1, 2, 3].map(|n| a[n].float());
            }
            _ => {}
        }
    }
}

/// Does an index such as `11111001` fit a mask such as `1111????`?
fn fits(index: &str, mask: &str) -> bool {
    index.len() == mask.len()
        && index
            .bytes()
            .zip(mask.bytes())
            .all(|(i, m)| m == b'?' || i == m)
}

/// Gives the part of a list after `before`, up to the next `mark`. This is how the scripts read
/// their lists, which look like `1|#Punjab#2|#De Gaulle#`.
fn tokenize(list: &str, before: &Value, mark: &Value) -> Value {
    let mark = match mark {
        Value::Int(n) => u8::try_from(*n).unwrap_or(0),
        other => other.to_string().bytes().next().unwrap_or(0),
    };
    let rest = match before {
        Value::Int(0) => Some(list),
        before => {
            let before = before.to_string();
            let after = list.find(&before).map(|n| &list[n + before.len()..]);
            after.and_then(|r| r.bytes().position(|b| b == mark).map(|n| &r[n + 1..]))
        }
    };
    match rest {
        Some(rest) => {
            let end = rest.bytes().position(|b| b == mark).unwrap_or(rest.len());
            rest[..end].into()
        }
        None => 0.into(),
    }
}
