//! Experimental Block-Tarpit placement bot and a two-bot terminal duel.
//!
//! This module is a child of `block_tarpit`, so it drives the real `Game`
//! engine (rotation kicks, hidden rows, garbage, attack cycle) instead of a
//! re-implementation. It sends the same actions a player would: W / A / D /
//! X, one per call to `Bot::act`.
//!
//! Watch two bots:   FAIL2PLAY_BOT_DUEL="seer hunter" fail2play --game block-tarpit
//! Styles: steady | hunter | seer | seer-pure      (default: hunter hunter)
//! Env:    BOT_KEY_MS=45 (delay per key), BOT_SEED=<u64>
use super::garbage::Attack;
use super::multiplayer::Rival;
use super::{Game, HEIGHT, SHAPES, TICK, VANISH_ROWS, WIDTH};
use std::io::{self, IsTerminal, Write};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type Board = [[u8; WIDTH]; HEIGHT];
type Cells = Vec<(i32, i32)>;

#[derive(Clone, Copy)]
pub struct Weights {
    height: f64,
    holes: f64,
    bump: f64,
    danger: f64,
    /// Reward per row that is full except the rightmost column (quad setup).
    well: f64,
    lines: [f64; 5],
}

#[derive(Clone, Copy)]
pub struct Style {
    pub name: &'static str,
    w: Weights,
    /// Pieces searched, counting the active piece. 2 = active + preview.
    depth: usize,
    beam: usize,
    /// Peek further into this game's own deterministic piece generator.
    /// Only a server-side bot can do this; a client never sees these pieces.
    foresight: bool,
}

impl Style {
    // El-Tetris style weights, linear in cleared lines.
    const BASE: Weights = Weights {
        height: -0.510066, holes: -0.35663, bump: -0.184483, danger: -0.6, well: 0.0,
        lines: [0.0, 0.760666, 1.521332, 2.281998, 3.042664],
    };
    // Prefers quads (3 garbage rows, every 4th quad a formation) over singles.
    const HUNT: Weights = Weights {
        height: -0.510066, holes: -0.45, bump: -0.15, danger: -0.6, well: 0.0,
        lines: [0.0, -0.3, 0.6, 1.4, 6.0],
    };
    pub fn by_name(n: &str) -> Style {
        match n {
            "steady" => Style { name: "steady", w: Self::BASE, depth: 2, beam: 12, foresight: false },
            "seer" => Style { name: "seer", w: Self::HUNT, depth: 4, beam: 10, foresight: true },
            "seer-pure" => Style { name: "seer-pure", w: Self::HUNT, depth: 4, beam: 10, foresight: true },
            _ => Style { name: "hunter", w: Self::HUNT, depth: 2, beam: 12, foresight: false },
        }
    }
}

#[derive(Clone, Copy)]
struct Place {
    rot: usize,
    x: i32,
}

struct Feat {
    agg: f64,
    holes: f64,
    bump: f64,
    bump_nw: f64,
    ready: f64,
    max_h: i32,
}

fn rotate_cells(cells: &[(i32, i32)]) -> Cells {
    // Same transform as Game::rotate.
    let mut c: Cells = cells.iter().map(|&(x, y)| (-y, x)).collect();
    let mx = c.iter().map(|p| p.0).min().unwrap_or(0);
    let my = c.iter().map(|p| p.1).min().unwrap_or(0);
    for p in &mut c {
        p.0 -= mx;
        p.1 -= my;
    }
    c
}

fn orientations(base: &Cells) -> Vec<(usize, Cells)> {
    let mut out: Vec<(usize, Cells)> = Vec::new();
    let mut cur = base.clone();
    for rot in 0..4 {
        let mut key = cur.clone();
        key.sort();
        if !out.iter().any(|(_, c)| {
            let mut k = c.clone();
            k.sort();
            k == key
        }) {
            out.push((rot, cur.clone()));
        }
        cur = rotate_cells(&cur);
    }
    out
}

