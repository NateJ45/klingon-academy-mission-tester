//! Runs the basic instructions of a mission script: sums, comparisons, jumps and calls.
//! Everything that needs a game (ships, systems, dialogue) is in `game.rs`.

use super::game::Game;
use super::value::Value;
use std::cmp::Ordering;

/// One piece of script that is running, or waiting to go on. The game calls a script many times
/// over (an event here, a timer there), and each call gets a stack of its own.
#[derive(Clone, Default)]
pub struct Thread {
    stack: Vec<Value>,
    returns: Vec<Value>,
    base: usize,
    at: usize,
    pub name: usize,
    /// The conversation this piece of script opened.
    talk: u32,
}

/// Returning here ends the call.
const OUTSIDE: i32 = -1;
/// More instructions than any real call needs. Past it, the script is in an endless loop.
const LIMIT: u64 = 20_000_000;

impl Thread {
    /// Starts at the very first instruction, which sets up the script's variables.
    pub fn first() -> Thread {
        Thread::default()
    }

    pub fn call(at: usize, name: usize, mut arguments: Vec<Value>) -> Thread {
        arguments.push(Value::Int(arguments.len() as i32));
        Thread {
            stack: arguments,
            returns: vec![Value::Int(OUTSIDE)],
            base: 0,
            at,
            name,
            talk: 0,
        }
    }

    fn pop(&mut self) -> Result<Value, String> {
        self.stack
            .pop()
            .ok_or("took a value that isn't there".into())
    }
}

