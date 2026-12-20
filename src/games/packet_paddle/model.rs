//! Original cell-based paddle arena. Pure, deterministic, integer simulation.
pub const WIDTH: i8 = 36;
pub const HEIGHT: i8 = 14;
pub const HALF: i8 = 2;
pub const TARGET: u8 = 7;
const SERVE: u8 = 8;
pub const TICK_MS: i64 = 100;
pub const SNAPSHOT_LEN: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Side { Left, Right }
impl Side {
    pub fn index(self) -> usize { match self { Self::Left => 0, Self::Right => 1 } }
    pub fn other(self) -> Self { match self { Self::Left => Self::Right, Self::Right => Self::Left } }
    pub fn name(self) -> &'static str { match self { Self::Left => "LEFT", Self::Right => "RIGHT" } }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Game {
    pub paddles: [i8; 2],
    pub x: i8,
    pub y: i8,
    pub dx: i8,
    pub dy: i8,
    pub points: [u8; 2],
    pub returns: [u16; 2],
    pub rally: u16,
    pub serve: u8,
    pub phase: u8,
}

impl Default for Game {
    fn default() -> Self {
        Self { paddles: [HEIGHT/2; 2], x: WIDTH/2, y: HEIGHT/2,
            dx: 1, dy: 1, points: [0; 2], returns: [0; 2],
            rally: 0, serve: SERVE, phase: 0 }
    }
}