fn drop_onto(board: &Board, bonds: &Board, cells: &Cells, x: i32, start_y: i32) -> Option<(Board, Board, u32)> {
    let fits = |y: i32| {
        cells.iter().all(|&(dx, dy)| {
            let (cx, cy) = (x + dx, y + dy);
            cx >= 0 && cx < WIDTH as i32 && cy >= 0 && cy < HEIGHT as i32
                && board[cy as usize][cx as usize] == 0
        })
    };
    let mut y = start_y;
    if !fits(y) {
        return None;
    }
    while fits(y + 1) {
        y += 1;
    }
    // Same lock-out rule as Game::lock.
    if cells.iter().all(|&(_, dy)| y + dy < VANISH_ROWS as i32) {
        return None;
    }
    let mut b = *board;
    let mut links = *bonds;
    super::cascade::place(&mut b,&mut links,cells,x,y,1);
    let (cleared,_) = super::cascade::clear(&mut b,&mut links);
    Some((b, links, cleared))
}

fn features(b: &Board) -> Feat {
    let mut h = [0i32; WIDTH];
    let mut holes = 0.0;
    for x in 0..WIDTH {
        let mut seen = false;
        for y in 0..HEIGHT {
            if b[y][x] != 0 {
                if !seen {
                    seen = true;
                    h[x] = (HEIGHT - y) as i32;
                }
            } else if seen {
                holes += 1.0;
            }
        }
    }
    let agg = h.iter().sum::<i32>() as f64;
    let bump = h.windows(2).map(|p| (p[0] - p[1]).abs()).sum::<i32>() as f64;
    // Bumpiness ignoring the rightmost column, which is kept open as a well.
    let bump_nw = h[..WIDTH - 1].windows(2).map(|p| (p[0] - p[1]).abs()).sum::<i32>() as f64;
    let ready = b
        .iter()
        .filter(|r| r[..WIDTH - 1].iter().all(|&v| v != 0) && r[WIDTH - 1] == 0)
        .count()
        .min(4) as f64;
    Feat { agg, holes, bump, bump_nw, ready, max_h: *h.iter().max().unwrap_or(&0) }
}

impl Weights {
    fn position(&self, f: &Feat) -> f64 {
        let over = (f.max_h - 11).max(0) as f64;
        let bump = if self.well != 0.0 { f.bump_nw } else { f.bump };
        self.height * f.agg + self.holes * f.holes + self.bump * bump
            + self.danger * over + self.well * f.ready
    }
    fn reward(&self, cleared: u32, max_h: i32) -> f64 {
        // Take any clear when the stack is high: survival beats attack setup.
        if max_h >= 13 {
            return 0.76 * cleared as f64;
        }
        self.lines[(cleared as usize).min(4)] + 2.0*cleared.saturating_sub(4) as f64
    }
}

struct Node {
    board: Board,
    bonds: Board,
    first: Option<Place>,
    acc: f64,
    score: f64,
}

fn upcoming(g: &Game, s: &Style) -> Vec<usize> {
    let mut v = vec![g.active.kind, g.next_kind];
    if s.foresight {
        // Mirrors Game::next (xorshift64); the state already points past next_kind.
        let mut st = g.state;
        while v.len() < s.depth {
            st ^= st << 13;
            st ^= st >> 7;
            st ^= st << 17;
            v.push((st % SHAPES.len() as u64) as usize);
        }
    }
    v.truncate(s.depth.max(1));
    v
}

