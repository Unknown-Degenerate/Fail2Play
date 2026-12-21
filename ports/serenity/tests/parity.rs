// Host-only oracle: use the real v1.0.0 Rust model, not a duplicate specification.
#[allow(dead_code)]
#[path = "../../../src/games/packet_paddle/model.rs"]
mod model;
use model::{Game, Side};
fn main() {
    for seed in 0..24 {
        let mut g = Game::default();
        for t in 0..5000 {
            if g.winner().is_some() { break; }
            if (t+seed)%7==0 { g.move_paddle(Side::Left, if (t/7+seed)%2==0 {1} else {-1}); }
            g.ai();
            g.tick();
            println!("{},{},{},{},{},{},{},{},{},{},{},{},{}",
                g.paddles[0],g.paddles[1],g.x,g.y,g.dx,g.dy,g.points[0],g.points[1],
                g.returns[0],g.returns[1],g.rally,g.serve,g.phase);
        }
    }
}
