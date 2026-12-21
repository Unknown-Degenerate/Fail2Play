#[allow(dead_code)]
#[path = "../../../src/games/packet_crossing/model.rs"]
mod model;
use model::{Game, Move, Phase, Event, Failure, WIDTH, HEIGHT};

fn emit(g: &Game, seed: u64, key: char) {
    let mut hash = 14695981039346656037u64;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            hash = (hash ^ g.glyph(x,y) as u64).wrapping_mul(1099511628211);
        }
    }
    let phase = match g.phase { Phase::Playing=>0, Phase::Won=>1, Phase::Lost=>2 };
    let event = match g.event {
        Event::None=>0, Event::Collision(Failure::Traffic)=>1,
        Event::Collision(Failure::Water)=>2, Event::Collision(Failure::Swept)=>3,
        Event::Relay=>4, Event::Delivery=>5,
    };
    println!("{seed} {key} {} {} {} {} {} {} {} {} {} {phase} {event} {hash}",
        g.x, g.y, g.gate, g.stage, g.lives, g.delivered, g.tick, g.moves, g.score);
}
fn key(m: Move) -> char {
    match m { Move::Up=>'U', Move::Down=>'D', Move::Left=>'L', Move::Right=>'R', Move::Wait=>'W' }
}
fn main() {
    // The Rust solver supplies the exact actions needed to traverse all chapters.
    // Replaying the same sequence compares both lane generation and movement, not just a score.
    for seed in [7, 23, 417] {
        let mut g = Game::new(seed);
        emit(&g, seed, 'I');
        let mut route = std::collections::VecDeque::new();
        for _ in 0..30000 {
            if g.phase != Phase::Playing { break; }
            if route.is_empty() { route = g.plan(); }
            let action = route.pop_front().unwrap();
            g.step(action);
            emit(&g, seed, key(action));
            if g.event != Event::None { route.clear(); }
        }
        assert_eq!(g.phase, Phase::Won, "seed {seed}");
    }
    // Include losses caused by unsafe inputs and attempts to move past the edge.
    for seed in 1..=64 {
        let mut g = Game::new(seed);
        emit(&g, seed, 'I');
        let mut rng = seed;
        for _ in 0..800 {
            rng ^= rng << 13; rng ^= rng >> 7; rng ^= rng << 17;
            let action = [Move::Up, Move::Down, Move::Left, Move::Right, Move::Wait][(rng%5) as usize];
            g.step(action);
            emit(&g, seed, key(action));
            if g.phase != Phase::Playing { break; }
        }
    }
}
