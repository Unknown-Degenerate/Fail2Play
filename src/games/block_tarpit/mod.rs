mod cascade;
mod defense;
mod multiplayer;
mod garbage;
mod bot;
mod bot_lab;
#[derive(Clone,Copy)]
enum AutoPilot { Master, Survivor }
fn survivor_interval(duel:bool)->Duration {
    Duration::from_millis(if duel {20} else {55})
}
use self::garbage::{Attack, AttackCycle, FORMATIONS, FULL_ROW};
use self::multiplayer::{MatchClient, Rival, Snapshot};
use self::defense::{Bot, Defense, Notice};
use std::io::{self, Write};
use std::sync::mpsc::{self, RecvTimeoutError};
#[cfg(test)]
use crate::terminal::FrameWriter;
use std::net::IpAddr;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const WIDTH: usize = 10;
const VISIBLE_HEIGHT: usize = 16;
const VANISH_ROWS: usize = 4;
const HEIGHT: usize = VISIBLE_HEIGHT + VANISH_ROWS;
const SAVE_INTERVAL: Duration = Duration::from_secs(30);
const INPUT_INTERVAL: Duration = Duration::from_millis(20);
const RENDER_INTERVAL: Duration = Duration::from_millis(150);
const TICK: Duration = Duration::from_millis(850);
// Display milestone only; never a condition for ending a session.
const ADVERTISED_ROWS: u64 = 2000;
const SIDEBAR_WIDTH: usize = 25;
const MATCH_INTERVAL: Duration = Duration::from_millis(250);
const GARBAGE_KIND: u8 = 8;
type Cell = (i32, i32);

// Seven mathematical tetrominoes. The well, scoring, randomizer and
// terminal presentation remain specific to this original falling-block game.
const SHAPES: [[Cell; 4]; 7] = [
    [(0,0),(1,0),(2,0),(3,0)], // I
    [(0,0),(0,1),(1,1),(2,1)], // J
    [(2,0),(0,1),(1,1),(2,1)], // L
    [(0,0),(1,0),(0,1),(1,1)], // O
    [(1,0),(2,0),(0,1),(1,1)], // S
    [(1,0),(0,1),(1,1),(2,1)], // T
    [(0,0),(1,0),(1,1),(2,1)], // Z
];
const SHAPE_NAMES: [char; 7] = ['I','J','L','O','S','T','Z'];
const COLORS: [u8; 7] = [45,69,215,222,77,141,203];

fn draw_cell(out: &mut impl Write, kind: u8, active: bool, interactive: bool) -> io::Result<()> {
    if kind == 0 {
        write!(out, "{}", if interactive { "  " } else { ".." })
    } else if kind == GARBAGE_KIND {
        write!(out, "{}", if interactive { "\x1b[38;5;245m██\x1b[0m" } else { "##" })
    } else if interactive {
        write!(out, "\x1b[38;5;{}m██\x1b[0m", COLORS[(kind-1) as usize])
    } else if active {
        write!(out, "@@")
    } else {
        let name = SHAPE_NAMES[(kind-1) as usize];
        write!(out, "{}{}", name, name)
    }
}