impl Game {
    pub fn winner(&self) -> Option<Side> {
        if self.points[0] >= TARGET { Some(Side::Left) }
        else if self.points[1] >= TARGET { Some(Side::Right) } else { None }
    }
    pub fn move_paddle(&mut self, side: Side, direction: i8) {
        if self.winner().is_none() {
            let p = &mut self.paddles[side.index()];
            *p = (*p + direction.signum()*2).clamp(HALF, HEIGHT-1-HALF);
        }
    }
    pub fn score(&self, side: Side) -> u64 {
        100*u64::from(self.points[side.index()]) +
            5*u64::from(self.returns[side.index()]) +
            if self.winner() == Some(side) {250} else {0}
    }
    fn intercept(&self, steps:i8) -> i8 {
        let (mut y,mut dy)=(self.y,self.dy);
        for _ in 0..steps {
            if !(0..HEIGHT).contains(&(y+dy)) {dy=-dy;}
            y+=dy;
        }
        y
    }
    // Predict the incoming impact, with a periodic bounded aiming error.
    // Slow movement and imperfect estimates make human steering meaningful:
    // standing still loses, but a player that anticipates rebounds can win.
    pub fn ai(&mut self) {
        if self.phase == 0 && self.winner().is_none() {
            let index=(usize::from(self.returns[0])+usize::from(self.returns[1])+
                       usize::from(self.points[0])+usize::from(self.points[1]))%5;
            let target = if self.dx > 0 {
                (self.intercept(WIDTH-1-self.x)+[0,1,-1,3,-3][index]).clamp(HALF,HEIGHT-1-HALF)
            } else { HEIGHT/2 };
            let p = &mut self.paddles[1];
            *p = (*p + (target-*p).signum()).clamp(HALF,HEIGHT-1-HALF);
        }
    }
    pub fn tick(&mut self) {
        if self.winner().is_some() { return; }
        self.phase = (self.phase+1)%3;
        if self.serve > 0 { self.serve -= 1; return; }
        // Reflect before moving, preventing overshoot or tunneling.
        if !(0..HEIGHT).contains(&(self.y+self.dy)) { self.dy = -self.dy; }
        self.y += self.dy;
        self.x += self.dx;
        let side = if self.x == 0 { Side::Left }
                   else if self.x == WIDTH-1 { Side::Right }
                   else { return; };
        let i = side.index();
        let offset = self.y-self.paddles[i];
        if offset.abs() <= HALF {
            self.dx = -self.dx;
            // Center returns are flat; offset returns steer the packet.
            self.dy = offset.signum();
            self.returns[i] = self.returns[i].saturating_add(1);
            self.rally = self.rally.saturating_add(1);
        } else {
            let scorer = side.other().index();
            self.points[scorer] += 1;
            // The next serve travels toward the side that conceded.
            self.x = WIDTH/2;
            self.y = HEIGHT/2;
            self.dy = if (self.points[0]+self.points[1])%2==0 {1} else {-1};
            self.rally = 0;
            self.serve = SERVE;
        }
    }
    // Fixed-width, validated on every DB read; clients never provide a blob.
    pub fn encode(&self) -> [u8; SNAPSHOT_LEN] {
        let mut b = [0; SNAPSHOT_LEN];
        b[..8].copy_from_slice(&[self.paddles[0] as u8,self.paddles[1] as u8,
            self.x as u8,self.y as u8,self.dx as u8,self.dy as u8,
            self.points[0],self.points[1]]);
        b[8..10].copy_from_slice(&self.returns[0].to_le_bytes());
        b[10..12].copy_from_slice(&self.returns[1].to_le_bytes());
        b[12..14].copy_from_slice(&self.rally.to_le_bytes());
        b[14]=self.serve; b[15]=self.phase;
        b
    }
    pub fn decode(b: &[u8]) -> Option<Self> {
        if b.len() != SNAPSHOT_LEN { return None; }
        let g = Self { paddles:[b[0] as i8,b[1] as i8],x:b[2] as i8,y:b[3] as i8,
            dx:b[4] as i8,dy:b[5] as i8,points:[b[6],b[7]],
            returns:[u16::from_le_bytes([b[8],b[9]]),u16::from_le_bytes([b[10],b[11]])],
            rally:u16::from_le_bytes([b[12],b[13]]),serve:b[14],phase:b[15] };
        if g.paddles.iter().all(|p|(HALF..HEIGHT-HALF).contains(p)) &&
            (0..WIDTH).contains(&g.x) && (0..HEIGHT).contains(&g.y) &&
            [-1,1].contains(&g.dx) && (-1..=1).contains(&g.dy) &&
            // A ball at an edge must be travelling back into the arena.
            !(g.x==0 && g.dx<0 || g.x==WIDTH-1 && g.dx>0) &&
            g.points.iter().all(|&p|p<=TARGET) && g.points != [TARGET,TARGET] &&
            g.serve<=SERVE && g.phase<3 &&
            u32::from(g.rally)<=u32::from(g.returns[0])+u32::from(g.returns[1]) {
            Some(g)
        } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn serve_wait_and_reflection() {
        let mut g=Game::default(); let start=(g.x,g.y);
        for _ in 0..SERVE { g.tick();assert_eq!((g.x,g.y),start); }
        g.y=0;g.dy=-1;g.tick();assert_eq!((g.y,g.dy),(1,1));
        g.y=HEIGHT-1;g.dy=1;g.tick();assert_eq!((g.y,g.dy),(HEIGHT-2,-1));
    }
    #[test]
    fn steering_and_return_score() {
        for offset in -HALF..=HALF {
            let mut g=Game::default();g.serve=0;g.x=1;g.dx=-1;g.dy=0;
            g.y=g.paddles[0]+offset;
            g.tick();
            assert_eq!((g.x,g.dx,g.dy),(0,1,offset.signum()));
            assert_eq!((g.returns[0],g.rally,g.score(Side::Left)),(1,1,5));
        }
        let mut g=Game::default();g.serve=0;g.x=WIDTH-2;g.dx=1;g.dy=0;
        g.y=g.paddles[1];g.tick();assert_eq!((g.x,g.dx,g.returns[1]),(WIDTH-1,-1,1));
    }
    #[test]
    fn points_serve_and_terminal_winner() {
        let mut g=Game::default();
        for n in 1..=TARGET {
            g.serve=0;g.x=WIDTH-2;g.y=0;g.dx=1;g.dy=0;
            g.tick();assert_eq!(g.points,[n,0]);assert_eq!(g.x,WIDTH/2);
        }
        assert_eq!(g.winner(),Some(Side::Left));assert_eq!(g.score(Side::Left),950);
        let end=g;g.tick();g.move_paddle(Side::Left,-1);assert_eq!(g,end);
    }
    #[test]
    fn bounds_and_snapshot_validation() {
        let mut g=Game::default();
        for _ in 0..100 {g.move_paddle(Side::Left,-1);g.move_paddle(Side::Right,1);}
        assert_eq!(g.paddles,[HALF,HEIGHT-1-HALF]);
        assert_eq!(Game::decode(&g.encode()),Some(g));
        assert!(Game::decode(&[0;SNAPSHOT_LEN]).is_none());
        assert!(Game::decode(&[0;2]).is_none());
        let mut invalid=g.encode();invalid[4]=0;assert!(Game::decode(&invalid).is_none());
    }
    #[test]
    fn complete_matches_reward_skill_not_idle_play() {
        let mut idle=Game::default();
        for _ in 0..5000 {idle.ai();idle.tick();if idle.winner().is_some(){break;}}
        assert_eq!(idle.winner(),Some(Side::Right));
        assert_eq!(idle.points,[0,TARGET]);
        let mut skilled=Game::default();
        for _ in 0..5000 {
            if skilled.dx<0 {
                let target=skilled.intercept(skilled.x).clamp(HALF,HEIGHT-1-HALF);
                skilled.move_paddle(Side::Left,(target-skilled.paddles[0]).signum());
            }
            skilled.ai();skilled.tick();
            if skilled.winner().is_some(){break;}
        }
        assert_eq!(skilled.winner(),Some(Side::Left));
        assert!(skilled.returns[0]>0);
        assert!(skilled.score(Side::Left)>=950);
    }
    #[test]
    fn ai_tracks_and_simulation_remains_valid() {
        let mut g=Game::default();g.x=WIDTH-2;g.y=1;g.dy=0;g.ai();assert_eq!(g.paddles[1],HEIGHT/2-1);
        // Lots of real rallies, wall collisions and resets across varying key sequences.
        let mut wins=0;
        for seed in 0..24 {
            let mut g=Game::default();
            for tick in 0..5000 {
                if g.winner().is_some() {wins+=1;break;}
                if (tick+seed)%7==0 {g.move_paddle(Side::Left,if (tick/7+seed)%2==0{1}else{-1});}
                g.ai();g.tick();assert_eq!(Game::decode(&g.encode()),Some(g));
            }
        }
        assert_eq!(wins,24,"matches should finish with ordinary non-perfect play");
    }
}
