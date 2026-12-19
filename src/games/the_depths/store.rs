//! A bounded shared snapshot is read and validated under the SQLite writer
//! lock. Every movement, death, loot transfer and pet change commits atomically.
use super::{map::Map,model::*};
use rusqlite::{params,Connection,Transaction,TransactionBehavior};
use std::{path::Path,time::Duration};
const SCHEMA:&str=include_str!("schema.sql");
pub struct Store {conn:Connection,map:Map,seed:i64}
pub struct View {pub world:World,pub turn:Turn}
fn invalid()->rusqlite::Error{rusqlite::Error::InvalidQuery}

fn load(tx:&Transaction<'_>,map:&Map,expected_seed:i64)->rusqlite::Result<World>{
    let (seed,revision,tick,next_id,unlocked,pet,owner):(i64,i64,i64,i64,bool,i64,Option<i64>)=
        tx.query_row("SELECT seed,revision,tick,next_id,unlocked,pet,owner FROM depths_world WHERE id=1",[],
            |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?)))?;
    if seed!=expected_seed{return Err(invalid())}
    let players={
        let mut stmt=tx.prepare("SELECT id,position,hp,hunger,food,has_key,blade,score,turns,seen FROM depths_players ORDER BY id LIMIT 9")?;
        let rows=stmt.query_map([],|r|Ok(Player{id:r.get(0)?,pos:r.get::<_,i64>(1)? as usize,hp:r.get(2)?,
            hunger:r.get(3)?,food:r.get(4)?,key:r.get(5)?,blade:r.get(6)?,score:r.get(7)?,turns:r.get(8)?,seen:r.get(9)?}))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    let enemies={
        let mut stmt=tx.prepare("SELECT id,position,hp FROM depths_enemies ORDER BY id LIMIT 7")?;
        let rows=stmt.query_map([],|r|Ok(Enemy{id:r.get::<_,i64>(0)? as usize,pos:r.get::<_,i64>(1)? as usize,hp:r.get(2)?}))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    let items={
        let mut stmt=tx.prepare("SELECT position,kind,qty FROM depths_items ORDER BY position,kind LIMIT 97")?;
        let rows=stmt.query_map([],|r|Ok(Item{pos:r.get::<_,i64>(0)? as usize,kind:Kind::from_i64(r.get(1)?).ok_or_else(invalid)?,qty:r.get(2)?}))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    let corpses={
        let mut stmt=tx.prepare("SELECT player_id,position,tick FROM depths_corpses ORDER BY tick,player_id LIMIT 33")?;
        let rows=stmt.query_map([],|r|Ok(Corpse{id:r.get(0)?,pos:r.get::<_,i64>(1)? as usize,tick:r.get(2)?}))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    let world=World{seed,revision,tick,next_id,unlocked,pet:pet as usize,owner,players,enemies,items,corpses,map:map.clone()};
    if !world.valid(){return Err(invalid())}
    Ok(world)
}
fn save(tx:&Transaction<'_>,w:&World)->rusqlite::Result<()>{
    if !w.valid(){return Err(invalid())}
    tx.execute("INSERT INTO depths_world VALUES(1,?1,?2,?3,?4,?5,?6,?7)
        ON CONFLICT(id) DO UPDATE SET revision=excluded.revision,tick=excluded.tick,next_id=excluded.next_id,
            unlocked=excluded.unlocked,pet=excluded.pet,owner=excluded.owner",
        params![w.seed,w.revision,w.tick,w.next_id,w.unlocked,w.pet as i64,w.owner])?;
    tx.execute_batch("DELETE FROM depths_players; DELETE FROM depths_enemies; DELETE FROM depths_items; DELETE FROM depths_corpses;")?;
    {
        let mut s=tx.prepare("INSERT INTO depths_players VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)")?;
        for p in &w.players{s.execute(params![p.id,p.pos as i64,p.hp,p.hunger,p.food,p.key,p.blade,p.score,p.turns,p.seen])?;}
    }
    {
        let mut s=tx.prepare("INSERT INTO depths_enemies VALUES(?1,?2,?3)")?;
        for e in &w.enemies{s.execute(params![e.id as i64,e.pos as i64,e.hp])?;}
    }
    {
        let mut s=tx.prepare("INSERT INTO depths_items VALUES(?1,?2,?3)")?;
        for i in &w.items{s.execute(params![i.pos as i64,i.kind as i64,i.qty])?;}
    }
    {
        let mut s=tx.prepare("INSERT INTO depths_corpses VALUES(?1,?2,?3)")?;
        for c in &w.corpses{s.execute(params![c.id,c.pos as i64,c.tick])?;}
    }
    Ok(())
}

impl Store {
    pub fn open(path:&Path)->rusqlite::Result<Self>{Self::initialize(Connection::open(path)?)}
    fn initialize(mut conn:Connection)->rusqlite::Result<Self>{
        conn.busy_timeout(Duration::from_millis(900))?;
        let tx=conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let version:i64=tx.query_row("PRAGMA user_version",[],|r|r.get(0))?;
        let seed=match version{
            0=>{
                // Refuse to repurpose an existing score or Counter database.
                let tables:i64=tx.query_row("SELECT count(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",[],|r|r.get(0))?;
                if tables!=0{return Err(invalid())}
                tx.execute_batch(SCHEMA)?;
                let seed:i64=tx.query_row("SELECT random() & 9223372036854775807",[],|r|r.get(0))?;
                save(&tx,&World::new(seed))?;
                tx.execute_batch("PRAGMA user_version=1;")?;
                seed
            }
            1=>tx.query_row("SELECT seed FROM depths_world WHERE id=1",[],|r|r.get(0))?,
            _=>return Err(invalid()),
        };
        let map=Map::generate(seed);
        load(&tx,&map,seed)?;
        tx.commit()?;
        Ok(Self{conn,map,seed})
    }
    pub fn join(&mut self,now:i64)->rusqlite::Result<Option<View>>{
        let tx=self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut w=load(&tx,&self.map,self.seed)?;
        let dirty=w.purge(now);
        let player=w.join(now);
        if dirty||player.is_some(){save(&tx,&w)?;}
        tx.commit()?;
        Ok(player.map(|p|View{world:w,turn:Turn{player:p,message:"Find the key, then the eastern exit.",warning:None,end:None}}))
    }
    pub fn action(&mut self,id:i64,action:Action,now:i64)->rusqlite::Result<Option<View>>{
        let tx=self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut w=load(&tx,&self.map,self.seed)?;
        let dirty=w.purge(now);
        let Some(p)=w.player(id)else{
            if dirty{save(&tx,&w)?;}
            tx.commit()?;return Ok(None)
        };
        let revision=w.revision;
        let turn=w.act(id,action,now).ok_or_else(invalid)?;
        // Failed actions change only the lease. Do not rewrite all world rows
        // when someone holds a blocked movement key or tries an empty menu.
        if dirty||w.revision!=revision||turn.player.turns!=p.turns||turn.end.is_some(){save(&tx,&w)?;}
        else if now.saturating_sub(p.seen)>=5{
            tx.execute("UPDATE depths_players SET seen=?1 WHERE id=?2",params![now,id])?;
        }
        tx.commit()?;
        Ok(Some(View{world:w,turn}))
    }
    pub fn leave(&mut self,id:i64)->rusqlite::Result<()>{
        let tx=self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut w=load(&tx,&self.map,self.seed)?;
        if w.remove(id,false).is_some(){save(&tx,&w)?;}
        tx.commit()
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use super::super::map::{pos,Dir};
    use std::{sync::{Arc,Barrier},thread};

    fn memory()->Store{Store::initialize(Connection::open_in_memory().unwrap()).unwrap()}
    fn edit(s:&mut Store,f:impl FnOnce(&mut World)){
        let tx=s.conn.transaction_with_behavior(TransactionBehavior::Immediate).unwrap();
        let mut w=load(&tx,&s.map,s.seed).unwrap();f(&mut w);
        save(&tx,&w).unwrap();tx.commit().unwrap();
    }
    #[test]
    fn hunger_death_and_permadeath_drop_loot_for_another_player(){
        let mut s=memory();
        let a=s.join(100).unwrap().unwrap().turn.player;
        let b=s.join(100).unwrap().unwrap().turn.player;
        edit(&mut s,|w|{
            let p=w.players.iter_mut().find(|p|p.id==a.id).unwrap();
            p.hunger=0;p.hp=1;p.food=2;p.blade=true;
        });
        let v=s.action(a.id,Action::Wait,101).unwrap().unwrap();
        assert_eq!(v.turn.end,Some(End::Dead));
        assert!(v.world.player(a.id).is_none());
        assert!(v.world.corpses.iter().any(|c|c.id==a.id&&c.pos==a.pos));
        assert!(v.world.items.iter().any(|x|x.pos==a.pos&&x.kind==Kind::Blade));
        assert!(s.action(a.id,Action::Wait,102).unwrap().is_none());
        let moved=s.action(b.id,Action::Move(Dir::Left),102).unwrap().unwrap();
        assert_eq!(moved.turn.player.pos,a.pos);
        let picked=s.action(b.id,Action::Pick,102).unwrap().unwrap();
        assert!(picked.turn.player.blade);
        assert_eq!(picked.turn.player.food,5);
        assert!(!picked.world.items.iter().any(|x|x.pos==a.pos));
        let c=s.join(103).unwrap().unwrap().turn.player;
        assert!(c.id>b.id&&!c.blade&&c.hp==HP);
    }
    #[test]
    fn gate_and_key_shared_and_pet_changes_owner_then_releases_on_logout(){
        let mut s=memory();
        let a=s.join(100).unwrap().unwrap().turn.player;
        let b=s.join(100).unwrap().unwrap().turn.player;
        edit(&mut s,|w|{
            w.pet=pos(2,2);
            w.players[0].pos=pos(1,2);
            w.players[1].pos=pos(2,3);
        });
        let first=s.action(a.id,Action::Feed,101).unwrap().unwrap();
        assert_eq!(first.world.owner,Some(a.id));
        let second=s.action(b.id,Action::Feed,102).unwrap().unwrap();
        assert_eq!(second.world.owner,Some(b.id));
        assert_eq!(second.turn.player.food,2);
        s.leave(b.id).unwrap();
        edit(&mut s,|w|{
            w.players[0].pos=w.map.door-1;
            w.enemies.clear();
        });
        let locked=s.action(a.id,Action::Move(Dir::Right),103).unwrap().unwrap();
        assert!(!locked.world.unlocked&&locked.world.owner.is_none());
        edit(&mut s,|w|w.players[0].key=true);
        let open=s.action(a.id,Action::Move(Dir::Right),104).unwrap().unwrap();
        assert!(open.world.unlocked&&!open.turn.player.key);
        assert_eq!(open.turn.player.pos,open.world.map.door);
        let other=s.join(105).unwrap().unwrap();
        assert!(other.world.unlocked);
    }
    #[test]
    fn world_survives_reopen_and_stale_ids_expire(){
        let dir=std::env::temp_dir().join(format!("fail2play-depths-persist-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path=dir.join("world.db");
        let mut s=Store::open(&path).unwrap();
        let a=s.join(100).unwrap().unwrap().turn.player;
        let v=s.action(a.id,Action::Wait,101).unwrap().unwrap();
        let seed=v.world.seed;let tick=v.world.tick;
        drop(s);
        let mut s=Store::open(&path).unwrap();
        let b=s.join(132).unwrap().unwrap();
        assert_eq!((b.world.seed,b.world.tick),(seed,tick));
        assert!(b.world.player(a.id).is_none()&&b.world.corpses.is_empty());
        assert!(b.turn.player.id>a.id);
        assert!(b.world.items.iter().any(|i|i.pos==a.pos&&i.kind==Kind::Food));
        drop(s);std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn concurrent_moves_cannot_claim_the_same_cell(){
        let dir=std::env::temp_dir().join(format!("fail2play-depths-race-{}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let path=dir.join("world.db");
        let mut s=Store::open(&path).unwrap();
        let a=s.join(100).unwrap().unwrap().turn.player;
        let b=s.join(100).unwrap().unwrap().turn.player;
        edit(&mut s,|w|{w.players[0].pos=pos(1,1);w.players[1].pos=pos(3,1);});
        let barrier=Arc::new(Barrier::new(2));
        let handles=[(a.id,Dir::Right),(b.id,Dir::Left)].map(|(id,dir)|{
            let path=path.clone();let barrier=barrier.clone();
            thread::spawn(move||{
                let mut s=Store::open(&path).unwrap();barrier.wait();
                s.action(id,Action::Move(dir),101).unwrap().unwrap().turn
            })
        });
        let turns=handles.map(|h|h.join().unwrap());
        assert_eq!(turns.iter().filter(|t|t.player.pos==pos(2,1)).count(),1);
        let w=s.action(a.id,Action::Poll,102).unwrap().unwrap().world;
        assert!(w.valid());
        assert_eq!(w.players.iter().filter(|p|p.pos==pos(2,1)).count(),1);
        drop(s);std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn bounded_membership_and_wrong_database_rejected(){
        let mut s=memory();
        for _ in 0..MAX_PLAYERS{assert!(s.join(100).unwrap().is_some());}
        assert!(s.join(100).unwrap().is_none());
        assert!(s.join(131).unwrap().is_some());
        let conn=Connection::open_in_memory().unwrap();
        conn.execute("CREATE TABLE high_score(id INTEGER)",[]).unwrap();
        assert!(Store::initialize(conn).is_err());
    }
}