#[derive(Clone)]
struct Piece {
    x: i32,
    y: i32,
    cells: Vec<Cell>,
    kind: usize,
}
#[derive(Clone)]
struct Game {
    board: [[u8; WIDTH]; HEIGHT],
    bonds: cascade::Grid,
    cascade_bonus: u32,
    active: Piece,
    next_kind: usize,
    drawn: [u64; 7],
    state: u64,
    garbage_state: u64,
    attack_cycle: AttackCycle,
    last_formation: Option<usize>,
    versus: bool,
    attack_received: bool,
    versus_rows: u64,
    multi_clear_bonus: u64,
    versus_placed: u64,
    rows: u64,
    placed: u64,
    dead: bool,
}
impl Game {
    fn new(seed: u64) -> Self {
        let mut game = Self {
            board: [[0; WIDTH]; HEIGHT],
            bonds: [[0; WIDTH]; HEIGHT],
            cascade_bonus: 0,
            active: Piece { x: 0, y: 0, cells: vec![], kind: 0 },
            next_kind: 0,
            drawn: [0; 7],
            state: seed.max(1),
            garbage_state: (seed ^ 0x9e3779b97f4a7c15).max(1),
            attack_cycle: AttackCycle::default(),
            last_formation: None,
            versus: false,
            attack_received: false,
            versus_rows: 0,
            multi_clear_bonus: 0,
            versus_placed: 0,
            rows: 0,
            placed: 0,
            dead: false,
        };
        game.next_kind = game.next();
        game.spawn();
        game
    }
    fn next(&mut self) -> usize {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        (x % SHAPES.len() as u64) as usize
    }
    fn spawn(&mut self) {
        let i = self.next_kind;
        self.next_kind = self.next();
        let piece_width = 1 + SHAPES[i].iter().map(|c| c.0).max().unwrap_or(0);
        // Spawn with the lowest cells on the first visible row. The upper
        // cells of taller pieces remain in the hidden buffer until they fall.
        let bottom = SHAPES[i].iter().map(|c| c.1).max().unwrap_or(0);
        self.active = Piece {
            x: ((WIDTH as i32 - piece_width) / 2).max(0),
            y: VANISH_ROWS as i32 - bottom, cells: SHAPES[i].to_vec(), kind: i
        };
        self.dead = !self.fits(&self.active);
        if !self.dead {
            self.drawn[i] = self.drawn[i].saturating_add(1);
        }
    }
    fn fits(&self, p: &Piece) -> bool {
        p.cells.iter().all(|&(dx,dy)| {
            let (x,y) = (p.x + dx, p.y + dy);
            x >= 0 && y >= 0 && x < WIDTH as i32 && y < HEIGHT as i32
                && self.board[y as usize][x as usize] == 0
        })
    }
    fn shift(&mut self, dx: i32, dy: i32) -> bool {
        let mut p = self.active.clone();
        p.x += dx;
        p.y += dy;
        if self.fits(&p) { self.active = p; true } else { false }
    }
    fn rotate(&mut self) { self.rotate_direction(true); }
    fn rotate_ccw(&mut self) { self.rotate_direction(false); }
    fn rotate_direction(&mut self, clockwise:bool) {
        let mut p = self.active.clone();
        p.cells = p.cells.iter().map(|&(x,y)| if clockwise {(-y,x)} else {(y,-x)}).collect();
        let min_x = p.cells.iter().map(|c| c.0).min().unwrap_or(0);
        let min_y = p.cells.iter().map(|c| c.1).min().unwrap_or(0);
        for c in &mut p.cells { c.0 -= min_x; c.1 -= min_y; }
        for kick in [0,-1,1,-2,2] {
            let mut candidate = p.clone();
            candidate.x += kick;
            if self.fits(&candidate) { self.active = candidate; break; }
        }
    }
    fn clear_rows(&mut self) -> u32 {
        let (cleared,bonus)=cascade::clear(&mut self.board,&mut self.bonds);
        self.cascade_bonus=bonus;
        let n = u64::from(cleared);
        self.rows = self.rows.saturating_add(n);
        if self.versus { self.versus_rows = self.versus_rows.saturating_add(n); }
        // Each row after the first in the same lock earns 100 more than
        // the preceding one. Cascade rows join that lock's clear total.
        let bonus = n.saturating_mul(n.saturating_sub(1)).saturating_mul(50);
        let multiplier = if self.versus { 2 } else { 1 };
        self.multi_clear_bonus = self.multi_clear_bonus.saturating_add(
            bonus.saturating_mul(multiplier));
        cleared
    }
    fn lock(&mut self) -> u32 {
        if self.dead || !self.fits(&self.active) { self.dead = true; return 0; }
        // Partial locks may persist in the buffer; a piece entirely above the
        // visible well is a lock-out. Do not score a rejected lock.
        if self.active.cells.iter().all(|&(_,dy)| self.active.y+dy < VANISH_ROWS as i32) {
            self.dead=true;
            return 0;
        }
        cascade::place(&mut self.board,&mut self.bonds,&self.active.cells,
            self.active.x,self.active.y,(self.active.kind+1) as u8);
        self.placed = self.placed.saturating_add(1);
        if self.versus { self.versus_placed=self.versus_placed.saturating_add(1); }
        let cleared=self.clear_rows();
        self.spawn();
        cleared
    }
    fn step(&mut self) -> u32 {
        if !self.dead && !self.shift(0,1) { self.lock() } else { 0 }
    }
    fn drop_piece(&mut self) -> u32 {
        if self.dead { return 0; }
        while self.shift(0,1) {}
        self.lock()
    }
    fn score(&self) -> u64 {
        self.rows.saturating_add(self.versus_rows).saturating_mul(100)
            .saturating_add(self.multi_clear_bonus)
            .saturating_add(self.placed.saturating_add(self.versus_placed).saturating_mul(5))
    }
    fn cell_at(&self, x:usize, y:usize) -> (u8,bool) {
        let active = !self.dead && self.active.cells.iter().any(|&(dx,dy)|
            (self.active.x+dx,self.active.y+dy)==(x as i32,y as i32));
        (if active { (self.active.kind+1) as u8 } else { self.board[y][x] }, active)
    }
    fn snapshot(&self)->Snapshot {
        let mut board=Vec::with_capacity(WIDTH*HEIGHT);
        for y in 0..HEIGHT {
            for x in 0..WIDTH { board.push(self.cell_at(x,y).0); }
        }
        Snapshot { board,score:self.score(),lines:self.rows }
    }
    fn insert_garbage_mask(&mut self, mask:u16) {
        if self.dead { return; }
        // Row zero is the top of the hidden buffer, not the visible ceiling.
        // Overflow past it ends the game without silently deleting blocks.
        if self.board[0].iter().any(|&v|v!=0) { self.dead=true; return; }
        for y in 0..HEIGHT-1 { self.board[y]=self.board[y+1]; self.bonds[y]=self.bonds[y+1]; }
        self.board[HEIGHT-1]=std::array::from_fn(|x|
            if mask & (1 << (WIDTH-1-x)) != 0 { GARBAGE_KIND } else { 0 });
        self.bonds[HEIGHT-1]=cascade::garbage_bonds(&self.board[HEIGHT-1]);
        // The rising stack may lift the active piece by one cell.
        if !self.fits(&self.active) && !self.shift(0,-1) { self.dead=true; }
    }
    fn insert_garbage_row(&mut self, hole:usize) {
        if hole < WIDTH { self.insert_garbage_mask(FULL_ROW ^ (1 << (WIDTH-1-hole))); }
    }
    fn garbage_random(&mut self) -> u64 {
        let mut x=self.garbage_state;
        x^=x<<13; x^=x>>7; x^=x<<17;
        self.garbage_state=x;
        x
    }
    fn occupied_rows(&self) -> usize {
        // Hidden settled blocks matter for formation 10 eligibility too.
        self.board.iter().filter(|row| row.iter().any(|&v|v!=0)).count()
    }
    fn add_garbage(&mut self, attack:Attack) {
        if !attack.is_empty() { self.attack_received=true; }
        for _ in 0..attack.lines.min(32) {
            if self.dead { return; }
            let hole=(self.garbage_random() % WIDTH as u64) as usize;
            self.insert_garbage_row(hole);
        }
        for _ in 0..attack.patterns.min(4) {
            if self.dead { return; }
            // Use the actual receiving board, never the sender's stale snapshot.
            // Re-evaluate eligibility after each incoming formation.
            let occupied=self.occupied_rows();
            let entropy=self.garbage_random();
            let index=garbage::select(occupied,self.last_formation,entropy);
            self.last_formation=Some(index);
            for &mask in FORMATIONS[index] {
                if self.dead { return; }
                self.insert_garbage_mask(mask);
            }
        }
        for rows in attack.cascade_sizes() {
            if self.dead {return;}
            let occupied=self.occupied_rows();
            let entropy=self.garbage_random();
            let index=garbage::select_sized(occupied,self.last_formation,entropy,rows);
            self.last_formation=Some(index);
            for mask in garbage::sized_formation(index,rows) {
                if self.dead {return;}
                self.insert_garbage_mask(mask);
            }
        }
    }
    fn attacks(&mut self, cleared:u32)->Attack {
        if !self.versus { return Attack::default(); }
        self.attack_cycle.attack(cleared)
    }
    fn reset_attack_cycle(&mut self) {
        self.attack_cycle.reset();
    }

