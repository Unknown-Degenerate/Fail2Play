//! Original traffic and canal puzzle: deterministic lanes and bounded legal planning.
use std::collections::VecDeque;

pub const WIDTH: usize = 33;
pub const HEIGHT: usize = 15;
pub const RELAY: usize = 7;
pub const STAGES: u16 = 36;
pub const FRAME_MS: u64 = 100;
const CELLS: usize = WIDTH * HEIGHT;
const HORIZON: usize = 96;

// Each chapter has six distinct seeded stages. Rows are listed north to south,
// from the destination towards the starting bank.
const CHAPTERS: [(&str, &[u8; 6], &[u8; 6]); 6] = [
    ("TRANSIT",     b"RRRRRR", b"RRRRRR"),
    ("CANALS",      b"WWWWWW", b"RRRRRR"),
    ("INTERCHANGE", b"WWRBRR", b"RRBRWW"),
    ("TIDAL LOCKS", b"WBWWWW", b"WWWBWW"),
    ("FREIGHT",     b"RRBRWW", b"WRRBRR"),
    ("FLOODGATE",   b"WWBWRR", b"RRWBWW"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move { Up, Down, Left, Right, Wait }
const MOVES: [Move; 5] = [Move::Up, Move::Left, Move::Right, Move::Down, Move::Wait];

impl Move {
    fn destination(self, x: usize, y: usize) -> Option<(usize, usize)> {
        match self {
            Self::Up => y.checked_sub(1).map(|y| (x, y)),
            Self::Down => (y + 1 < HEIGHT).then_some((x, y + 1)),
            Self::Left => x.checked_sub(1).map(|x| (x, y)),
            Self::Right => (x + 1 < WIDTH).then_some((x + 1, y)),
            Self::Wait => Some((x, y)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase { Playing, Won, Lost }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure { Traffic, Water, Swept }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event { None, Collision(Failure), Relay, Delivery }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind { Safe, Road, Water, Barrier }

#[derive(Clone, Copy)]
struct Lane {
    kind: Kind,
    period: usize,
    mask: u64,
    interval: u64,
    offset: usize,
    right: bool,
    pulsed: bool,
}
const SAFE: Lane = Lane {
    kind: Kind::Safe, period: 1, mask: 0, interval: 1, offset: 0, right: true, pulsed: false,
};

impl Lane {
    // Some lanes move for five slots, then pause for two (traffic signals or
    // slack current). All movement is one column at most per simulation tick.
    fn shift(self, tick: u64) -> u64 {
        let n = tick / self.interval;
        if self.pulsed { (n / 7) * 5 + (n % 7).min(5) } else { n }
    }
    fn marked(self, x: usize, tick: u64) -> bool {
        if self.kind == Kind::Barrier { return self.mask & (1u64 << x) != 0; }
        let shift = (self.shift(tick) % self.period as u64) as usize;
        let position = if self.right { x + self.period - shift } else { x + shift };
        self.mask & (1u64 << ((position + self.offset) % self.period)) != 0
    }
    fn drift(self, tick: u64) -> isize {
        if self.shift(tick) == self.shift(tick + 1) { 0 }
        else if self.right { 1 } else { -1 }
    }
}
fn random(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}
fn bits(length: usize) -> u64 { (1u64 << length) - 1 }

pub struct Game {
    pub x: usize, pub y: usize, pub tick: u64, pub gate: usize,
    pub stage: u16, pub lives: u8, pub delivered: u16,
    pub moves: u64, pub score: u64, pub phase: Phase, pub event: Event,
    lanes: [Lane; HEIGHT], seed: u64, furthest: usize, checkpoint: bool,
}
impl Game {
    pub fn new(seed: u64) -> Self {
        let mut g = Self {
            x: WIDTH / 2, y: HEIGHT - 1, tick: 0, gate: WIDTH / 2,
            stage: 1, lives: 3, delivered: 0, moves: 0, score: 0,
            phase: Phase::Playing, event: Event::None,
            lanes: [SAFE; HEIGHT],
            seed: seed.max(1), furthest: HEIGHT - 1, checkpoint: false,
        };
        g.setup_stage();
        g
    }
    fn chapter(&self) -> usize { (self.stage as usize - 1) / 6 }
    pub fn title(&self) -> &'static str { CHAPTERS[self.chapter()].0 }
    fn setup_stage(&mut self) {
        self.x = WIDTH / 2;
        self.y = HEIGHT - 1;
        self.furthest = self.y;
        self.checkpoint = false;
        self.gate = 1 + (random(&mut self.seed) % (WIDTH as u64 - 2)) as usize;
        let chapter = self.chapter();
        let (_, upper, lower) = CHAPTERS[chapter];
        let variant = (self.stage as usize - 1) % 6;
        for y in 0..HEIGHT {
            if Self::safe(y) { self.lanes[y] = SAFE; continue; }
            let code = if y < RELAY { upper[y - 1] } else { lower[y - RELAY - 1] };
            let r = random(&mut self.seed) as usize;
            let direction = if chapter >= 2 { (y + variant + (r % 2)) % 2 == 0 }
                else { (y + self.stage as usize) % 2 == 0 };
            let mut lane = Lane {
                kind: Kind::Road, period: 9 + r % 3, mask: 0,
                interval: (8 + y % 3).saturating_sub(chapter + variant / 3).max(2) as u64,
                offset: 0, right: direction, pulsed: chapter >= 2 && (y + variant) % 3 == 0,
            };
            match code {
                b'R' => {
                    if chapter >= 2 && (y + variant) % 2 == 0 {
                        // Convoy: long truck and a smaller trailing vehicle,
                        // irregular gaps rather than one uniformly spaced block.
                        lane.period = 12 + r % 3;
                        lane.mask = bits(3 + usize::from(chapter >= 4)) | (bits(1 + r % 2) << 7);
                    } else {
                        lane.mask = bits(2 + usize::from(variant >= 3) + usize::from(chapter >= 4));
                    }
                }
                b'W' => {
                    lane.kind = Kind::Water;
                    lane.period = 10 + r % 3;
                    lane.interval = (7 + y % 3).saturating_sub(chapter + variant / 3).max(2) as u64;
                    // Long introductory platforms, then separated short rafts.
                    lane.mask = if chapter == 1 { bits(6) | (bits(1) << 8) }
                        else { bits(4 + r % 2) | (bits(3) << 7) };
                }
                b'B' => {
                    lane.kind = Kind::Barrier;
                    // Solid divider with three offset openings. Later chapters
                    // narrow them, forcing deliberate lateral movement.
                    let gap = if chapter < 4 { 4 } else { 2 + usize::from(variant < 3) };
                    lane.mask = 0;
                    for base in [2, 12, 22] {
                        let start = base + random(&mut self.seed) as usize % 5;
                        lane.mask |= bits(gap) << start;
                    }
                }
                _ => unreachable!(),
            }
            lane.offset = (random(&mut self.seed) % lane.period as u64) as usize;
            // Avoid permanently aligned hazards at a road/water boundary.
            // Identical velocity and masks could make every supported raft
            // cell coincide with an occupied road cell forever.
            let previous = self.lanes[y-1];
            if matches!((previous.kind,lane.kind), (Kind::Road,Kind::Water) | (Kind::Water,Kind::Road)) {
                lane.right = !previous.right;
                if lane.interval == previous.interval {
                    lane.interval = if lane.interval > 2 { lane.interval-1 } else { lane.interval+1 };
                }
            }
            self.lanes[y] = lane;
        }
    }
    pub fn safe(y: usize) -> bool { y == 0 || y == RELAY || y == HEIGHT - 1 }
    fn is_wall(&self, x: usize, y: usize) -> bool {
        self.lanes[y].kind == Kind::Barrier && !self.lanes[y].marked(x, 0)
    }
    pub fn is_gate(&self, x: usize, y: usize) -> bool {
        y == 0 && x.abs_diff(self.gate) <= usize::from(self.chapter() < 5)
    }
    pub fn glyph(&self, x: usize, y: usize) -> char {
        if self.is_gate(x, y) { return 'G'; }
        if y == RELAY { return '='; }
        let lane = self.lanes[y];
        match lane.kind {
            Kind::Safe => '.',
            Kind::Road if lane.marked(x, self.tick) => if lane.right { '>' } else { '<' },
            Kind::Road => ' ',
            Kind::Water if lane.marked(x, self.tick) => if lane.right { ']' } else { '[' },
            Kind::Water => '~',
            Kind::Barrier if self.is_wall(x, y) => '#',
            Kind::Barrier => '.',
        }
    }
    fn target(&self, x: usize, y: usize, action: Move) -> (usize, usize) {
        action.destination(x, y).filter(|&(nx, ny)| !self.is_wall(nx, ny)).unwrap_or((x, y))
    }
    // The authoritative tick transition is shared by humans and the solver.
    // A move onto a raft is evaluated at the current tick, then the current
    // carries its passenger. Walking off the board cannot wrap the player.
    fn advance(&self, x: usize, y: usize, tick: u64, action: Move) -> Result<(usize, usize), Failure> {
        let (mut nx, ny) = self.target(x, y, action);
        let lane = self.lanes[ny];
        match lane.kind {
            Kind::Road if lane.marked(nx, tick) || lane.marked(nx, tick + 1) => return Err(Failure::Traffic),
            Kind::Water => {
                if !lane.marked(nx, tick) { return Err(Failure::Water); }
                nx = nx.checked_add_signed(lane.drift(tick)).filter(|&x| x < WIDTH).ok_or(Failure::Swept)?;
                if !lane.marked(nx, tick + 1) { return Err(Failure::Water); }
            }
            _ => {}
        }
        Ok((nx, ny))
    }
    fn collision(&mut self, failure: Failure) {
        self.lives -= 1;
        self.event = Event::Collision(failure);
        if self.lives == 0 { self.phase = Phase::Lost; }
        self.x = WIDTH / 2;
        self.y = if self.checkpoint { RELAY } else { HEIGHT - 1 };
    }
    pub fn step(&mut self, action: Move) {
        if self.phase != Phase::Playing { return; }
        self.event = Event::None;
        if self.target(self.x, self.y, action) != (self.x, self.y) { self.moves += 1; }
        let result = self.advance(self.x, self.y, self.tick, action);
        self.tick += 1;
        let (x, y) = match result {
            Ok(pos) => pos,
            Err(failure) => { self.collision(failure); return; }
        };
        self.x = x;
        self.y = y;
        if y < self.furthest {
            self.score += ((self.furthest - y) * 10) as u64;
            self.furthest = y;
        }
        if y == RELAY && !self.checkpoint {
            self.checkpoint = true;
            self.event = Event::Relay;
        }
        if self.is_gate(x, y) {
            self.delivered += 1;
            self.score += 100 + 50 * self.stage as u64;
            self.event = Event::Delivery;
            if self.delivered == STAGES { self.phase = Phase::Won; }
            else { self.stage += 1; self.setup_stage(); }
        }
    }
    /// Bounded time-expanded BFS, including raft drift and solid dividers.
    /// At most 97 × 495 states. Parent indices fit u32; no unbounded graph.
    pub fn plan(&self) -> VecDeque<Move> {
        let mut parents = vec![u32::MAX; (HORIZON + 1) * CELLS];
        let mut actions = vec![Move::Wait; parents.len()];
        let start = self.y * WIDTH + self.x;
        parents[start] = start as u32;
        let mut queue = VecDeque::from([start]);
        let mut best = start;
        let rank = |x: usize, y: usize| y * WIDTH + x.abs_diff(self.gate).saturating_sub(1);
        let mut best_rank = rank(self.x, self.y);
        while let Some(node) = queue.pop_front() {
            let t = node / CELLS;
            let x = node % WIDTH;
            let y = (node % CELLS) / WIDTH;
            if self.is_gate(x, y) && t > 0 { best = node; break; }
            let r = rank(x, y);
            if r < best_rank { best_rank = r; best = node; }
            if t == HORIZON { continue; }
            for action in MOVES {
                let Ok((nx, ny)) = self.advance(x, y, self.tick + t as u64, action) else { continue; };
                let next = (t + 1) * CELLS + ny * WIDTH + nx;
                if parents[next] != u32::MAX { continue; }
                parents[next] = node as u32;
                actions[next] = action;
                queue.push_back(next);
            }
        }
        let mut result = VecDeque::new();
        while best != start {
            result.push_front(actions[best]);
            best = parents[best] as usize;
        }
        if result.is_empty() {
            let action = MOVES.into_iter().find(|&a| self.advance(self.x, self.y, self.tick, a).is_ok());
            result.push_back(action.unwrap_or(Move::Wait));
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn six_distinct_chapters_and_progressive_lane_variation() {
        let mut g = Game::new(7);
        let first = g.lanes[1];
        for stage in 1..=STAGES {
            g.stage = stage; g.setup_stage();
            let chapter = g.chapter();
            let (_, upper, lower) = CHAPTERS[chapter];
            for y in 0..HEIGHT {
                let lane = g.lanes[y];
                if Game::safe(y) { assert_eq!(lane.kind, Kind::Safe); continue; }
                let expected = if y < RELAY { upper[y-1] } else { lower[y-RELAY-1] };
                assert_eq!(lane.kind, match expected { b'R'=>Kind::Road, b'W'=>Kind::Water, b'B'=>Kind::Barrier, _=>unreachable!() });
                for t in 0..100 {
                    assert!(lane.shift(t+1) - lane.shift(t) <= 1);
                    if lane.kind != Kind::Barrier {
                        assert!((0..WIDTH).any(|x| lane.marked(x,t)));
                        assert!((0..WIDTH).any(|x| !lane.marked(x,t)));
                    }
                }
                if lane.kind == Kind::Water {
                    assert!((lane.mask.count_ones() as usize) * 2 > lane.period);
                }
                if matches!((g.lanes[y-1].kind,lane.kind), (Kind::Road,Kind::Water) | (Kind::Water,Kind::Road)) {
                    assert_ne!(lane.right,g.lanes[y-1].right);
                    assert_ne!(lane.interval,g.lanes[y-1].interval);
                }
                if lane.kind == Kind::Barrier {
                    let open = (0..WIDTH).filter(|&x| !g.is_wall(x,y)).count();
                    assert!((6..=12).contains(&open));
                }
            }
            assert_eq!((0..WIDTH).filter(|&x| g.is_gate(x,0)).count(), if chapter < 5 {3} else {1});
        }
        assert!(g.lanes[1].interval < first.interval);
    }
    #[test]
    fn collision_and_checkpoint_do_not_farm_score() {
        let mut g = Game::new(8);
        g.x = (0..WIDTH).find(|&x| g.lanes[HEIGHT-2].marked(x,0)).unwrap();
        g.step(Move::Up);
        assert_eq!((g.y, g.lives, g.score), (HEIGHT-1, 2, 0));
        g.y = RELAY;
        g.step(Move::Wait);
        assert!(g.checkpoint);
        let score = g.score;
        g.x = (0..WIDTH).find(|&x| g.lanes[RELAY-1].marked(x,g.tick)).unwrap();
        g.step(Move::Up);
        assert_eq!((g.y, g.lives, g.score), (RELAY, 1, score));
        g.x = (0..WIDTH).find(|&x| g.lanes[RELAY-1].marked(x,g.tick)).unwrap();
        g.step(Move::Up);
        assert_eq!(g.phase, Phase::Lost);
        let tick = g.tick; g.step(Move::Wait); assert_eq!(g.tick, tick);
    }
    #[test]
    fn moving_traffic_can_collide_with_stationary_packet() {
        let mut g = Game::new(9);
        let lane = g.lanes[1];
        let (x, t) = (0..100).find_map(|t| (0..WIDTH).find(|&x|
            !lane.marked(x,t) && lane.marked(x,t+1)).map(|x| (x, t))).unwrap();
        g.x = x; g.y = 1; g.tick = t;
        g.step(Move::Wait);
        assert_eq!(g.event, Event::Collision(Failure::Traffic));
    }
    #[test]
    fn water_carries_player_and_drowning_uses_checkpoint() {
        for right in [true,false] {
            let mut g = Game::new(1);
            g.lanes[6] = Lane { kind: Kind::Water, period: 10, mask: bits(6),
                interval: 1, offset: 0, right, pulsed: false };
            g.x = 12; g.y = RELAY; g.step(Move::Wait);
            g.tick = 0;
            g.step(Move::Up);
            assert_eq!((g.x,g.y,g.lives),(if right {13} else {11},6,3));
            let x = g.x;
            g.step(Move::Wait);
            assert_eq!(g.x, if right {x+1} else {x-1});
            let bad = (0..WIDTH).find(|&x| !g.lanes[6].marked(x,g.tick)).unwrap();
            g.x = bad; g.y = RELAY; g.step(Move::Up);
            assert_eq!(g.event, Event::Collision(Failure::Water));
            assert_eq!((g.y,g.lives),(RELAY,2));
        }
    }
    #[test]
    fn swept_edges_do_not_wrap_and_pulsed_current_pauses() {
        let mut g = Game::new(1);
        for right in [true,false] {
            g.lanes[6] = Lane {kind:Kind::Water,period:10,mask:bits(10),interval:1,offset:0,right,pulsed:false};
            assert_eq!(g.advance(if right {WIDTH-1} else {0},6,0,Move::Wait),Err(Failure::Swept));
        }
        g.lanes[6].pulsed = true;
        assert_eq!(g.advance(10,6,5,Move::Wait),Ok((10,6)));
        assert_eq!(g.advance(10,6,7,Move::Wait),Ok((9,6)));
    }
    #[test]
    fn walls_block_steps_but_opening_is_walkable() {
        let mut g = Game::new(1);
        g.lanes[6] = Lane {kind:Kind::Barrier,mask:1<<12,..SAFE};
        g.x=11; g.y=RELAY;
        g.step(Move::Up);
        assert_eq!((g.x,g.y,g.lives,g.moves),(11,RELAY,3,0));
        g.step(Move::Right); g.step(Move::Up);
        assert_eq!((g.x,g.y,g.lives,g.moves),(12,6,3,2));
    }
    #[test]
    fn gate_only_delivery_and_score() {
        let mut g = Game::new(5);
        g.x = if g.gate > 1 { 0 } else { WIDTH-1 }; g.y = 0;
        g.step(Move::Wait); assert_eq!(g.delivered, 0);
        g.x = g.gate;
        g.step(Move::Wait); assert_eq!((g.delivered, g.stage, g.y), (1, 2, HEIGHT-1));
        assert_eq!(g.score, 290);
    }
    fn verify_campaigns(count: u64) {
        for seed in 1..=count {
            let mut g = Game::new(seed);
            let mut route = VecDeque::new();
            // Exercise different traffic phases, including delayed departures
            // on the safe bank, without giving the solver any extra powers.
            for _ in 0..seed % 23 { g.step(Move::Wait); }
            for _ in 0..8000 {
                if route.is_empty() { route = g.plan(); }
                let action = route.pop_front().unwrap();
                g.step(action);
                if matches!(g.event, Event::Collision(_) | Event::Delivery) { route.clear(); }
                if g.event == Event::Delivery && g.phase == Phase::Playing {
                    for _ in 0..(seed + g.stage as u64 * 7) % 31 { g.step(Move::Wait); }
                }
                if g.phase != Phase::Playing { break; }
            }
            assert_eq!(g.phase, Phase::Won, "seed={seed}, stage={}", g.stage);
            assert_eq!(g.delivered, STAGES);
            assert_eq!(g.lives, 3, "seed={seed}");
            let n = STAGES as u64;
            assert_eq!(g.score, n*140 + n*100 + 50*(n*(n+1)/2));
        }
    }

    #[test]
    fn bots_complete_original_campaigns_using_legal_moves() {
        verify_campaigns(32);
    }
    #[test]
    #[ignore = "Extended seeded campaign stress; run in release mode"]
    fn extended_campaign_stress() {
        verify_campaigns(512);
    }
}