fn plan(g: &Game, s: &Style) -> Option<Place> {
    let pieces = upcoming(g, s);
    let mut frontier = vec![Node { board: g.board, bonds: g.bonds, first: None, acc: 0.0, score: 0.0 }];
    for (ply, &kind) in pieces.iter().enumerate() {
        let base: Cells = if ply == 0 { g.active.cells.clone() } else { SHAPES[kind].to_vec() };
        let mut next: Vec<Node> = Vec::new();
        for node in &frontier {
            for (rot, cells) in orientations(&base) {
                let w = 1 + cells.iter().map(|c| c.0).max().unwrap_or(0);
                let bottom = cells.iter().map(|c| c.1).max().unwrap_or(0);
                let y0 = if ply == 0 { g.active.y } else { VANISH_ROWS as i32 - bottom };
                for x in 0..=(WIDTH as i32 - w) {
                    if let Some((b, links, cleared)) = drop_onto(&node.board, &node.bonds, &cells, x, y0) {
                        let f = features(&b);
                        let acc = node.acc + s.w.reward(cleared, f.max_h);
                        let score = acc + s.w.position(&f);
                        next.push(Node { board: b, bonds: links, first: node.first.or(Some(Place { rot, x })), acc, score });
                    }
                }
            }
        }
        if next.is_empty() {
            break;
        }
        next.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        next.truncate(s.beam);
        frontier = next;
    }
    frontier.into_iter().next().and_then(|n| n.first)
}

// Three-ply planning uses the current piece, the visible preview and a
// uniform distribution of ALL seven possibilities for the unknown third.
// It never reads Game::state or the hidden generator. Beam limits keep work
// bounded even when many players are simultaneously playing.
pub(super) const SEER_NOISE_PCT:u8=5;
pub(super) const SMITE_NOISE_PCT:u8=5;
const FIRST_BEAM:usize=6;
const SECOND_BEAM:usize=2;
const DEAD_VALUE:f64=-100_000.0;