    fn render(&self, out: &mut impl Write, secs: u64, interactive: bool, rival: Option<&Rival>) -> io::Result<()> {
        self.render_with_notice(out,secs,interactive,rival,None)
    }
    fn render_with_notice(&self,out:&mut impl Write,secs:u64,interactive:bool,rival:Option<&Rival>,notice:Option<Notice>)->io::Result<()> {
        if interactive { write!(out, "\x1b[2J\x1b[H")?; }
        writeln!(out, "ACCESS VERIFICATION")?;
        write!(out, "{} rows for release | ELAPSED {:>5}s", ADVERTISED_ROWS, secs)?;
        if self.cascade_bonus>0 {write!(out," | CASCADE +{}",self.cascade_bonus)?;}
        writeln!(out)?;
        if let Some(duel)=rival {
            if notice.is_some() {
                writeln!(out,"DUEL INITIALIZING")?;
            } else if duel.pause_ms>0 {
                if interactive && (duel.pause_ms/500)%2==0 {
                    writeln!(out, "\x1b[7mA new challenger has arrived\x1b[0m")?;
                } else { writeln!(out, "A new challenger has arrived")?; }
            } else {
                write!(out, "DUEL ACTIVE // SCORE x2 | ADH-D-DoS")?;
                if self.attack_received { write!(out, " | ADH-D-DoS: incoming well interference")?; }
                writeln!(out)?;
            }
            writeln!(out, "{:<well$}   {:<status$}   {:<well$}", "YOUR PIT", "STATUS / NEXT PIECE",
                "CHALLENGER PIT", well=WIDTH*2+2, status=SIDEBAR_WIDTH+2)?;
            writeln!(out, "RIVAL SCORE: {} | RIVAL ROWS: {}", duel.snapshot.score,duel.snapshot.lines)?;
        }
        write!(out, "+{}+   +{}+", "-".repeat(WIDTH*2), "-".repeat(SIDEBAR_WIDTH))?;
        if rival.is_some() { write!(out,"   +{}+", "-".repeat(WIDTH*2))?; }
        writeln!(out)?;
        for y in 0..VISIBLE_HEIGHT {
            if let Some(n)=notice.filter(|_| matches!(y,7|8)) {
                let line=n.line(y-7);
                let width=WIDTH*4+SIDEBAR_WIDTH+12;
                if interactive && !line.is_empty(){writeln!(out,"\x1b[1;91m{:^width$}\x1b[0m",line)?;}
                else{writeln!(out,"{:^width$}",line)?;}
                continue;
            }
            let board_y = VANISH_ROWS + y;
            write!(out, "|")?;
            for x in 0..WIDTH {
                let (kind,falling)=self.cell_at(x,board_y);
                draw_cell(out,kind,falling,interactive)?;
            }
            write!(out, "|   |")?;
            match y {
                0 => write!(out, "{:<width$}", format!(" NEXT PIECE: {}",SHAPE_NAMES[self.next_kind]), width=SIDEBAR_WIDTH)?,
                1..=4 => {
                    // Four-by-four preview with the same shape that the next spawn uses.
                    write!(out, "        ")?;
                    for x in 0..4 {
                        let present = SHAPES[self.next_kind].contains(&(x as i32,(y-1) as i32));
                        draw_cell(out, if present { (self.next_kind+1) as u8 } else { 0 }, false, interactive)?;
                    }
                    write!(out, "{:9}", "")?;
                }
                5 => write!(out, "{}", "-".repeat(SIDEBAR_WIDTH))?,
                6 => write!(out, "{:<width$}", format!(" SCORE: {}",self.score()), width=SIDEBAR_WIDTH)?,
                7 => write!(out, "{:<width$}", format!(" ROWS: {:04}/{}",self.rows,ADVERTISED_ROWS), width=SIDEBAR_WIDTH)?,
                8 => write!(out, "{:<width$}", " PIECES DRAWN", width=SIDEBAR_WIDTH)?,
                9..=15 => {
                    let i = y-9;
                    write!(out, "{:<width$}", format!(" {}  {:>12}",SHAPE_NAMES[i],self.drawn[i]), width=SIDEBAR_WIDTH)?;
                }
                _ => unreachable!(),
            }
            write!(out, "|")?;
            if let Some(duel)=rival {
                write!(out, "   |")?;
                for x in 0..WIDTH {
                    // The registry validates the snapshot shape and cell range.
                    let kind=duel.snapshot.board.get(board_y*WIDTH+x).copied().unwrap_or(0);
                    draw_cell(out,kind,false,interactive)?;
                }
                write!(out,"|")?;
            }
            writeln!(out)?;
        }
        write!(out, "+{}+   +{}+", "-".repeat(WIDTH*2), "-".repeat(SIDEBAR_WIDTH))?;
        if rival.is_some() { write!(out,"   +{}+", "-".repeat(WIDTH*2))?; }
        writeln!(out)?;
        write!(out, "A/D MOVE   W CW   Z CCW   S STEP   X DROP")?;
        if !interactive {writeln!(out)?;}
        out.flush()
    }
}

#[derive(Clone, Copy)]
enum End { GameOver, Disconnect, Quit }
impl End {
    fn as_str(self) -> &'static str {
        match self {
            Self::GameOver => "GAME OVER",
            Self::Disconnect => "CLIENT DISCONNECTED",
            Self::Quit => "SESSION CLOSED",
        }
    }
}

fn source_ip(connection: &str) -> Option<IpAddr> {
    connection.split_whitespace().next()?.parse().ok()
}

struct ScoreRecorder {
    ip: IpAddr,
    path: PathBuf,
}
impl ScoreRecorder {
    fn from_ssh_env() -> Option<Self> {
        let ip = source_ip(&std::env::var("SSH_CONNECTION").ok()?)?;
        let path = PathBuf::from(std::env::var_os("TARPIT_SCORE_DB")?);
        Some(Self { ip, path })
    }
    fn save(&self, score: u64, seconds: u64) -> io::Result<()> {
        // IpAddr has already restricted this string to an IP literal; no raw input
        // reaches SQL. Integers are capped to SQLite signed integer range.
        let score = score.min(i64::MAX as u64);
        let seconds = seconds.min(i64::MAX as u64);
        let sql = format!(
            "BEGIN IMMEDIATE; INSERT INTO high_score(source_ip,score,duration_seconds,updated_at) VALUES('{}',{},{},unixepoch()) ON CONFLICT(source_ip) DO UPDATE SET score=excluded.score,duration_seconds=excluded.duration_seconds,updated_at=excluded.updated_at WHERE excluded.score>high_score.score OR (excluded.score=high_score.score AND excluded.duration_seconds>high_score.duration_seconds); DELETE FROM high_score WHERE source_ip IN (SELECT source_ip FROM high_score ORDER BY score DESC,duration_seconds DESC,updated_at DESC,source_ip LIMIT -1 OFFSET 10000); COMMIT;",
            self.ip, score, seconds
        );
        let status = Command::new("sqlite3")
            .arg("-bail").arg("-cmd").arg(".timeout 2000")
            .arg(&self.path).arg(sql)
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
            .status()?;
        if status.success() { Ok(()) } else { Err(io::Error::other("high score save failed")) }
    }
}
fn checkpoint(recorder: Option<&ScoreRecorder>, game: &Game, start: Instant) {
    if let Some(r) = recorder {
        // Best effort; gameplay must continue if storage has a transient failure.
        let _ = r.save(game.score(), start.elapsed().as_secs());
    }
}


