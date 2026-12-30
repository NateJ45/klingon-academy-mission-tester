//! These tests write tiny mission scripts of their own, so they need no game files.

use super::explore::{Act, explore, perform, save_point, save_points};
use super::game::{CAMERA, Game};
use super::script::{Script, variable_names};
use super::value::Value;

enum Item {
    Op(u16),
    Int(i32),
    Float(f32),
    Text(&'static str),
}
use Item::*;

type Code = Vec<Item>;

const RETURN: [u16; 6] = [0x800D, 0x8019, 0x802A, 0x8029, 0x800C, 0x801C];

/// Compiles a script with these variables, start code and procedures. Procedure 0 is unused, as
/// in the real ones, so the first of the list is number 1.
fn compile(variables: Code, start: Code, procedures: Vec<(&str, i32, Code)>) -> Script {
    let mut texts: Vec<u8> = Vec::new();
    let mut names: Vec<u8> = Vec::new();
    let add = |table: &mut Vec<u8>, text: &str| {
        let at = table.len() as u32 + 6;
        table.extend((text.len() as u16 + 1).to_be_bytes());
        table.extend(text.bytes().chain([0]));
        at
    };
    let mut write = |code: Code| {
        let mut out = Vec::new();
        for item in code {
            let (op, word) = match item {
                Op(op) => (op, None),
                Int(n) => (0xC001, Some(n as u32)),
                Float(n) => (0xA001, Some(n.to_bits())),
                Text(t) => (0x9001, Some(add(&mut texts, t))),
            };
            out.extend(op.to_be_bytes());
            out.extend(word.into_iter().flat_map(u32::to_be_bytes));
        }
        out
    };
    let mut first = vec![Op(0x802C)];
    first.extend(variables);
    first.extend([Int(0), Op(0x8003)]);
    first.extend(start);
    first.push(Op(0x8010));
    let mut bodies = vec![write(first)];
    let mut heads = vec![(add(&mut names, "nothing"), 0)];
    for (name, arguments, code) in procedures {
        let mut whole = vec![Op(0x802B)];
        whole.extend(code);
        whole.push(Int(1));
        whole.extend(RETURN.map(Op));
        bodies.push(write(whole));
        heads.push((add(&mut names, name), arguments));
    }
    let table = |t: &[u8]| [&(t.len() as u32).to_be_bytes()[..], t].concat();
    let tables = [table(&names), vec![0xFF; 4], table(&texts)].concat();
    let mut at = 46 + heads.len() * 24 + tables.len();
    let mut script = [&0xC001u16.to_be_bytes()[..], &(at as u32).to_be_bytes()].concat();
    script.extend(0x8004u16.to_be_bytes());
    script.resize(42, 0);
    script.extend((heads.len() as u32).to_be_bytes());
    for ((name, arguments), body) in heads.iter().zip(&bodies) {
        for word in [*name, 0, 0, 0, at as u32, *arguments as u32] {
            script.extend(word.to_be_bytes());
        }
        at += body.len();
    }
    script.extend(tables);
    script.extend(bodies.concat());
    Script::read(script).unwrap()
}

fn started(script: Script, names: &[&str]) -> Game {
    let mut game = Game::new(script, names.iter().map(|n| n.to_string()).collect());
    game.start();
    game
}

fn say(text: &'static str) -> [Item; 2] {
    [Text(text), Op(0x80E4)]
}

/// Puts one more ship in "Punjab" and leaves its handle in this variable.
fn ship(name: &'static str, index: &'static str, variable: i32) -> Code {
    let mut code = vec![Text("KDNC"), Op(0x80A6), Int(variable), Op(0x8013)];
    let handle = || [Int(variable), Op(0x8012)];
    code.extend(handle());
    code.extend([Text(name), Op(0x80AC)]);
    code.extend(handle());
    code.extend([Text(index), Op(0x81BB)]);
    code.extend(handle());
    code.extend([Text("Punjab"), Int(-1), Op(0x810E)]);
    code
}

#[test]
fn sums_and_shared_values_work() {
    // total := 2 + 3.5; "ab" + 1; a shared value that was never set reads as 0
    let start = vec![
        Int(2),
        Float(3.5),
        Op(0x8039),
        Int(0),
        Op(0x8013),
        Text("ab"),
        Int(1),
        Op(0x8039),
        Op(0x80E4),
    ];
    let game = started(compile(vec![Int(0)], start, vec![]), &["total"]);
    assert_eq!(game.variable("total").unwrap().to_string(), "5.50000");
    assert_eq!(game.log, ["ab1"]);
    assert!(game.problems.is_empty());
}

#[test]
fn a_wait_and_a_timer_happen_in_the_right_order() {
    let mut start = vec![Int(1), Int(5), Op(0x824F), Int(2), Op(0x8047)];
    start.extend(say("after the wait"));
    let timer = ("Timer", 0, say("timer").into());
    let mut game = started(compile(vec![], start, vec![timer]), &[]);
    assert!(game.log.is_empty());
    game.pass(3.0);
    assert_eq!(game.log, ["after the wait"]);
    game.pass(3.0);
    assert_eq!(game.log, ["after the wait", "timer"]);
}

/// A briefing with one question. The second answer never gives the player a ship.
fn question() -> Script {
    let start = vec![
        Op(0x804E),
        Int(0),
        Text("Fight?"),
        Text("sound"),
        Op(0x80DD),
        Text("yes"),
        Int(1),
        Text("sound"),
        Op(0x80DE),
        Text("no"),
        Int(2),
        Text("sound"),
        Op(0x80DE),
        Op(0x804D),
    ];
    let mut yes = ship("IKS Dewon", "10011001", 0);
    yes.extend([Int(0), Op(0x8012), Op(0x80AD)]);
    let no = say("coward").into();
    compile(vec![Int(0)], start, vec![("Yes", 0, yes), ("No", 0, no)])
}

#[test]
fn a_conversation_goes_where_the_answer_leads() {
    let game = Game::new(question(), vec![]);
    let played = save_point(game.clone()).ok().expect("the first answer");
    assert_eq!(&*played.system(), "Punjab");
    assert_eq!(played.answered, [(2, 0)]);

    let mut other = game.clone();
    assert!(perform(&mut other, &Act::Answer(2)));
    let Err(other) = save_point(other) else {
        panic!("the second answer gives no ship");
    };
    assert!(other.log.contains(&"coward".to_string()));
    // Both answers were tried, and one of them is a place to play on from.
    assert_eq!(save_points(&game).len(), 1);
}

#[test]
fn a_dying_ship_is_no_longer_counted_but_can_still_be_asked_about() {
    let mut start = vec![Int(CAMERA), Op(0x80AD)];
    start.extend(ship("USS Rauer", "20011001", 0));
    start.extend([Int(0), Op(0x8012), Int(1), Op(0x80CD)]);
    // found := ShipFindFirst("2001????"), then debug(ShipGetName(hShip))
    let death = vec![
        Text("2001????"),
        Op(0x81BF),
        Int(1),
        Op(0x8013),
        Int(0),
        Op(0x8032),
        Op(0x80E0),
        Op(0x80E4),
    ];
    let script = compile(vec![Int(0), Int(-1)], start, vec![("Death", 1, death)]);
    let mut game = started(script, &["hShip", "found"]);
    let target = game.find_ship("USS Rauer");
    assert!(target > CAMERA);
    game.destroy(target, CAMERA);
    assert_eq!(game.variable("found").unwrap().to_string(), "0");
    assert!(game.ship(target).is_none());
    assert_eq!(game.log.last().unwrap(), "USS Rauer");
}

#[test]
fn a_mission_without_an_ending_is_reported_with_the_shortest_route() {
    let found = explore(&save_points(&Game::new(question(), vec![])), 0..20);
    assert_eq!(found.runs, 20);
    assert_eq!(found.outcomes.len(), 1);
    let (outcome, (_, route)) = found.outcomes.iter().next().unwrap();
    assert!(!outcome.ended);
    assert!(route.acts.is_empty());
}

#[test]
fn a_script_that_runs_in_circles_is_stopped() {
    // The script ends with "jump to 0" and "stop". Point that jump at itself.
    let mut script = compile(vec![], vec![Int(0), Op(0x8004)], vec![]);
    let at = script.code.len() - 10;
    script.code[at + 2..at + 6].copy_from_slice(&(at as u32).to_be_bytes());
    let game = started(script, &[]);
    assert!(game.problems.iter().any(|p| p.contains("in circles")));
}

#[test]
fn steps_read_back_the_way_they_are_written() {
    for line in [
        "wait 30",
        "warp De Gaulle",
        "hail IKS T'Ong",
        "clear",
        "answer 2",
        "cloak",
    ] {
        assert_eq!(line.parse::<Act>().unwrap().to_string(), line);
    }
    for wrong in ["wait", "wait soon", "answer 0", "dance"] {
        assert!(wrong.parse::<Act>().is_err(), "{wrong}");
    }
}

#[test]
fn finds_the_names_of_the_variables() {
    let source = "import variable shared; variable a; variable b := \"x;y\", c;\n\
        variable begin d := 1; e; end\n\
        procedure P; procedure P begin variable inner; if (a) then begin a := 1; end end\n\
        variable f;";
    assert_eq!(variable_names(source), ["a", "b", "c", "d", "e", "f"]);
}

#[test]
fn texts_and_numbers_compare_as_texts() {
    use std::cmp::Ordering::Equal;
    assert_eq!(Value::from("2").compare(&Value::Int(2)), Some(Equal));
    assert_eq!(Value::Int(2).compare(&Value::Float(2.0)), Some(Equal));
}
