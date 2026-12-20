//! Immutable original level catalog and server-side movement validation.
use std::sync::OnceLock;
pub const MAX_WIDTH: usize = 24;
pub const MAX_HEIGHT: usize = 16;
pub const MAX_CELLS: usize = MAX_WIDTH * MAX_HEIGHT;
pub const MAX_PLAYERS: usize = 8;
pub const LEASE_SECONDS: i64 = 30;
pub const RESET_COOLDOWN: i64 = 45;
pub const LEGACY_COUNT: usize = 254;
pub const LEVEL_COUNT: usize = LEGACY_COUNT + 50 + 100 + 70;

// Stable catalog IDs; each collection contributes its next ten puzzles per
// band. The original three showcases join bands matching their design size.
pub fn campaign_bands() -> Vec<Vec<usize>> {
    let packs = [(4, 250), (LEGACY_COUNT, 50), (LEGACY_COUNT + 50, 100),
        (LEGACY_COUNT + 150, 70)];
    (0..25).map(|band| {
        let mut ids = Vec::new();
        match band {
            0 => ids.push(1),
            1 => ids.push(2),
            15 => ids.push(3),
            _ => {}
        }
        for (start, len) in packs {
            let offset = band * 10;
            if offset < len {
                ids.extend(start + offset..start + (offset + 10).min(len));
            }
        }
        ids
    }).collect()
}
pub type Position = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction { Up, Down, Left, Right }

pub struct Level {
    pub width: usize,
    pub height: usize,
    tiles: Vec<u8>,
    pub start: Position,
    pub initial_crates: Vec<Position>,
    pub crate_count: usize,
}

impl Level {
    pub fn tile(&self, pos: Position) -> u8 { self.tiles.get(pos).copied().unwrap_or(b'#') }
    pub fn floor(&self, pos: Position) -> bool { self.tile(pos) != b'#' }
    pub fn target(&self, pos: Position) -> bool { matches!(self.tile(pos), b'o'|b'*'|b'+') }
    fn adjacent(&self, pos: Position, dir: Direction) -> Option<Position> {
        let (x,y)=((pos%self.width) as i32,(pos/self.width) as i32);
        let (dx,dy)=match dir { Direction::Up=>(0,-1),Direction::Down=>(0,1),
            Direction::Left=>(-1,0),Direction::Right=>(1,0) };
        let (nx,ny)=(x+dx,y+dy);
        if nx<0 || ny<0 || nx>=self.width as i32 || ny>=self.height as i32 { return None; }
        Some(ny as usize*self.width+nx as usize)
    }
}

fn parse_level(block: &str) -> Result<Level,String> {
    let rows:Vec<_>=block.lines().collect();
    let height=rows.len();
    let width=rows.first().map_or(0,|r|r.len());
    if !(3..=MAX_WIDTH).contains(&width) || !(3..=MAX_HEIGHT).contains(&height)
        || rows.iter().any(|r|r.len()!=width) { return Err("invalid dimensions".into()); }
    let mut tiles=Vec::with_capacity(width*height);
    let mut initial_crates=Vec::new();
    let mut targets=0;
    let mut start=None;
    for (y,row) in rows.iter().enumerate() {
        for (x,c) in row.bytes().enumerate() {
            if !matches!(c,b'#'|b'.'|b'o'|b'$'|b'*'|b'@'|b'+') {
                return Err("invalid tile".into());
            }
            if (x==0||y==0||x==width-1||y==height-1) && c!=b'#' {
                return Err("unsealed level boundary".into());
            }
            let pos=y*width+x;
            if matches!(c,b'$'|b'*') { initial_crates.push(pos); }
            if matches!(c,b'o'|b'*'|b'+') { targets+=1; }
            if matches!(c,b'@'|b'+') && start.replace(pos).is_some() {
                return Err("multiple player starts".into());
            }
            tiles.push(c);
        }
    }
    let start=start.ok_or_else(||"missing player start".to_string())?;
    if targets==0 || targets!=initial_crates.len()
        || initial_crates.iter().all(|&p|tiles[p]==b'*')
        || tiles.iter().filter(|&&t|t!=b'#').count()<targets+MAX_PLAYERS {
        return Err("invalid crate/target counts or capacity".into());
    }
    Ok(Level{width,height,tiles,start,initial_crates,crate_count:targets})
}

