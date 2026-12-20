//! Packet Crossing: independent original single-player terminal adapter.
mod model;

use crate::{games::GameId, score::{Outcome, Recorder}, terminal};
use model::{Game, Move, Phase, Event, Failure, WIDTH, HEIGHT, STAGES, FRAME_MS};
use std::{collections::VecDeque, io::{self, Write}, sync::mpsc::{Receiver, RecvTimeoutError}, time::{Duration, Instant}};
const SESSION_LIMIT: Duration = Duration::from_secs(30 * 60);
const INPUT_BUDGET: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Key { Action(Move), Quit, Ignore }
#[derive(Default)]
struct Keys { escape: u8, parameters: u8 }
impl Keys {
    fn feed(&mut self, byte: u8) -> Key {
        use Move::*;
        if matches!(byte, b'q' | b'Q' | 3) { self.escape = 0; return Key::Quit; }
        if byte == 27 { self.escape = 1; self.parameters = 0; return Key::Ignore; }
        if self.escape == 1 {
            self.escape = match byte { b'[' => 2, b'O' => 3, _ => 0 };
            if self.escape != 0 { return Key::Ignore; }
        } else if self.escape >= 2 {
            if self.escape == 2 && (b'0'..=b'?').contains(&byte) {
                self.parameters += 1;
                if self.parameters >= 8 { self.escape = 0; }
                return Key::Ignore;
            }
            let ss3 = self.escape == 3;
            self.escape = 0;
            return match byte {
                b'A' => Key::Action(Up), b'B' => Key::Action(Down),
                b'D' => Key::Action(Left), b'C' => Key::Action(Right),
                b'x' if ss3 => Key::Action(Up), b'r' if ss3 => Key::Action(Down),
                b't' if ss3 => Key::Action(Left), b'v' if ss3 => Key::Action(Right),
                _ => Key::Ignore,
            };
        }
        match byte.to_ascii_lowercase() {
            b'w' | b'k' | b'8' => Key::Action(Up),
            b's' | b'j' | b'2' => Key::Action(Down),
            b'a' | b'h' | b'4' => Key::Action(Left),
            b'd' | b'l' | b'6' => Key::Action(Right),
            b'.' | b' ' | b'5' => Key::Action(Wait),
            _ => Key::Ignore,
        }
    }
}
fn collect(input: &Receiver<u8>, keys: &mut Keys, deadline: Instant) -> Result<Option<Move>, Outcome> {
    let mut movement = None;
    for _ in 0..INPUT_BUDGET {
        let now = Instant::now();
        if now >= deadline { return Ok(movement); }
        match input.recv_timeout(deadline.saturating_duration_since(now)) {
            Ok(byte) => match keys.feed(byte) {
                Key::Action(m) => movement = Some(m),
                Key::Quit => return Err(Outcome::Quit),
                Key::Ignore => {}
            },
            Err(RecvTimeoutError::Timeout) => return Ok(movement),
            Err(RecvTimeoutError::Disconnected) => return Err(Outcome::Disconnect),
        }
    }
    std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
    Ok(movement)
}
fn draw(out: &mut impl Write, g: &Game, interactive: bool, notice: &str) -> io::Result<()> {
    if interactive { write!(out, "\x1b[2J\x1b[H")?; }
    writeln!(out, "PACKET CROSSING")?;
    writeln!(out, "STAGE {}/{} {} | LIVES {} | SCORE {}", g.stage, STAGES, g.title(), g.lives, g.score)?;
    writeln!(out, "ROW {} | COL {} | MOVES {} | DELIVERED {}", g.y+1, g.x+1, g.moves, g.delivered)?;
    writeln!(out, "+{}+", "-".repeat(WIDTH))?;
    for y in 0..HEIGHT {
        write!(out, "|")?;
        for x in 0..WIDTH {
            let c = if (x, y) == (g.x, g.y) { '@' }
                else { g.glyph(x, y) };
            write!(out, "{c}")?;
        }
        writeln!(out, "|")?;
    }
    writeln!(out, "+{}+", "-".repeat(WIDTH))?;
    writeln!(out, "@ YOU G GATE = RELAY <> TRAFFIC ~ WATER [] RAFTS # WALL")?;
    writeln!(out, "WASD/HJKL/ARROWS/NUMPAD MOVE   SPACE WAIT   Q QUIT")?;
    writeln!(out, "{notice}")?;
    out.flush()
}
fn run_controlled(out: &mut impl Write, input: Receiver<u8>, rec: Option<&Recorder>, interactive: bool,
    mut pilot: Option<&mut crate::benchmark::Pilot>) -> io::Result<()> {
    let start = Instant::now();
    let seed = pilot.as_ref().map_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default().as_nanos() as u64, |p| p.rng);
    let mut game = Game::new(seed);
    let result: io::Result<Outcome> = (|| {
        let mut notice = "Reach the gate; avoid traffic and ride rafts across water.";
        draw(out, &game, interactive, notice)?;
        let mut keys = Keys::default();
        let mut route = VecDeque::new();
        let mut last_input = start;
        while start.elapsed() < SESSION_LIMIT {
            let until = (Instant::now() + Duration::from_millis(FRAME_MS)).min(start + SESSION_LIMIT);
            let action = if let Some(p) = pilot.as_deref_mut() {
                if route.is_empty() { route = game.plan(); }
                p.wait_until(until);
                if p.expired() { return Ok(Outcome::Quit); }
                p.count();
                route.pop_front()
            } else {
                match collect(&input, &mut keys, until) { Ok(a) => a, Err(o) => return Ok(o) }
            };
            if start.elapsed() >= SESSION_LIMIT { break; }
            if action.is_some() { last_input = Instant::now(); }
            if last_input.elapsed() >= Duration::from_secs(300) { break; }
            game.step(action.unwrap_or(Move::Wait));
            match game.event {
                Event::None => {},
                Event::Collision(failure) => {
                    route.clear();
                    notice = match failure {
                        Failure::Traffic => "Traffic collision! Packet lost.",
                        Failure::Water => "Packet lost in the water. Ride a raft!",
                        Failure::Swept => "Current swept packet off the board!",
                    };
                },
                Event::Relay => notice = "Relay checkpoint established.",
                Event::Delivery => { route.clear(); notice = "Packet delivered. Next crossing."; },
            }
            if game.phase == Phase::Won { notice = "CHALLENGE COMPLETE"; }
            if game.phase == Phase::Lost { notice = "NO LIVES LEFT"; }
            draw(out, &game, interactive, notice)?;
            match game.phase {
                Phase::Won => return Ok(Outcome::Cleared),
                Phase::Lost => return Ok(Outcome::Dead),
                _ => {}
            }
        }
        Ok(Outcome::Disconnect)
    })();
    if let Some(rec) = rec {
        let outcome = match &result { Ok(o) => *o, Err(_) => Outcome::OutputError };
        let _ = rec.save(game.score, game.delivered, start.elapsed().as_secs(), outcome);
    }
    result?;
    writeln!(out, "\nACCESS DENIED — SESSION CLOSED | Score {}", game.score)?;
    out.flush()
}
pub fn benchmark(pilot: &mut crate::benchmark::Pilot, out: &mut crate::benchmark::Output) -> io::Result<()> {
    let (_tx, rx) = std::sync::mpsc::channel();
    run_controlled(out, rx, None, true, Some(pilot))
}
pub fn launch() -> io::Result<()> {
    let recorder = Recorder::from_session(GameId::PacketCrossing);
    terminal::run_with_io(|out, input, interactive| run_controlled(out, input, recorder.as_ref(), interactive, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn immediate_keys_and_escape_sequences() {
        let mut k = Keys::default();
        for (seq, action) in [(b"w".as_slice(), Move::Up), (b"J", Move::Down), (b"4", Move::Left),
            (b"6", Move::Right), (b"\x1b[A", Move::Up), (b"\x1bOB", Move::Down),
            (b"\x1b[1;5D", Move::Left), (b"\x1bOv", Move::Right), (b" ", Move::Wait)] {
            for &b in &seq[..seq.len()-1] { assert_eq!(k.feed(b), Key::Ignore); }
            assert_eq!(k.feed(seq[seq.len()-1]), Key::Action(action));
        }
        assert_eq!(k.feed(b'\r'), Key::Ignore);
        assert_eq!(k.feed(3), Key::Quit);
    }
    #[test]
    fn flood_cannot_speed_up_movement() {
        let (tx, rx) = std::sync::mpsc::channel();
        for _ in 0..1000 { tx.send(b'a').unwrap(); }
        let m = collect(&rx, &mut Keys::default(), Instant::now() + Duration::from_millis(5));
        assert!(matches!(m, Ok(Some(Move::Left))));
        assert_eq!(rx.try_iter().count(), 1000-INPUT_BUDGET);
    }
    #[test]
    fn bounded_terminal_frame() {
        let mut out = Vec::new();
        draw(&mut out, &Game::new(1), false, "Reach the destination").unwrap();
        let s = String::from_utf8(out).unwrap();
        assert!(s.lines().count() <= 24);
        assert!(s.lines().all(|line| line.len() < 80));
        assert!(s.len() < 8192);
        assert!(s.contains("ROW 15 | COL 17 | MOVES 0"));
        assert!(s.contains("STAGE 1/36 TRANSIT"));
        assert!(s.contains("~ WATER [] RAFTS # WALL"));
    }
}