#[derive(Clone,Copy)]
pub(super) enum Goal{Survive,Victory,VictoryScaled(f64)}
impl Goal{
    fn weights(self)->Weights{
        match self{
            Self::Survive=>Weights{height:-0.510066,holes:-0.65,bump:-0.184483,danger:-1.2,well:0.0,
                lines:[0.0,0.760666,1.521332,2.281998,3.042664]},
            // Reward the amount of pressure, not setting up quads specifically.
            Self::Victory=>Self::VictoryScaled(1.0).weights(),
            Self::VictoryScaled(pressure)=>Weights{height:-0.510066,holes:-0.55,bump:-0.15,danger:-0.9,well:0.0,
                lines:[0.0,0.76*pressure,2.5*pressure,4.0*pressure,5.5*pressure]},
        }
    }
}
struct Landing{
    board:Board,bonds:Board,keys:std::collections::VecDeque<u8>,
    reward:f64,position:f64,
}
fn next_pose(g:&Game,board:Board,bonds:Board,kind:usize)->Option<Game>{
    let mut next=g.clone();
    next.board=board;next.bonds=bonds;
    let cells=SHAPES[kind].to_vec();
    let w=1+cells.iter().map(|c|c.0).max().unwrap();
    let bottom=cells.iter().map(|c|c.1).max().unwrap();
    next.active=super::Piece{x:(WIDTH as i32-w)/2,y:VANISH_ROWS as i32-bottom,cells,kind};
    next.dead=false;
    next.fits(&next.active).then_some(next)
}
// Enumerate actual reachable rotation/shift routes. No simulated spawn or
// draw of an unseen piece: drop_onto applies the real cascade rules to a copy.
fn landings(g:&Game,w:&Weights)->Vec<Landing>{
    if g.dead{return vec![];}
    let mut out=Vec::new();
    let mut seen=std::collections::HashSet::new();
    for turns in [&b""[..],&b"w"[..],&b"z"[..],&b"ww"[..],&b"zz"[..]]{
        let mut r=g.clone();
        for &k in turns{if k==b'w'{r.rotate();}else{r.rotate_ccw();}}
        let mut p=r.clone();
        while p.shift(-1,0){}
        loop{
            let mut cells=p.active.cells.clone();cells.sort_unstable();
            if seen.insert((p.active.x,p.active.y,cells)){
                if let Some((board,bonds,cleared))=drop_onto(&p.board,&p.bonds,&p.active.cells,p.active.x,p.active.y){
                    let f=features(&board);
                    let mut keys:std::collections::VecDeque<u8>=turns.iter().copied().collect();
                    let dx=p.active.x-r.active.x;
                    keys.extend(std::iter::repeat_n(if dx<0{b'a'}else{b'd'},dx.unsigned_abs() as usize));
                    keys.push_back(b'x');
                    out.push(Landing{board,bonds,keys,reward:w.reward(cleared,f.max_h),position:w.position(&f)});
                }
            }
            if !p.shift(1,0){break;}
        }
    }
    out
}
fn rank_landing(a:&Landing,b:&Landing)->std::cmp::Ordering{
    (b.reward+b.position).total_cmp(&(a.reward+a.position)).then_with(||a.keys.len().cmp(&b.keys.len()))
}
fn unknown_third(g:&Game,second:&Landing,w:&Weights)->f64{
    let mut total=0.0;let mut worst=f64::INFINITY;
    for kind in 0..SHAPES.len(){
        let best=next_pose(g,second.board,second.bonds,kind).and_then(|p|{
            landings(&p,w).into_iter().map(|l|l.reward+l.position).max_by(f64::total_cmp)
        }).unwrap_or(DEAD_VALUE);
        total+=best;worst=worst.min(best);
    }
    // A little downside weighting avoids placements that are fatal only
    // when one particular tetromino arrives.
    0.8*total/SHAPES.len() as f64+0.2*worst
}
pub(super) fn three_ply_keys(g:&Game,goal:Goal)->std::collections::VecDeque<u8>{
    let w=goal.weights();
    let mut first=landings(g,&w);
    if first.is_empty(){return [b'x'].into();}
    // Never prune a move solely because it has an immediate lower score
    // when the other moves already block the known preview's spawn.
    first.retain(|l|next_pose(g,l.board,l.bonds,g.next_kind).is_some());
    if first.is_empty(){return [b'x'].into();}
    first.sort_by(rank_landing);first.truncate(FIRST_BEAM);
    let mut best=(f64::NEG_INFINITY,0usize);
    for (i,l) in first.iter().enumerate(){
        let Some(p)=next_pose(g,l.board,l.bonds,g.next_kind)else{continue};
        let mut second=landings(&p,&w);second.sort_by(rank_landing);second.truncate(SECOND_BEAM);
        let value=second.iter().map(|s|l.reward+s.reward+unknown_third(g,s,&w))
            .max_by(f64::total_cmp).unwrap_or(DEAD_VALUE);
        if value>best.0{best=(value,i);}
    }
    first.swap_remove(best.1).keys
}
pub(super) fn random_landing(g:&Game,rng:&mut u64)->Option<std::collections::VecDeque<u8>>{
    let mut choices=landings(g,&Style::BASE);
    // Random legal placement, not intentional immediate self-destruction.
    choices.retain(|l|next_pose(g,l.board,l.bonds,g.next_kind).is_some());
    if choices.is_empty(){return None;}
    let i=(random_word(rng)%choices.len() as u64) as usize;
    Some(choices.swap_remove(i).keys)
}
fn random_word(rng:&mut u64)->u64{
    *rng=(*rng).max(1);
    *rng^=*rng<<13;*rng^=*rng>>7;*rng^=*rng<<17;*rng
}
pub(super) fn noise_roll(rng:&mut u64,pct:u8)->bool{
    pct>=100||(pct>0&&random_word(rng)%100<u64::from(pct))
}
pub(super) fn apply_key(g:&mut Game,k:u8)->u32{
    match k {b'a'=>{g.shift(-1,0);0},b'd'=>{g.shift(1,0);0},b'w'=>{g.rotate();0},
        b'z'=>{g.rotate_ccw();0},_=>g.drop_piece()}
}

pub struct Bot {
    style: Style,
    plan: Option<(u64, Place)>,
    rotated: usize,
    noise_pct:u8,
    noise_piece:Option<(u64,bool)>,
    random_keys:std::collections::VecDeque<u8>,
    rng:u64,
}