fn run(out: &mut impl Write, input: mpsc::Receiver<u8>, seed: u64,
       recorder: Option<&ScoreRecorder>, interactive: bool) -> io::Result<()> {
    run_controlled(out,input,Game::new(seed),seed,recorder,interactive,
        std::env::var_os("TARPIT_MATCH_DB").map(PathBuf::from),None,None)
}
fn run_controlled(out:&mut impl Write,input:mpsc::Receiver<u8>,mut game:Game,seed:u64,
    recorder:Option<&ScoreRecorder>,interactive:bool,match_path:Option<PathBuf>,
    mut pilot:Option<&mut crate::benchmark::Pilot>,auto_pilot:Option<AutoPilot>)->io::Result<()> {
    let start=Instant::now();
    // Only isolated operator load tests skip the newcomer grace period.
    let match_ready=start+if pilot.is_some(){Duration::ZERO}else{Duration::from_secs(15)};
    let mut link=None;
    let mut bot:Option<Bot>=None;
    let mut defense=Defense::new();
    let mut last_loop=start;
    let mut last_bot_pause=false;
    let mut waves_started=0u8;
    let mut waves_survived=0u8;
    let mut auto_keys=std::collections::VecDeque::new();
    let mut auto_piece=u64::MAX;
    let mut auto_y=i32::MIN;
    let mut next_auto=start;
    let mut auto_duel=false;
    let mut rival:Option<Rival>=None;
    let mut outbound=Attack::default();
    let mut next_poll=match_ready;
    let mut next_tick = start + TICK;
    let mut next_save = start + SAVE_INTERVAL;
    let mut next_render = start + RENDER_INTERVAL;
    let mut dirty = false;
    let end: io::Result<End> = (|| {
        game.render(out, 0, interactive, None)?;
        loop {
            let now = Instant::now();
            if pilot.as_ref().is_some_and(|p|p.expired()){return Ok(End::Quit);}
            if game.dead { return Ok(End::GameOver); }
            let elapsed=now.saturating_duration_since(start);
            if rival.is_none() && bot.is_none() {
                defense.advance_solo(now.saturating_duration_since(last_loop));
            }
            last_loop=now;
            defense.observe(elapsed,game.placed,game.rows);
            if bot.is_none() && link.is_none() && now>=next_poll && now>=match_ready {
                link=match_path.as_ref().and_then(|p|MatchClient::connect(p,&game.snapshot()).ok());
                if link.is_none(){next_poll=now+Duration::from_secs(1);}
            }
            if let Some(client)=link.as_mut() {
                if now >= next_poll {
                    let previous=rival.as_ref().map(|r|r.id);
                    let was_paused=rival.as_ref().is_some_and(|r|r.pause_ms>0);
                    match client.poll(&game.snapshot(),previous,outbound) {
                        Ok(exchange) => {
                            let changed=previous!=exchange.rival.as_ref().map(|r|r.id);
                            let paused=exchange.rival.as_ref().is_some_and(|r|r.pause_ms>0);
                            let had_rival=rival.is_some();
                            rival=exchange.rival;
                            if changed { game.reset_attack_cycle(); }
                            game.versus=rival.is_some() && !paused;
                            outbound=Attack::default();
                            if !exchange.incoming.is_empty() { auto_keys.clear();game.add_garbage(exchange.incoming); }
                            if changed || was_paused || paused { next_tick=Instant::now()+TICK; }
                            dirty|=had_rival || rival.is_some();
                        }
                        Err(_) => {
                            // Preserve the game and release the intro on a database error.
                            // Stale garbage must not be forwarded to a different opponent.
                            dirty|=rival.is_some();
                            rival=None;
                            game.versus=false;
                            game.reset_attack_cycle();
                            outbound=Attack::default();
                        }
                    }
                    next_poll=Instant::now()+MATCH_INTERVAL;
                }
            }
            // Real duels always win. Withdrawal is atomic, including a
            // pairing created by another client between matchmaking polls.
            if let Some(tier)=defense.ready(elapsed,now<match_ready||rival.is_some()||bot.is_some()) {
                let unpaired=match link.as_mut(){
                    Some(client)=>client.withdraw_if_solo().unwrap_or(false),
                    None=>true,
                };
                if unpaired {
                    drop(link.take());
                    outbound=Attack::default();
                    game.reset_attack_cycle();game.versus=false;
                    bot=Some(Bot::new(tier,seed.wrapping_add(u64::from(tier)*7919),elapsed));
                    waves_started=waves_started.saturating_add(1);
                    next_tick=now+TICK;dirty=true;
                }
            }
            let bot_paused=bot.as_ref().is_some_and(|b|b.paused(elapsed));
            dirty|=last_bot_pause!=bot_paused;
            last_bot_pause=bot_paused;
            let paused=rival.as_ref().is_some_and(|r|r.pause_ms>0)||bot_paused;
            if bot.is_some(){game.versus=!paused;}
            if now >= next_save {
                checkpoint(recorder, &game, start);
                next_save = Instant::now() + SAVE_INTERVAL;
            }
            // No fixed session deadline: the game can continue until game over,
            // client exit, disconnection, or output failure.
            if !paused && now >= next_tick {
                let cleared=game.step();
                outbound.accumulate(game.attacks(cleared));
                next_tick = now + TICK;
                dirty = true;
            }
            // A local bot exchanges the exact same garbage attacks as a
            // human duel, but never publishes a synthetic player or score.
            if let Some(b)=bot.as_mut(){
                if !paused {
                    dirty|=!outbound.is_empty();
                    b.game.add_garbage(outbound);
                    outbound=Attack::default();
                    if !game.dead {
                        if let Some(cleared)=b.step(elapsed){
                            let attack=b.game.attacks(cleared);
                            if !attack.is_empty(){auto_keys.clear();}
                            game.add_garbage(attack);dirty=true;
                        }
                    }
                }
                if paused {dirty=true;next_tick=now+TICK;}
                if !game.dead && (b.game.dead||b.expired(elapsed)){
                    defense.survived(b.tier);
                    waves_survived=waves_survived.saturating_add(1);
                    bot=None;game.versus=false;game.reset_attack_cycle();
                    outbound=Attack::default();next_poll=now;dirty=true;
                }
            }
            // Redraw movement promptly, independently of gravity, at a bounded rate.
            if dirty && now >= next_render {
                let bot_view=bot.as_ref().map(|b|b.rival(elapsed));
                game.render_with_notice(out,start.elapsed().as_secs(),interactive,
                    rival.as_ref().or(bot_view.as_ref()),bot.as_ref().and_then(|b|b.notice(elapsed)))?;
                game.attack_received=false;
                dirty = false;
                next_render = Instant::now() + RENDER_INTERVAL;
            }
            if game.dead { return Ok(End::GameOver); }
            let mut wake = if paused { next_save } else { next_tick.min(next_save) };
            if bot.is_none() && (link.is_some()||match_path.is_some()) {wake=wake.min(next_poll);}
            if let Some(b)=bot.as_ref(){wake=wake.min(start+b.next_wake(elapsed));}
            // Observe gameplay and cooldown even during long idle/paused intervals.
            wake=wake.min(now+Duration::from_millis(250));
            if dirty { wake = wake.min(next_render); }
            let wait = wake.saturating_duration_since(Instant::now());
            let key=if let Some(p)=pilot.as_deref_mut(){
                if paused {p.keys.clear();p.wait_until(wake);Err(RecvTimeoutError::Timeout)}
                else if p.wait_action(wake,Duration::from_millis(65)){
                    if p.piece!=game.placed||p.keys.is_empty()||game.attack_received{
                        p.piece=game.placed;p.keys=defense::plan_keys(&game,false);
                    }
                    Ok(p.keys.pop_front().unwrap_or(b'x'))
                }else{Err(RecvTimeoutError::Timeout)}
            }else if let Some(mode)=auto_pilot {
                let duel=bot.is_some()||rival.is_some();
                let interval=match mode{AutoPilot::Survivor=>survivor_interval(duel),AutoPilot::Master=>INPUT_INTERVAL};
                if duel!=auto_duel{next_auto=now+interval;auto_duel=duel;}
                if paused {auto_keys.clear();next_auto=now+interval;}
                let deadline=if paused{wake}else{wake.min(next_auto)};
                match input.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                    Ok(b'q'|b'Q'|3)=>Ok(b'q'),
                    Ok(_)=>Err(RecvTimeoutError::Timeout),
                    Err(RecvTimeoutError::Timeout) if !paused&&Instant::now()>=next_auto=>{
                        if auto_piece!=game.placed||auto_keys.is_empty()||matches!(mode,AutoPilot::Survivor)&&auto_y!=game.active.y{
                            auto_y=game.active.y;auto_piece=game.placed;auto_keys=match mode {AutoPilot::Master=>defense::plan_keys(&game,true),AutoPilot::Survivor=>defense::survivor_keys(&game)};
                        }
                        next_auto=Instant::now()+interval;
                        Ok(auto_keys.pop_front().unwrap_or(b'x'))
                    }
                    Err(e)=>Err(e),
                }
            }else{input.recv_timeout(wait)};
            match key {
                Ok(b'q' | b'Q' | 3) => return Ok(End::Quit),
                Ok(_) if paused => {}
                Ok(b'a' | b'A') => { game.shift(-1,0); dirty = true; }
                Ok(b'd' | b'D') => { game.shift(1,0); dirty = true; }
                Ok(b'w' | b'W') => { game.rotate(); dirty = true; }
                Ok(b'z' | b'Z') => { game.rotate_ccw(); dirty = true; }
                Ok(b's' | b'S') => {
                    let cleared=game.step();
                    outbound.accumulate(game.attacks(cleared));
                    dirty = true;
                }
                Ok(b'x' | b'X') => {
                    let cleared=game.drop_piece();
                    outbound.accumulate(game.attacks(cleared));
                    dirty = true;
                }
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => return Ok(End::Disconnect),
            }
            // Limit work from input floods in each session.
            thread::sleep(INPUT_INTERVAL);
        }
    })();
    // Drop matchmaking membership before final storage work.
    drop(link);
    // Save even if a client stopped reading its output.
    checkpoint(recorder, &game, start);
    let end = end?;
    let status = "ACCESS DENIED";
    writeln!(out, "\n{}\n{}\nHigh score: {} | Rows cleared: {} | Pieces placed: {} | Elapsed: {}s",
        end.as_str(),status,game.score(),game.rows,game.placed,start.elapsed().as_secs())?;
    if let Some(mode)=auto_pilot{
        writeln!(out,"PILOT TEST: {} | Seed {} | Defensive waves entered {} | Survived {}",
            match mode{AutoPilot::Master=>"master",AutoPilot::Survivor=>"survivor"},
            seed,waves_started,waves_survived)?;
    }
    out.flush()
}
pub fn benchmark(path:&std::path::Path,pilot:&mut crate::benchmark::Pilot,out:&mut crate::benchmark::Output)->io::Result<()> {
    let (_tx,rx)=mpsc::channel();
    run_controlled(out,rx,Game::new(pilot.rng),pilot.rng,None,true,Some(path.to_path_buf()),Some(pilot),None)
}
pub fn launch() -> io::Result<()> {
    // Operator-only diagnostics; never attach to production matchmaking or scores.
    let local=std::env::var_os("SSH_CONNECTION").is_none()&&std::env::var_os("SSH_TTY").is_none();
    if local {
        if let Some(path)=std::env::var_os("FAIL2PLAY_SMITE_SWEEP"){
            return bot_lab::smite_sweep(std::path::Path::new(&path));
        }
        if let Some(path)=std::env::var_os("FAIL2PLAY_BOT_LAB"){
            return bot_lab::run(std::path::Path::new(&path));
        }
        let mode=if std::env::var("FAIL2PLAY_SURVIVOR_TEST").ok().as_deref()==Some("1"){
            Some(AutoPilot::Survivor)
        }else if std::env::var("FAIL2PLAY_MASTER_TEST").ok().as_deref()==Some("1"){
            Some(AutoPilot::Master)
        }else{None};
        if let Some(mode)=mode{
            let seed=std::env::var("BOT_SEED").ok().and_then(|v|v.parse::<u64>().ok()).unwrap_or(17).max(1);
            return crate::terminal::run_with_io(|out,input,interactive|
                run_controlled(out,input,Game::new(seed),seed,None,interactive,None,None,Some(mode)));
        }
    }
    // Developer tool: FAIL2PLAY_BOT_DUEL="seer hunter" watches two bots play.
    // SSH clients cannot set environment variables (see sshd_config), so this
    // is reachable only from a local shell or `docker compose exec -e`.
    if let Some(spec) = std::env::var_os("FAIL2PLAY_BOT_DUEL") {
        let args: Vec<String> = spec.to_string_lossy().split_whitespace().map(String::from).collect();
        return bot::bot_duel(&args);
    }
    let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
    let recorder = ScoreRecorder::from_ssh_env();
    crate::terminal::run_with_io(|out, input, interactive|
        run(out, input, seed, recorder.as_ref(), interactive))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counterclockwise_rotation_is_inverse_and_respects_walls() {
        for kind in 0..7 {
            let mut g=Game::new(13);
            g.active=Piece{x:3,y:5,kind,cells:SHAPES[kind].to_vec()};
            let mut expect=g.active.cells.clone();expect.sort_unstable();
            g.rotate_ccw();g.rotate();
            let mut actual=g.active.cells.clone();actual.sort_unstable();
            assert_eq!(actual,expect);
            while g.shift(-1,0){}
            g.rotate_ccw();assert!(g.fits(&g.active));
        }
    }
    #[test]
    fn cascades_deliver_exact_mask_height_without_ordinary_rows() {
        for rows in 5..=12 {
            let mut g=Game::new(23);
            g.add_garbage(Attack::cascade(rows));
            assert_eq!(g.occupied_rows(),rows as usize);
            let index=g.last_formation.unwrap();
            for (y,mask) in garbage::sized_formation(index,rows).enumerate(){
                let actual=g.board[HEIGHT-rows as usize+y].iter().fold(0u16,|n,&v|(n<<1)|u16::from(v!=0));
                assert_eq!(actual,mask);
            }
        }
    }
    #[test]
    fn defensive_notice_is_centered_and_header_never_exposes_game_name() {
        let game=Game::new(7);
        let bot=Bot::new(1,17,Duration::ZERO);
        let rival=bot.rival(Duration::ZERO);
        for tier in [1,6] {
            for phase in 0..4 {
                let notice=Notice{tier,phase};
                let mut out=Vec::new();
                game.render_with_notice(&mut out,0,false,Some(&rival),Some(notice)).unwrap();
                let text=String::from_utf8(out).unwrap();
                let lines:Vec<_>=text.lines().collect();
                assert_eq!(lines[0],"ACCESS VERIFICATION");
                let grid=lines.iter().position(|l|l.starts_with('+')).unwrap();
                for n in 0..2 {
                    let line=lines[grid+8+n];
                    assert_eq!(line.trim(),notice.line(n));
                    assert_eq!(line.len(),77);
                    let left=line.len()-line.trim_start().len();
                    let right=line.len()-line.trim_end().len();
                    assert!(left.abs_diff(right)<=1);
                }
                assert!(!text.contains("Block-Tarpit"));
            }
        }
    }
    #[test]
    fn row_clear_moves_remaining_cells_down() {
        let mut g = Game::new(12);
        g.board[HEIGHT-1] = [1;WIDTH];
        g.board[HEIGHT-2][3] = 2;
        g.clear_rows();
        assert_eq!(g.rows,1);
        assert_eq!(g.board[HEIGHT-1][3],2);
        assert_eq!(g.board[HEIGHT-2][3],0);
    }
    #[test]
    fn no_off_board_movement() {
        let mut g = Game::new(12);
        while g.shift(-1,0) {}
        assert!(!g.shift(-1,0));
        assert!(g.fits(&g.active));
    }
    #[test]
    fn drops_until_game_over() {
        let mut g = Game::new(12);
        for _ in 0..100 { if g.dead { break; } g.drop_piece(); }
        assert!(g.dead);
    }
    #[test]
    fn unchanged_seed_same_sequence() {
        let mut a=Game::new(123);
        let mut b=Game::new(123);
        for _ in 0..25 { assert_eq!(a.next(),b.next()); }
    }
    #[test]
    fn single_row_and_placement_base_scores_are_unchanged() {
        let mut g = Game::new(99);
        g.rows = 4;
        g.placed = 17;
        assert_eq!(g.score(), 485);
    }
    #[test]
    fn same_lock_multi_row_clears_earn_progressive_points() {
        for (n, points) in [(1usize, 100u64), (2, 300), (3, 600), (4, 1000)] {
            for versus in [false, true] {
                let mut g = Game::new(7);
                g.versus = versus;
                for y in HEIGHT-n..HEIGHT {
                    g.board[y] = [1; WIDTH];
                    g.board[y][WIDTH-1] = 0;
                }
                g.active = Piece { x: (WIDTH-1) as i32, y: 0, kind: 0,
                    cells: vec![(0,0), (0,1), (0,2), (0,3)] };
                assert_eq!(g.drop_piece(), n as u32);
                let multiplier = if versus { 2 } else { 1 };
                assert_eq!(g.score(), (points + 5) * multiplier);
                assert_eq!(g.rows, n as u64);
                assert_eq!(g.placed, 1);
                assert_eq!(g.snapshot().score, g.score());
            }
        }
    }
    #[test]
    fn separate_clears_do_not_share_bonuses_or_reprice_previous_points() {
        let mut g = Game::new(7);
        assert_eq!(g.clear_rows(), 0);
        assert_eq!(g.score(), 0);
        for _ in 0..2 {
            g.board[HEIGHT-1] = [1; WIDTH];
            assert_eq!(g.clear_rows(), 1);
        }
        assert_eq!(g.score(), 200);
        g.versus = true;
        for y in HEIGHT-2..HEIGHT { g.board[y] = [1; WIDTH]; }
        assert_eq!(g.clear_rows(), 2);
        assert_eq!(g.score(), 800);
        g.versus = false;
        assert_eq!(g.clear_rows(), 0);
        assert_eq!(g.score(), 800);
        g.board[HEIGHT-1] = [1; WIDTH];
        assert_eq!(g.clear_rows(), 1);
        assert_eq!(g.score(), 900);
        assert_eq!(g.rows, 5);
    }
    #[test]
    fn cascade_rows_are_included_once_in_progressive_clear_score() {
        let mut g = Game::new(7);
        for y in HEIGHT-4..HEIGHT { g.board[y] = [8; WIDTH]; }
        for x in 0..WIDTH { g.board[HEIGHT-5-x%4][x] = 1; }
        assert_eq!(g.clear_rows(), 5);
        assert_eq!(g.cascade_bonus, 1);
        assert_eq!(g.score(), 1500);
        assert_eq!(g.rows, 5);
        assert_eq!(g.clear_rows(), 0);
        assert_eq!(g.score(), 1500);
    }
    #[test]
    fn clear_bonus_saturates_instead_of_overflowing() {
        let mut g = Game::new(7);
        g.multi_clear_bonus = u64::MAX - 1;
        for y in HEIGHT-2..HEIGHT { g.board[y] = [1; WIDTH]; }
        assert_eq!(g.clear_rows(), 2);
        assert_eq!(g.multi_clear_bonus, u64::MAX);
        assert_eq!(g.score(), u64::MAX);
    }
    #[test]
    fn garbage_has_one_hole_and_rises_existing_rows() {
        let mut g=Game::new(17);
        g.board[HEIGHT-1][2]=1;
        g.insert_garbage_row(4);
        assert_eq!(g.board[HEIGHT-2][2],1);
        assert_eq!(g.board[HEIGHT-1].iter().filter(|&&v|v==0).count(),1);
        assert_eq!(g.board[HEIGHT-1][4],0);
        assert!(g.board[HEIGHT-1].iter().all(|&v|v==0 || v==GARBAGE_KIND));
    }
    #[test]
    fn occupied_rows_exclude_active_piece_and_count_nonempty_locked_rows() {
        let mut g=Game::new(17);
        assert_eq!(g.occupied_rows(),0);
        g.board[HEIGHT-1][2]=1;
        g.board[HEIGHT-1][3]=1;
        assert_eq!(g.occupied_rows(),1);
        g.board[HEIGHT-3][4]=2;
        assert_eq!(g.occupied_rows(),2);
    }
    #[test]
    fn actual_pattern_attack_uses_current_occupied_rows() {
        let seed=(1..1000).find(|&n| {
            let mut g=Game::new(17);
            g.garbage_state=n;
            g.garbage_random() % 10 == 9
        }).unwrap();
        for occupied in 0..=3usize {
            let mut g=Game::new(17);
            for y in HEIGHT-occupied..HEIGHT { g.board[y][0]=1; }
            g.garbage_state=seed;
            g.add_garbage(Attack { lines:0, patterns:1 , ..Attack::default() });
            assert!(!g.dead);
            let added=g.occupied_rows()-occupied;
            if occupied==1 || occupied==2 {
                assert_eq!(added,FORMATIONS[9].len());
            } else {
                assert!((2..=4).contains(&added));
            }
        }
    }
    #[test]
    fn successive_received_formations_differ_even_when_entropy_repeats() {
        let mut g=Game::new(17);
        // The same seed would always select the same layout without exclusion.
        for _ in 0..20 {
            let previous=g.last_formation;
            g.board=[[0;WIDTH];HEIGHT];
            g.spawn();
            g.garbage_state=1;
            g.add_garbage(Attack { lines:0, patterns:1 , ..Attack::default() });
            assert_ne!(g.last_formation,previous);
            assert!(g.last_formation.is_some_and(|index| index < 9));
            assert!(!g.dead);
        }
    }
    #[test]
    fn solo_clears_and_new_matches_do_not_advance_a_duel_cycle() {
        let mut g=Game::new(7);
        for _ in 0..4 { assert_eq!(g.attacks(4),Attack::default()); }
        g.versus=true;
        for _ in 0..3 { assert_eq!(g.attacks(4),Attack { lines:3, patterns:0 , ..Attack::default() }); }
        g.reset_attack_cycle();
        assert_eq!(g.attacks(4),Attack { lines:3, patterns:0 , ..Attack::default() });
    }
    #[test]
    fn actual_four_line_clears_drive_the_cycle() {
        let mut g=Game::new(7);
        g.versus=true;
        for number in 1..=8 {
            for y in HEIGHT-4..HEIGHT {
                g.board[y]=[1;WIDTH];
                g.board[y][WIDTH-1]=0;
            }
            g.active=Piece { x:(WIDTH-1) as i32,y:0,kind:0,
                cells:vec![(0,0),(0,1),(0,2),(0,3)] };
            let cleared=g.drop_piece();
            assert_eq!(cleared,4);
            assert_eq!(g.occupied_rows(),0);
            assert_eq!(g.attacks(cleared),if number % 4 == 0 {
                Attack { lines:0, patterns:1 , ..Attack::default() }
            } else {
                Attack { lines:3, patterns:0 , ..Attack::default() }
            });
            assert_eq!(g.rows,number*4);
        }
    }
    #[test]
    fn ten_column_well_and_snapshot_geometry() {
        let g=Game::new(7);
        assert_eq!(WIDTH,10);
        assert_eq!(VISIBLE_HEIGHT,16);
        assert_eq!(VANISH_ROWS,4);
        assert_eq!(HEIGHT,20);
        assert_eq!(g.snapshot().board.len(),200);
    }
    #[test]
    fn vanish_zone_spawns_all_shapes_at_visible_ceiling() {
        let mut g=Game::new(17);
        for kind in 0..SHAPES.len() {
            g.next_kind=kind;
            g.spawn();
            assert!(!g.dead);
            assert_eq!(g.active.cells.iter().map(|&(_,dy)| g.active.y+dy).max(),
                       Some(VANISH_ROWS as i32));
            assert!(g.fits(&g.active));
        }
    }
    #[test]
    fn partial_hidden_lock_is_retained_and_revealed_by_line_clear() {
        let mut g=Game::new(17);
        g.active=Piece { x:0,y:VANISH_ROWS as i32-1,kind:3,cells:SHAPES[3].to_vec() };
        g.board[VANISH_ROWS+1][0]=1; // support below the O piece
        assert_eq!(g.lock(),0);
        assert!(!g.dead);
        assert_eq!(g.board[VANISH_ROWS-1][0],4);
        assert_eq!(g.board[VANISH_ROWS][0],4);
        g.board[VANISH_ROWS]=[1;WIDTH];
        assert_eq!(g.clear_rows(),1);
        assert_eq!(g.board[VANISH_ROWS][0],4);
        assert_eq!(g.board[VANISH_ROWS-1][0],0);
    }
    #[test]
    fn fully_hidden_lock_and_blocked_spawn_top_out() {
        let mut g=Game::new(17);
        g.active=Piece { x:0,y:VANISH_ROWS as i32-2,kind:3,cells:SHAPES[3].to_vec() };
        g.board[VANISH_ROWS][0]=1;
        assert!(!g.shift(0,1));
        assert_eq!(g.lock(),0);
        assert!(g.dead);
        assert_eq!(g.placed,0);
        let mut g=Game::new(17);
        g.next_kind=3;
        g.board[VANISH_ROWS-1][(WIDTH-2)/2]=1;
        g.spawn();
        assert!(g.dead);
    }
    #[test]
    fn garbage_pushes_into_hidden_rows_and_top_outs_only_on_buffer_overflow() {
        let mut g=Game::new(17);
        g.board[VANISH_ROWS][0]=1;
        for shift in 1..=VANISH_ROWS {
            g.insert_garbage_row(0);
            assert!(!g.dead);
            assert_eq!(g.board[VANISH_ROWS-shift][0],1);
        }
        g.insert_garbage_row(0);
        assert!(g.dead);
        assert_eq!(g.board[0][0],1);
    }
    #[test]
    fn hidden_settled_rows_collide_and_count_for_formation_eligibility() {
        let mut g=Game::new(17);
        g.board[0][0]=1;
        g.board[1][0]=1;
        g.board[HEIGHT-1][0]=1;
        assert_eq!(g.occupied_rows(),3);
        let hidden=Piece { x:0,y:0,kind:0,cells:SHAPES[0].to_vec() };
        assert!(!g.fits(&hidden));
    }
    #[test]
    fn snapshot_keeps_hidden_rows_but_both_wells_render_only_visible_rows() {
        let mut g=Game::new(17);
        g.board[0][0]=GARBAGE_KIND;
        g.board[VANISH_ROWS][0]=1;
        let mut peer=Game::new(18);
        peer.board[0][0]=GARBAGE_KIND;
        peer.board[VANISH_ROWS][0]=2;
        let rival=Rival { id:2,snapshot:peer.snapshot(),pause_ms:0 };
        assert_eq!(rival.snapshot.board[0],GARBAGE_KIND);
        assert_eq!(g.snapshot().board[0],GARBAGE_KIND);
        let mut out=Vec::new();
        g.render(&mut out,0,false,Some(&rival)).unwrap();
        let text=String::from_utf8(out).unwrap();
        let rows:Vec<_>=text.lines().filter(|line|line.starts_with('|')).collect();
        assert_eq!(rows.len(),VISIBLE_HEIGHT);
        assert!(rows[0].starts_with("|II"));
        assert!(rows[0].rsplit_once("   |").unwrap().1.starts_with("JJ"));
        assert!(!rows.iter().any(|line|line.contains("##")));
    }
    #[test]
    fn formation_rows_keep_order_and_preserve_existing_blocks() {
        let mut g=Game::new(17);
        g.board[HEIGHT-1][0]=1;
        for &row in FORMATIONS[9] { g.insert_garbage_mask(row); }
        assert!(!g.dead);
        let height=FORMATIONS[9].len();
        assert_eq!(g.board[HEIGHT-height-1][0],1);
        for (y,&mask) in FORMATIONS[9].iter().enumerate() {
            for x in 0..WIDTH {
                let expected=if mask & (1 << (WIDTH-1-x)) != 0 { GARBAGE_KIND } else { 0 };
                assert_eq!(g.board[HEIGHT-height+y][x],expected);
            }
        }
    }
    #[test]
    fn versus_bonus_only_applies_to_duel_events() {
        let mut g=Game::new(7);
        g.rows=10; g.placed=12;
        let solo=g.score();
        assert_eq!(g.attacks(4),Attack::default());
        g.versus=true;
        assert_eq!(g.attacks(1),Attack::default());
        assert_eq!(g.attacks(2),Attack { lines:1, patterns:0 , ..Attack::default() });
        assert_eq!(g.attacks(3),Attack { lines:2, patterns:0 , ..Attack::default() });
        for _ in 0..3 { assert_eq!(g.attacks(4),Attack { lines:3, patterns:0 , ..Attack::default() }); }
        assert_eq!(g.attacks(4),Attack { lines:0, patterns:1 , ..Attack::default() });
        g.board[HEIGHT-1]=[1;WIDTH];
        g.clear_rows();
        assert_eq!(g.score(),solo+200);
        g.versus=false;
        g.board[HEIGHT-1]=[1;WIDTH];
        g.clear_rows();
        assert_eq!(g.score(),solo+300);
    }
    #[test]
    fn duel_render_shows_both_boards_and_introduction() {
        let g=Game::new(7);
        let rival=Rival { id:2,snapshot:g.snapshot(),pause_ms:1500 };
        let mut out=Vec::new();
        g.render(&mut out,0,false,Some(&rival)).unwrap();
        let text=String::from_utf8(out).unwrap();
        assert!(text.contains("A new challenger has arrived"));
        assert!(text.contains("YOUR PIT"));
        assert!(text.contains("CHALLENGER PIT"));
    }
    #[test]
    fn fully_colored_ten_column_duel_fits_the_bounded_frame_writer() {
        let mut g=Game::new(7);
        g.board=[[GARBAGE_KIND;WIDTH];HEIGHT];
        g.rows=u64::MAX;
        g.placed=u64::MAX;
        g.drawn=[u64::MAX;7];
        let rival=Rival { id:2,snapshot:Snapshot {
            board:vec![GARBAGE_KIND;WIDTH*HEIGHT],score:u64::MAX,lines:u64::MAX,
        },pause_ms:0 };
        let (tx,rx)=mpsc::sync_channel(1);
        let mut writer=FrameWriter { tx, buf:Vec::new() };
        g.render(&mut writer,u64::MAX,true,Some(&rival)).unwrap();
        let frame=rx.try_recv().unwrap();
        assert!(frame.len()<=8192);
    }
    #[test]
    fn adhd_dos_label_is_gameplay_only() {
        let mut g=Game::new(7);
        let rival=Rival { id:2,snapshot:g.snapshot(),pause_ms:0 };
        g.add_garbage(Attack { lines:1, patterns:0 , ..Attack::default() });
        let mut out=Vec::new();
        g.render(&mut out,0,false,Some(&rival)).unwrap();
        let text=String::from_utf8(out).unwrap();
        assert!(text.contains("ADH-D-DoS"));
        assert!(text.contains("incoming well interference"));
    }
    #[test]
    fn preview_matches_next_spawn_and_updates_counters() {
        let mut g = Game::new(21);
        let previewed = g.next_kind;
        let old_counts = g.drawn;
        g.spawn();
        assert_eq!(g.active.kind, previewed);
        assert_eq!(g.active.cells, SHAPES[previewed].to_vec());
        assert_eq!(g.drawn[previewed], old_counts[previewed] + 1);
    }
    #[test]
    fn all_seven_shapes_are_four_distinct_connected_cells() {
        use std::collections::HashSet;
        for shape in SHAPES {
            let cells: HashSet<_> = shape.into_iter().collect();
            assert_eq!(cells.len(), 4);
            let mut visited = HashSet::new();
            let mut stack = vec![shape[0]];
            while let Some((x,y)) = stack.pop() {
                if !visited.insert((x,y)) { continue; }
                for c in [(x-1,y),(x+1,y),(x,y-1),(x,y+1)] {
                    if cells.contains(&c) && !visited.contains(&c) { stack.push(c); }
                }
            }
            assert_eq!(visited.len(),4);
        }
    }
    #[test]
    fn milestone_does_not_end_real_session_and_rows_keep_counting() {
        let mut g=Game::new(7);
        g.rows=1999;
        // A legal O-piece drop clears two settled rows, crossing the milestone.
        for y in HEIGHT-2..HEIGHT{
            g.board[y]=[1;WIDTH];g.board[y][0]=0;g.board[y][1]=0;
        }
        g.active=Piece{x:0,y:VANISH_ROWS as i32-1,kind:3,cells:SHAPES[3].to_vec()};
        let(tx,rx)=mpsc::channel();
        for key in [b'x',b'x',b'q'] {tx.send(key).unwrap();}
        let mut out=Vec::new();
        run_controlled(&mut out,rx,g,7,None,false,None,None,None).unwrap();
        let output=String::from_utf8(out).unwrap();
        assert!(output.contains("ROWS: 1999/2000"),"{output}");
        assert!(output.contains("Rows cleared: 2001 | Pieces placed: 2"),"{output}");
        assert!(output.contains("SESSION CLOSED"));
        assert!(!output.contains("CHALLENGE COMPLETE"));
        let mut g=Game::new(7);g.rows=12001;
        let mut frame=Vec::new();g.render(&mut frame,0,false,None).unwrap();
        let frame=String::from_utf8(frame).unwrap();
        assert!(frame.contains("2000 rows for release"));
        assert!(frame.contains("ROWS: 12001/2000"));
    }
    #[test]
    fn verification_header_is_identical_in_every_mode() {
        let g = Game::new(7);
        let paused = Rival { id:2,snapshot:g.snapshot(),pause_ms:1500 };
        let active = Rival { id:2,snapshot:g.snapshot(),pause_ms:0 };
        for rival in [None, Some(&paused), Some(&active)] {
            for interactive in [false, true] {
                let mut out = Vec::new();
                g.render(&mut out, 0, interactive, rival).unwrap();
                let text = String::from_utf8(out).unwrap();
                let visible = text.strip_prefix("\x1b[2J\x1b[H").unwrap_or(&text);
                assert_eq!(visible.lines().next(), Some("ACCESS VERIFICATION"));
                assert!(!visible.contains("FAIL2PLAY"));
                assert!(!visible.contains("BLOCK TARPIT"));
                assert!(!visible.contains("DUEL VERIFICATION"));
            }
        }
    }
    #[test]
    fn no_ansi_codes_in_scripted_render() {
        let g = Game::new(7);
        let mut out=Vec::new();
        g.render(&mut out, 0, false, None).unwrap();
        let s=String::from_utf8(out).unwrap();
        assert!(!s.contains('\x1b'));
        assert!(s.contains("NEXT PIECE"));
        assert!(s.contains("PIECES DRAWN"));
        assert!(s.contains("ROWS: 0000/2000"));
    }
    #[test]
    fn source_ip_is_parsed_and_validated() {
        assert_eq!(source_ip("192.0.2.1 1234 192.0.2.2 2222").unwrap().to_string(), "192.0.2.1");
        assert!(source_ip("2001:db8::1 2222 2001:db8::2 2222").is_some());
        assert!(source_ip("not-an-ip 1234").is_none());
    }
    #[test]
    fn blocked_output_is_bounded() {
        let (tx, _rx) = mpsc::sync_channel(1);
        let mut w = FrameWriter { tx, buf: Vec::new() };
        w.write_all(b"one").unwrap(); w.flush().unwrap();
        w.write_all(b"two").unwrap();
        assert!(w.flush().is_err());
    }
    #[test]
    fn quit_never_grants_shell_access() {
        let (tx,rx)=mpsc::channel();
        tx.send(b'q').unwrap();
        let mut out=Vec::new();
        run(&mut out,rx,42,None,false).unwrap();
        let s=String::from_utf8(out).unwrap();
        assert_eq!(s.lines().next(), Some("ACCESS VERIFICATION"));
        assert!(!s.contains("FAIL2PLAY"));
        assert!(!s.contains("BLOCK TARPIT"));
        assert!(s.contains("2000 rows for release"));
        assert!(s.contains("NEXT PIECE"));
        assert!(s.contains("ACCESS DENIED"));
        assert!(!s.contains("Q disconnect"));
    }
}
