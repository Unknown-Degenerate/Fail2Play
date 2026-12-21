// Appended to the unmodified Rust game core by gen_tarpit_reference.py.
fn emit(g:&Game,seed:u64,key:char,arg:u32,cleared:u32,a:Attack) {
    let mut hash=14695981039346656037u64;
    for b in g.board.iter().flatten().chain(g.bonds.iter().flatten()) {
        hash=(hash^u64::from(*b)).wrapping_mul(1099511628211);
    }
    for &(x,y) in &g.active.cells {
        for p in [x,y] {hash=(hash^p as u64).wrapping_mul(1099511628211);}
    }
    for count in g.drawn {hash=(hash^count).wrapping_mul(1099511628211);}
    println!("{seed} {key} {arg} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}",
        g.active.x,g.active.y,g.active.kind,g.next_kind,g.state,g.garbage_state,g.rows,g.placed,
        g.versus_rows,g.versus_placed,g.multi_clear_bonus,g.score(),g.cascade_bonus,
        i32::from(g.versus),i32::from(g.dead),g.last_formation.map(|x|x as i32).unwrap_or(-1),
        cleared,a.lines,a.patterns,a.cascades);
    println!("{hash}");
}
fn execute(g:&mut Game,key:char,arg:u32,rng:&mut u64)->(u32,Attack) {
    let mut cleared=0;let mut attack=Attack::default();
    match key {
        'a'=>{g.shift(-1,0);},'d'=>{g.shift(1,0);},'w'=>g.rotate(),'z'=>g.rotate_ccw(),
        's'=>cleared=g.step(),'x'=>cleared=g.drop_piece(),
        'v'=>g.versus=arg!=0,
        'g'=>g.insert_garbage_mask(arg as u16),
        'l'=>g.add_garbage(Attack{lines:arg,..Attack::default()}),
        'p'=>g.add_garbage(Attack{patterns:arg,..Attack::default()}),
        'c'=>g.add_garbage(Attack::cascade(arg as u8)),
        'b'=>{
            cleared=if arg==6 {
                let keys=bot::three_ply_keys(g,bot::Goal::Victory);
                keys.into_iter().map(|k|bot::apply_key(g,k)).sum()
            } else { defense::place_for_tier_legacy(g,arg as u8,rng) };
        },
        'f'=>{
            g.board=[[0;WIDTH];HEIGHT];g.bonds=g.board;
            let n=arg as usize;
            for y in HEIGHT-n..HEIGHT {g.board[y]=[8;WIDTH];}
            for x in 0..WIDTH {g.board[HEIGHT-n-1-x%4][x]=1;}
            cleared=g.clear_rows();
        },
        't'=>attack=g.attacks(arg),
        _=>panic!("unknown action {key}"),
    }
    (cleared,attack)
}
fn main() {
    // Bot placements exercise actual clears, rotations, preview and draw RNG.
    for tier in 1..=6 {
        for seed in [7u64,17,103,9973] {
            let mut g=Game::new(seed);let mut rng=seed;
            emit(&g,seed,'I',0,0,Attack::default());
            for i in 0..160 {
                let (n,a)=execute(&mut g,'b',tier,&mut rng);emit(&g,seed,'b',tier,n,a);
                if g.dead{break;}
                if i%17==0 {
                    let (n,a)=execute(&mut g,'t',4,&mut rng);emit(&g,seed,'t',4,n,a);
                }
            }
        }
    }
    for seed in 1u64..=128 {
        let mut g=Game::new(seed);let mut rng=seed;let mut inputs=seed;
        emit(&g,seed,'I',0,0,Attack::default());
        for _ in 0..800 {
            inputs^=inputs<<13;inputs^=inputs>>7;inputs^=inputs<<17;
            let key=['a','d','w','z','s','x','s','s'][(inputs%8) as usize];
            let (n,a)=execute(&mut g,key,0,&mut rng);emit(&g,seed,key,0,n,a);
            if g.dead{break;}
        }
    }
    for seed in 1u64..=64 {
        let mut g=Game::new(seed);let mut rng=seed;
        emit(&g,seed,'I',0,0,Attack::default());
        for (k,arg) in [('v',1),('f',3),('f',4),('t',4),('t',4),('t',3),('t',4),('t',4),('t',5),('t',20),('l',1),('p',1),('c',5),('p',1),('g',341)] {
            let (n,a)=execute(&mut g,k,arg,&mut rng);emit(&g,seed,k,arg,n,a);
        }
    }
}