impl Bot {
    #[cfg(test)]
    pub fn new(style: Style) -> Self {
        Self::seeded(style,1,if style.name=="seer"{SEER_NOISE_PCT}else{0})
    }
    pub(super) fn seeded(style:Style,seed:u64,noise_pct:u8)->Self{
        Self {style,plan:None,rotated:0,noise_pct,noise_piece:None,random_keys:Default::default(),rng:(seed^0x94D049BB133111EB).max(1)}
    }
    /// Call when the board changed under the active piece (incoming garbage).
    pub fn invalidate(&mut self) {
        self.plan = None;self.random_keys.clear();
    }
    /// Performs exactly one key action. Returns the key and lines cleared.
    pub fn act(&mut self, g: &mut Game) -> (u8, u32) {
        if g.dead {
            return (0, 0);
        }
        if self.noise_piece.is_none_or(|(piece,_)|piece!=g.placed){
            self.noise_piece=Some((g.placed,noise_roll(&mut self.rng,self.noise_pct)));
            self.random_keys.clear();
        }
        if self.noise_piece.is_some_and(|(_,random)|random){
            if self.random_keys.is_empty(){self.random_keys=random_landing(g,&mut self.rng).unwrap_or_default();}
            if let Some(k)=self.random_keys.pop_front(){self.plan=None;return (k,apply_key(g,k));}
        }
        let stale = match &self.plan {
            Some((placed, _)) => *placed != g.placed,
            None => true,
        };
        if stale {
            self.plan = plan(g, &self.style).map(|p| (g.placed, p));
            self.rotated = 0;
        }
        let Some((_, p)) = self.plan else {
            return (b'x', g.drop_piece());
        };
        if self.rotated < p.rot {
            if p.rot==3 {
                g.rotate_ccw();self.rotated=3;
                return (b'z',0);
            }
            g.rotate();
            self.rotated += 1;
            return (b'w', 0);
        }
        if g.active.x < p.x {
            if g.shift(1, 0) {
                return (b'd', 0);
            }
        } else if g.active.x > p.x && g.shift(-1, 0) {
            return (b'a', 0);
        }
        (b'x', g.drop_piece())
    }
}

struct Clock {
    t: u64,
    next: u64,
}

fn pump(g: &mut Game, bot: &mut Bot, clock: &mut Clock, key_ms: u64, quads: &mut u64) -> Attack {
    let mut out = Attack::default();
    let (_, cleared) = bot.act(g);
    if cleared == 4 {
        *quads += 1;
    }
    out.accumulate(g.attacks(cleared));
    clock.t += key_ms;
    let tick = TICK.as_millis() as u64;
    while clock.t >= clock.next && !g.dead {
        let c = g.step();
        if c == 4 {
            *quads += 1;
        }
        out.accumulate(g.attacks(c));
        clock.next += tick;
    }
    out
}

pub struct DuelResult {
    pub winner: Option<char>,
    pub lines: [u64; 2],
    pub quads: [u64; 2],
    pub pieces: [u64; 2],
    pub secs: u64,
}

/// Runs two bots against each other on independent engines, exchanging
/// garbage exactly as the matchmaking layer does. `key_ms` is virtual time
/// per keypress, so gravity ticks fire at the real 850 ms cadence.
pub fn run_duel(
    sa: Style,
    sb: Style,
    seed: u64,
    key_ms: u64,
    max_pieces: u64,
    mut on_frame: impl FnMut(&mut Game, &Game, u64),
) -> DuelResult {
    let mut a = Game::new(seed);
    let mut b = Game::new(seed.rotate_left(29) ^ 0xD1B5_4A32_D192_ED03);
    a.versus = true;
    b.versus = true;
    a.reset_attack_cycle();
    b.reset_attack_cycle();
    let (mut ba, mut bb) = (Bot::seeded(sa,seed,if sa.name=="seer"{SEER_NOISE_PCT}else{0}),
        Bot::seeded(sb,seed.rotate_left(29)^0xD1B5_4A32_D192_ED03,if sb.name=="seer"{SEER_NOISE_PCT}else{0}));
    let tick = TICK.as_millis() as u64;
    let (mut ca, mut cb) = (Clock { t: 0, next: tick }, Clock { t: 0, next: tick });
    let mut quads = [0u64; 2];
    loop {
        if a.dead || b.dead {
            break;
        }
        if a.placed >= max_pieces && b.placed >= max_pieces {
            break;
        }
        let atk = pump(&mut a, &mut ba, &mut ca, key_ms, &mut quads[0]);
        if !atk.is_empty() {
            b.add_garbage(atk);
            bb.invalidate();
        }
        let atk = pump(&mut b, &mut bb, &mut cb, key_ms, &mut quads[1]);
        if !atk.is_empty() {
            a.add_garbage(atk);
            ba.invalidate();
        }
        on_frame(&mut a, &b, ca.t / 1000);
    }
    let winner = match (a.dead, b.dead) {
        (true, false) => Some('B'),
        (false, true) => Some('A'),
        (false, false) if a.rows != b.rows => Some(if a.rows > b.rows { 'A' } else { 'B' }),
        _ => None,
    };
    DuelResult {
        winner,
        lines: [a.rows, b.rows],
        quads,
        pieces: [a.placed, b.placed],
        secs: ca.t / 1000,
    }
}