/// Runs until the call returns. `None` means that it stopped to wait or that the mission is over.
pub fn run(game: &mut Game, mut t: Thread) -> Result<Option<Value>, String> {
    let script = game.script.clone();
    let code = &script.code;
    let start = game.steps;
    loop {
        if game.over {
            return Ok(None);
        }
        game.steps += 1;
        if game.steps - start > LIMIT {
            return Err("runs in circles and never stops".into());
        }
        let Some(op) = code.get(t.at..t.at + 2) else {
            return Err(format!("jumped outside the script, to {:#x}", t.at));
        };
        let op = u16::from_be_bytes([op[0], op[1]]);
        t.at += 2;
        if matches!(op, 0xC001 | 0xA001 | 0x9001 | 0x9801) {
            let Some(bytes) = code.get(t.at..t.at + 4) else {
                return Err("the script is cut short".into());
            };
            let word = u32::from_be_bytes(bytes.try_into().unwrap());
            t.at += 4;
            t.stack.push(match op {
                0xC001 => Value::Int(word as i32),
                0xA001 => Value::Float(f32::from_bits(word)),
                _ => {
                    // The same instruction is used for texts and for the names of shared
                    // variables, and only the one after it tells which is meant.
                    let next = code.get(t.at..t.at + 2).unwrap_or(&[0, 0]);
                    let shared = matches!(next, [0x80, 0x14..=0x16]);
                    let text = if shared {
                        script.name(word)
                    } else {
                        script.text(word)
                    };
                    Value::Text(text.cloned().unwrap_or_else(|| "".into()))
                }
            });
            continue;
        }
        match op {
            0x8000 | 0x8002 | 0x804A | 0x804B => {}
            0x8003 => game.take_variables(&mut t.stack),
            0x8004 => t.at = t.pop()?.int() as usize,
            0x8005 => {
                let called = t.pop()?.int() as usize;
                let procedure = script.procedures.get(called);
                t.at = procedure.ok_or("called a procedure that isn't there")?.code;
            }
            // call ... in ...
            0x8006 => {
                let procedure = t.pop()?.int();
                let delay = t.pop()?.float();
                game.after(delay, procedure);
            }
            0x800C => {
                let value = t.returns.pop().ok_or("lost its way back")?;
                t.stack.push(value);
            }
            0x800D => {
                let value = t.pop()?;
                t.returns.push(value);
            }
            0x800E | 0x8010 | 0x8011 => {
                if t.returns.is_empty() && op == 0x8010 {
                    return Ok(None);
                }
                game.note("The script stopped itself.".into());
                game.over = true;
                return Ok(None);
            }
            0x8012 => {
                let n = t.pop()?.int();
                let value = game.variables.get(n as usize);
                t.stack
                    .push(value.cloned().ok_or("read a variable that isn't there")?);
            }
            0x8013 => {
                let n = t.pop()?.int() as usize;
                let value = t.pop()?;
                game.store(n, value)?;
            }
            0x8014 => {
                let name = t.pop()?.to_string().to_lowercase();
                t.stack
                    .push(game.shared.get(&name).cloned().unwrap_or(Value::Int(0)));
            }
            0x8015 => {
                let name = t.pop()?.to_string().to_lowercase();
                let value = t.pop()?;
                game.shared.insert(name, value);
            }
            0x8016 => {
                let name = t.pop()?.to_string().to_lowercase();
                game.shared.entry(name).or_insert(Value::Int(0));
            }
            0x8019 => {
                let n = t.returns.len();
                if n < 2 {
                    return Err("lost its way back".into());
                }
                t.returns.swap(n - 1, n - 2);
            }
            0x801A => {
                t.pop()?;
            }
            0x801B => {
                let top = t.stack.last().cloned().ok_or("copied nothing")?;
                t.stack.push(top);
            }
            0x801C => {
                let back = t.returns.pop().ok_or("lost its way back")?.int();
                if back == OUTSIDE {
                    return Ok(Some(t.stack.pop().unwrap_or(Value::Int(0))));
                }
                t.at = back as usize;
            }
            0x8029 => t.base = t.returns.pop().ok_or("lost its way back")?.int() as usize,
            0x802A => t.stack.truncate(t.base),
            0x802B => {
                let arguments = t.pop()?.int() as usize;
                t.returns.push(Value::Int(t.base as i32));
                t.base = t
                    .stack
                    .len()
                    .checked_sub(arguments)
                    .ok_or("too few arguments")?;
            }
            0x802C => game.variables_from = Some(t.stack.len()),
            0x802F => {
                let yes = t.pop()?.truth();
                let otherwise = t.pop()?.int();
                if !yes {
                    t.at = otherwise as usize;
                }
            }
            // `while` keeps the way out on the stack for the next round.
            0x8030 => {
                if !t.pop()?.truth() {
                    t.at = t.pop()?.int() as usize;
                }
            }
            0x8031 => {
                let n = t.base + t.pop()?.int() as usize;
                let value = t.pop()?;
                *t.stack
                    .get_mut(n)
                    .ok_or("changed a variable that isn't there")? = value;
            }
            0x8032 => {
                let n = t.base + t.pop()?.int() as usize;
                let value = t.stack.get(n).cloned();
                t.stack
                    .push(value.ok_or("read a variable that isn't there")?);
            }
            0x8033..=0x8038 => {
                let b = t.pop()?;
                let a = t.pop()?;
                let order = a.compare(&b);
                let yes = match op {
                    0x8033 => order == Some(Ordering::Equal),
                    0x8034 => order != Some(Ordering::Equal),
                    0x8035 => order.is_some_and(|o| o.is_le()),
                    0x8036 => order.is_some_and(|o| o.is_ge()),
                    0x8037 => order.is_some_and(|o| o.is_lt()),
                    _ => order.is_some_and(|o| o.is_gt()),
                };
                t.stack.push(yes.into());
            }
            0x8039 => {
                let b = t.pop()?;
                let a = t.pop()?;
                t.stack.push(a.add(&b));
            }
            0x803A..=0x803D => {
                let b = t.pop()?;
                let a = t.pop()?;
                let sign = ['-', '*', '/', '%'][usize::from(op - 0x803A)];
                t.stack.push(a.sum(sign, &b).ok_or("divided by zero")?);
            }
            0x803E..=0x8042 => {
                let b = t.pop()?;
                let a = t.pop()?;
                t.stack.push(match op {
                    0x803E => (a.truth() && b.truth()).into(),
                    0x803F => (a.truth() || b.truth()).into(),
                    0x8040 => Value::Int(a.int() & b.int()),
                    0x8041 => Value::Int(a.int() | b.int()),
                    _ => Value::Int(a.int() ^ b.int()),
                });
            }
            0x8043 => {
                let a = t.pop()?.int();
                t.stack.push(Value::Int(!a));
            }
            0x8044 => {
                let a = t.pop()?.int();
                t.stack.push(Value::Int(a));
            }
            0x8045 => {
                let a = t.pop()?.truth();
                t.stack.push((!a).into());
            }
            0x8046 => {
                let a = t.pop()?;
                t.stack.push(match a {
                    Value::Float(n) => Value::Float(-n),
                    a => Value::Int(a.int().wrapping_neg()),
                });
            }
            0x8047 => {
                let delay = t.pop()?.float();
                game.resume_after(delay, t);
                return Ok(None);
            }
            0x8048 => {
                let procedure = t.pop()?.int();
                game.cancel(procedure);
            }
            0x8049 => game.cancel_all(),
            // Starting another script beside this one, which only the menus do.
            0x8009..=0x800B => {
                t.pop()?;
            }
            // Conversations. The script lists what is said and the answers, then waits at 804D
            // until the player is through with it.
            0x804E => t.talk = game.talk_start(),
            0x804D => {
                if let Some(delay) = game.talk_on(t.talk) {
                    t.at -= 2;
                    game.resume_after(delay, t);
                    return Ok(None);
                }
            }
            0x8050 => {
                t.pop()?;
            }
            0x8052 => {
                let text = t.pop()?;
                let name = t.pop()?;
                game.talk_reply(name, &text);
            }
            0x8053 => {
                let target = t.pop()?;
                t.pop()?;
                game.talk_option(target);
            }
            0x8060.. => {
                let command = game
                    .command(op)
                    .ok_or(format!("unknown instruction {op:04X}"))?;
                let from = t.stack.len().checked_sub(command.arguments);
                let arguments = t.stack.split_off(from.ok_or("too few arguments")?);
                let value = game.run_command(command.name, &arguments, t.name);
                if command.gives_value {
                    t.stack.push(value.unwrap_or(Value::Int(0)));
                }
            }
            _ => return Err(format!("unknown instruction {op:04X}")),
        }
    }
}