static LEVELS: OnceLock<Vec<Level>>=OnceLock::new();
pub fn levels() -> &'static [Level] {
    LEVELS.get_or_init(|| {
        let result:Vec<_>=include_str!("levels.txt").trim().split("\n\n").enumerate()
            .map(|(i,block)|parse_level(block).unwrap_or_else(|e|panic!("Counter level {}: {e}",i+1)))
            .collect();
        assert_eq!(result.len(),LEVEL_COUNT);
        result
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Player { pub id: i64, pub pos: Position, pub seen: i64 }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reset { pub by: i64, pub at: i64 }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    pub revision: i64,
    pub level: usize, // stable catalog ID
    pub step: usize, // zero-based position in the persisted campaign
    pub crates: Vec<Position>,
    pub players: Vec<Player>,
    pub last_reset: Option<Reset>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Movement { pub to: Position, pub crate_move: Option<(Position, Position)> }

impl Room {
    pub fn template(&self) -> &'static Level { &levels()[self.level] }
    pub fn covered(&self) -> usize { self.crates.iter().filter(|&&p| self.template().target(p)).count() }
    pub fn solved(&self) -> bool { self.covered()==self.template().crate_count }
    pub fn final_level(&self) -> bool { self.step+1==levels().len() }
    pub fn reset_wait(&self,now:i64) -> i64 {
        self.last_reset.map_or(0,|r|RESET_COOLDOWN.saturating_sub(now.saturating_sub(r.at)).clamp(0,RESET_COOLDOWN))
    }
    pub fn free(&self,p:Position) -> bool {
        self.template().floor(p) && !self.crates.contains(&p) && !self.players.iter().any(|other|other.pos==p)
    }
    pub fn spawn(&self) -> Option<Position> {
        let level=self.template();
        if self.free(level.start) { return Some(level.start); }
        (0..level.width*level.height).find(|&p|!level.target(p)&&self.free(p))
            .or_else(||(0..level.width*level.height).find(|&p|self.free(p)))
    }
    pub fn movement(&self,id:i64,dir:Direction) -> Option<Movement> {
        let level=self.template();
        let player=self.players.iter().find(|p|p.id==id)?;
        let to=level.adjacent(player.pos,dir)?;
        if !level.floor(to)||self.players.iter().any(|p|p.pos==to) {return None;}
        let crate_move=if self.crates.contains(&to) {
            let beyond=level.adjacent(to,dir)?;
            if !self.free(beyond) {return None;}
            Some((to,beyond))
        } else {None};
        Some(Movement{to,crate_move})
    }
    pub fn valid(&self) -> bool {
        let Some(level)=levels().get(self.level) else {return false;};
        if self.step>=LEVEL_COUNT || self.crates.len()!=level.crate_count || self.players.len()>MAX_PLAYERS || self.revision<0 {return false;}
        let mut occupied=[false;MAX_CELLS];
        for p in self.crates.iter().copied().chain(self.players.iter().map(|p|p.pos)) {
            if !level.floor(p)||occupied[p] {return false;}
            occupied[p]=true;
        }
        self.players.iter().all(|p|p.id>0&&p.seen>=0)
            && self.players.windows(2).all(|p|p[0].id<p[1].id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bands_cover_every_catalog_id_once_and_in_collection_order() {
        let bands=campaign_bands();
        let mut ids=vec![0];
        for (band, entries) in bands.iter().enumerate() {
            for &(base, len) in &[(4,250),(254,50),(304,100),(404,70)] {
                let actual:Vec<_>=entries.iter().copied().filter(|&i|i>=base&&i<base+len).collect();
                let start=(band*10).min(len);
                let end=(start+10).min(len);
                assert_eq!(actual,(base+start..base+end).collect::<Vec<_>>());
            }
            ids.extend(entries);
        }
        ids.sort_unstable();
        assert_eq!(ids,(0..LEVEL_COUNT).collect::<Vec<_>>());
    }
    #[test]
    fn every_original_level_has_a_complete_verified_solution() {
        let solutions:Vec<_>=include_str!("levels.solutions").lines().collect();
        assert_eq!(solutions.len(),levels().len());
        for (i,(level,solution)) in levels().iter().zip(solutions).enumerate() {
            let mut room=Room{revision:0,level:i,step:i,crates:level.initial_crates.clone(),
                players:vec![Player{id:1,pos:level.start,seen:0}],last_reset:None};
            for key in solution.bytes() {
                let dir=match key {b'w'=>Direction::Up,b's'=>Direction::Down,b'a'=>Direction::Left,
                    b'd'=>Direction::Right,_=>panic!("invalid certificate")};
                let m=room.movement(1,dir).unwrap_or_else(||panic!("level {} blocked at {:?}",i+1,room));
                room.players[0].pos=m.to;
                if let Some((from,to))=m.crate_move {
                    *room.crates.iter_mut().find(|p|**p==from).unwrap()=to;
                }
                assert!(room.valid());
            }
            assert!(room.solved(),"level {}",i+1);
        }
    }
    #[test]
    fn walls_peers_and_crate_chains_prevent_invalid_movement() {
        let w=levels()[0].width;
        let mut room=Room{revision:0,level:0,step:0,crates:levels()[0].initial_crates.clone(),players:vec![
            Player{id:1,pos:2*w+2,seen:0},Player{id:2,pos:2*w+4,seen:0}],last_reset:None};
        assert!(room.movement(1,Direction::Right).is_none());
        room.players[1].pos=w+2;
        assert!(room.movement(1,Direction::Up).is_none());
        room.crates[1]=2*w+4;
        assert!(room.movement(1,Direction::Right).is_none());
        room.players[0].pos=w+1;
        assert!(room.movement(1,Direction::Left).is_none());
    }
}
