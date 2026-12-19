//! Original bounded procedural floor. The gate is its only east/west crossing.
use std::collections::VecDeque;

pub const WIDTH: usize = 29;
pub const HEIGHT: usize = 15;
pub const CELLS: usize = WIDTH * HEIGHT;
pub const GATE_X: usize = WIDTH / 2;
pub type Pos = usize;
pub const fn pos(x: usize, y: usize) -> Pos { y * WIDTH + x }
pub fn safe(p: Pos) -> bool { (1..=4).contains(&(p % WIDTH)) && (1..=3).contains(&(p / WIDTH)) }
pub fn distance(a: Pos,b: Pos) -> usize { (a%WIDTH).abs_diff(b%WIDTH)+(a/WIDTH).abs_diff(b/WIDTH) }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir { Up, Down, Left, Right }
pub fn neighbor(p: Pos,d: Dir) -> Option<Pos> {
    if p>=CELLS {return None}
    let (x,y)=(p%WIDTH,p/WIDTH);
    match d {
        Dir::Up if y>0=>Some(p-WIDTH),
        Dir::Down if y+1<HEIGHT=>Some(p+WIDTH),
        Dir::Left if x>0=>Some(p-1),
        Dir::Right if x+1<WIDTH=>Some(p+1),
        _=>None,
    }
}
pub fn neighbors(p: Pos) -> impl Iterator<Item=Pos> {
    [Dir::Up,Dir::Left,Dir::Right,Dir::Down].into_iter().filter_map(move |d|neighbor(p,d))
}

struct Rng(u64);
impl Rng {
    fn new(seed:i64)->Self { Self((seed as u64)^0x9e3779b97f4a7c15) }
    fn next(&mut self,n:usize)->usize {
        self.0=self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z=self.0;
        z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);
        ((z^(z>>31))%(n as u64)) as usize
    }
}

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct Map {
    floor: [bool;CELLS],
    pub door: Pos,
    pub exit: Pos,
    pub key: Pos,
    pub blade: Pos,
    pub pet: Pos,
    pub enemies: [Pos;6],
}
impl Map {
    pub fn generate(seed:i64)->Self {
        let mut rng=Rng::new(seed);
        let door=pos(GATE_X,3+rng.next(HEIGHT-6));
        let mut map=Self{floor:[false;CELLS],door,exit:pos(WIDTH-2,HEIGHT-2),
            key:pos(10,4+rng.next(HEIGHT-6)),blade:pos(11,2+rng.next(HEIGHT-4)),
            pet:pos(5,2),enemies:[0;6]};
        for y in 1..HEIGHT-1 {
            for x in 1..WIDTH-1 {
                if x!=GATE_X {map.floor[pos(x,y)]=true;}
            }
        }
        map.floor[door]=true;
        // Keep gate approaches, supplies, entrance, and key location connected.
        for _ in 0..50 {
            let p=pos(1+rng.next(WIDTH-2),1+rng.next(HEIGHT-2));
            if !map.floor[p] || safe(p) || distance(p,door)<=1 ||
               [map.exit,map.key,map.blade,map.pet].contains(&p) {continue}
            map.floor[p]=false;
            if map.reachable(pos(1,1),true).iter().filter(|&&v|v).count()!=
                map.floor.iter().filter(|&&v|v).count() {
                map.floor[p]=true;
            }
        }
        let mut candidates:Vec<_>=(0..CELLS).filter(|&p|map.floor[p]&&!safe(p)&&
            p!=door&&distance(p,pos(4,3))>=4&&
            ![map.exit,map.key,map.blade,map.pet].contains(&p)).collect();
        for i in 0..map.enemies.len() {
            // Three foes beyond the gate, three in the western galleries.
            let indexes:Vec<_>=candidates.iter().enumerate().filter(|(_,p)|
                if i<3 {**p%WIDTH>GATE_X} else {**p%WIDTH<GATE_X})
                .map(|(i,_)|i).collect();
            let chosen=indexes[rng.next(indexes.len())];
            map.enemies[i]=candidates.swap_remove(chosen);
        }
        map
    }
    pub fn tile(&self,p:Pos)->bool {self.floor.get(p).copied().unwrap_or(false)}
    pub fn walkable(&self,p:Pos,unlocked:bool)->bool {self.tile(p)&&(p!=self.door||unlocked)}
    pub fn reachable(&self,start:Pos,unlocked:bool)->[bool;CELLS] {
        let mut seen=[false;CELLS];
        if !self.walkable(start,unlocked){return seen}
        let mut queue=VecDeque::from([start]);seen[start]=true;
        while let Some(p)=queue.pop_front(){
            for q in neighbors(p) {
                if self.walkable(q,unlocked)&&!seen[q] {seen[q]=true;queue.push_back(q);}
            }
        }
        seen
    }
    // First step of a shortest path. Target can be occupied, but the caller
    // never moves onto it. Other occupied squares are blocked.
    pub fn toward(&self,start:Pos,target:Pos,unlocked:bool,blocked:impl Fn(Pos)->bool)->Option<Pos>{
        if start==target||!self.walkable(start,unlocked)||!self.walkable(target,unlocked){return None}
        let mut seen=[false;CELLS];seen[start]=true;
        let mut queue=VecDeque::new();
        for q in neighbors(start){
            if self.walkable(q,unlocked)&&(q==target||!blocked(q)){
                seen[q]=true;queue.push_back((q,q));
            }
        }
        while let Some((p,first))=queue.pop_front(){
            if p==target{return Some(first)}
            for q in neighbors(p){
                if !seen[q]&&self.walkable(q,unlocked)&&(q==target||!blocked(q)){
                    seen[q]=true;queue.push_back((q,first));
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seeded_floors_connected_key_before_gate_exit_after_gate(){
        let base=Map::generate(0);
        assert_ne!(base,Map::generate(1));
        for seed in 0..128 {
            let m=Map::generate(seed);
            let west=m.reachable(pos(1,1),false);
            assert!(west[m.key]&&west[m.blade]&&west[m.pet]);
            assert!(!west[m.exit]&&!west[m.door]);
            let all=m.reachable(pos(1,1),true);
            assert!(all[m.exit]&&all[m.door]);
            for p in 0..CELLS {
                assert_eq!(all[p],m.tile(p));
                if safe(p){assert!(m.tile(p));}
                if p%WIDTH==0||p%WIDTH==WIDTH-1||p/WIDTH==0||p/WIDTH==HEIGHT-1 {
                    assert!(!m.tile(p));
                }
            }
            assert!(m.enemies.iter().all(|&p|m.tile(p)&&!safe(p)));
            assert_eq!(m,Map::generate(seed));
        }
    }
}