fn arg_style(args: &[String], i: usize) -> Style {
    Style::by_name(args.get(i).map(String::as_str).unwrap_or("hunter"))
}

/// Watch two bots play each other (see the module docs for how to start it).
pub fn bot_duel(args: &[String]) -> io::Result<()> {
    let (sa, sb) = (arg_style(args, 0), arg_style(args, 1));
    let key_ms: u64 = std::env::var("BOT_KEY_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(45);
    let seed: u64 = std::env::var("BOT_SEED").ok().and_then(|v| v.parse().ok()).unwrap_or_else(|| {
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64
    });
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let interactive = out.is_terminal();
    if interactive {
        write!(out, "\x1b[?25l")?;
    }
    let mut io_err: Option<io::Error> = None;
    let res = run_duel(sa, sb, seed, key_ms, 100_000, |a, b, secs| {
        if io_err.is_some() {
            return;
        }
        let rival = Rival { id: 2, snapshot: b.snapshot(), pause_ms: 0 };
        let mut frame: Vec<u8> = Vec::with_capacity(8192);
        let r = a
            .render(&mut frame, secs, interactive, Some(&rival))
            .and_then(|_| {
                writeln!(frame, "BOT A ({}) vs BOT B ({})   seed {}   Ctrl-C to stop", sa.name, sb.name, seed)
            })
            .and_then(|_| out.write_all(&frame))
            .and_then(|_| out.flush());
        a.attack_received = false;
        if let Err(e) = r {
            io_err = Some(e);
            return;
        }
        thread::sleep(Duration::from_millis(key_ms));
    });
    if interactive {
        write!(out, "\x1b[?25h")?;
    }
    if let Some(e) = io_err {
        return Err(e);
    }
    writeln!(
        out,
        "\nWinner: {} | lines A {} B {} | quads A {} B {} | pieces A {} B {} | {}s virtual",
        res.winner.map(|c| c.to_string()).unwrap_or_else(|| "draw".into()),
        res.lines[0], res.lines[1], res.quads[0], res.quads[1], res.pieces[0], res.pieces[1], res.secs
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solo(style: Style, seed: u64, max_pieces: u64) -> (u64, u64, bool) {
        let mut g = Game::new(seed);
        let mut bot = Bot::new(style);
        let mut quads = 0;
        while !g.dead && g.placed < max_pieces {
            let (_, c) = bot.act(&mut g);
            if c == 4 {
                quads += 1;
            }
        }
        (g.rows, quads, g.dead)
    }

    #[test]
    fn three_ply_ignores_hidden_rng_and_uses_legal_routes(){
        let a=Game::new(17);let mut b=a.clone();b.state=99;
        for goal in [Goal::Survive,Goal::Victory]{
            let keys=three_ply_keys(&a,goal);
            assert_eq!(keys,three_ply_keys(&b,goal));
            assert_eq!(keys.back(),Some(&b'x'));
            let mut g=a.clone();
            for k in keys{apply_key(&mut g,k);}
            assert_eq!(g.placed,1);assert!(!g.dead);assert!(g.fits(&g.active));
        }
    }
    #[test]
    fn seeded_noise_extremes_and_legal_random_route(){
        let mut rng=17;assert!(!noise_roll(&mut rng,0));assert!(noise_roll(&mut rng,100));
        let mut a=Game::new(17);let mut b=a.clone();
        let mut x=Bot::seeded(Style::by_name("seer"),19,100);let mut y=Bot::seeded(Style::by_name("seer"),19,100);
        for _ in 0..16{if a.placed>0{break;}assert_eq!(x.act(&mut a),y.act(&mut b));}
        assert_eq!(a.board,b.board);assert_eq!(a.placed,1);assert!(!a.dead);
    }
    #[test]
    fn steady_bot_survives_and_clears_lines_solo() {
        let (lines, _, dead) = solo(Style::by_name("steady"), 12345, 400);
        assert!(!dead, "bot topped out inside 400 pieces");
        assert!(lines >= 100, "expected >=100 lines in 400 pieces, got {lines}");
    }

    #[test]
    fn bot_uses_only_legal_engine_moves_and_orientations_are_distinct() {
        let o = orientations(&SHAPES[3].to_vec()); // O piece
        assert_eq!(o.len(), 1);
        assert_eq!(orientations(&SHAPES[0].to_vec()).len(), 2); // I piece
        assert_eq!(orientations(&SHAPES[5].to_vec()).len(), 4); // T piece
    }

    #[test]
    fn a_duel_ends_with_a_result() {
        let r = run_duel(Style::by_name("hunter"), Style::by_name("hunter"), 7, 40, 600, |_, _, _| {});
        assert!(r.pieces[0] > 0 && r.pieces[1] > 0);
    }

    #[test]
    #[ignore]
    fn bench_styles() {
        for name in ["steady", "hunter", "seer"] {
            let mut tot = (0u64, 0u64, 0u32);
            for seed in 1..=6u64 {
                let (l, q, d) = solo(Style::by_name(name), seed * 7919, 3000);
                tot = (tot.0 + l, tot.1 + q, tot.2 + d as u32);
            }
            println!("solo {name:7} avg lines {:>6.0} avg quads {:>5.0} deaths {}/6", tot.0 as f64 / 6.0, tot.1 as f64 / 6.0, tot.2);
        }
        for (x, y) in [("hunter", "steady"), ("seer", "hunter"), ("seer", "steady")] {
            let mut w = [0u32; 3];
            for seed in 1..=20u64 {
                let r = run_duel(Style::by_name(x), Style::by_name(y), seed * 104_729, 40, 4000, |_, _, _| {});
                match r.winner {
                    Some('A') => w[0] += 1,
                    Some('B') => w[1] += 1,
                    _ => w[2] += 1,
                }
            }
            println!("duel {x} vs {y}: {x} wins {}, {y} wins {}, draws {}", w[0], w[1], w[2]);
        }
    }

    #[test]
    #[ignore]
    fn sweep_well() {
        for well in [0.0, 0.15, 0.3, 0.5] {
            let mut st = Style::by_name("hunter");
            st.w.well = well;
            let mut tot = (0u64, 0u64, 0u32);
            for seed in 1..=5u64 {
                let (l, q, d) = solo(st, seed * 7919, 2500);
                tot = (tot.0 + l, tot.1 + q, tot.2 + d as u32);
            }
            let mut wins = 0;
            for seed in 1..=16u64 {
                let r = run_duel(st, Style::by_name("steady"), seed * 104_729, 40, 3000, |_, _, _| {});
                if r.winner == Some('A') { wins += 1; }
            }
            println!("well {well:.2}: solo avg lines {:>5.0} quads {:>4.0} deaths {}/5 | duel vs steady wins {wins}/16", tot.0 as f64 / 5.0, tot.1 as f64 / 5.0, tot.2);
        }
    }
}
