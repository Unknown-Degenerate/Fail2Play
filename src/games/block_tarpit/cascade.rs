//! Quad-triggered recursive gravity. Bonds record original piece adjacency,
//! not colour or accidental contact between independently placed pieces.
use super::{Cell, HEIGHT, WIDTH};

pub type Grid = [[u8; WIDTH]; HEIGHT];
const N: u8 = 1;
const E: u8 = 2;
const S: u8 = 4;
const W: u8 = 8;
const DIRECTIONS: [(i32,i32,u8,u8);4] = [(0,-1,N,S),(1,0,E,W),(0,1,S,N),(-1,0,W,E)];
const CELLS: usize = WIDTH * HEIGHT;

pub fn place(board: &mut Grid, bonds: &mut Grid, cells: &[Cell], x: i32, y: i32, kind: u8) {
    for &(dx,dy) in cells {
        let (cx,cy) = ((x+dx) as usize,(y+dy) as usize);
        board[cy][cx] = kind;
        bonds[cy][cx] = DIRECTIONS.iter().filter(|&&(ox,oy,_,_)| cells.contains(&(dx+ox,dy+oy)))
            .fold(0,|mask,&(_,_,bit,_)|mask|bit);
    }
}

pub fn garbage_bonds(row: &[u8;WIDTH]) -> [u8;WIDTH] {
    std::array::from_fn(|x| {
        if row[x]==0 {0} else {
            (if x>0 && row[x-1]!=0 {W} else {0}) |
            (if x+1<WIDTH && row[x+1]!=0 {E} else {0})
        }
    })
}

fn full(board: &Grid) -> [bool;HEIGHT] {
    std::array::from_fn(|y|board[y].iter().all(|&v|v!=0))
}
fn erase(board: &mut Grid, bonds: &mut Grid, rows: &[bool;HEIGHT]) {
    for y in 0..HEIGHT {
        if rows[y] {
            board[y]=[0;WIDTH];
            bonds[y]=[0;WIDTH];
        } else {
            // Sever only original connections to cells actually deleted.
            for x in 0..WIDTH {
                if y>0 && rows[y-1] { bonds[y][x]&=!N; }
                if y+1<HEIGHT && rows[y+1] { bonds[y][x]&=!S; }
            }
        }
    }
}

// Assign rigid fragments from reciprocal surviving bonds, even if equal
// coloured blocks from another piece are touching.
fn fragments(board:&Grid,bonds:&Grid)->([[usize;WIDTH];HEIGHT],usize) {
    let mut labels=[[0usize;WIDTH];HEIGHT];
    let mut count=0;
    let mut stack=[(0usize,0usize);CELLS];
    for y in 0..HEIGHT { for x in 0..WIDTH {
        if board[y][x]==0 || labels[y][x]!=0 {continue;}
        count+=1;
        labels[y][x]=count;
        let mut len=1; stack[0]=(x,y);
        while len>0 {
            len-=1;
            let (cx,cy)=stack[len];
            for (dx,dy,bit,opposite) in DIRECTIONS {
                if bonds[cy][cx]&bit==0 {continue;}
                let (nx,ny)=(cx as i32+dx,cy as i32+dy);
                if nx<0||ny<0||nx>=WIDTH as i32||ny>=HEIGHT as i32 {continue;}
                let (nx,ny)=(nx as usize,ny as usize);
                if board[ny][nx]!=0 && bonds[ny][nx]&opposite!=0 && labels[ny][nx]==0 {
                    labels[ny][nx]=count;stack[len]=(nx,ny);len+=1;
                }
            }
        }
    }}
    (labels,count)
}

fn settle(board:&mut Grid,bonds:&mut Grid) {
    let (mut labels,count)=fragments(board,bonds);
    // Each successful iteration increases the summed row coordinates.
    // At most CELLS * (HEIGHT-1) such increments are possible.
    for _ in 0..=CELLS*(HEIGHT-1) {
        let mut can=[true;CELLS+1];can[0]=false;
        for &id in &labels[HEIGHT-1] {can[id]=false;}
        loop {
            let mut changed=false;
            for y in (0..HEIGHT-1).rev() { for x in 0..WIDTH {
                let (id,below)=(labels[y][x],labels[y+1][x]);
                if id!=0 && below!=0 && id!=below && can[id] && !can[below] {
                    can[id]=false;changed=true;
                }
            }}
            if !changed {break;}
        }
        if !can[1..=count].iter().any(|&v|v) {break;}
        for y in (0..HEIGHT-1).rev() { for x in 0..WIDTH {
            let id=labels[y][x];
            if can[id] {
                labels[y+1][x]=id;labels[y][x]=0;
                board[y+1][x]=board[y][x];board[y][x]=0;
                bonds[y+1][x]=bonds[y][x];bonds[y][x]=0;
            }
        }}
    }
}

/// Ordinary one-to-three row clears keep the existing row-shift gravity.
/// A direct quad (or more) enables fragment gravity for this lock, repeating
/// until no further complete rows remain. Total rows are returned once.
pub fn clear(board:&mut Grid,bonds:&mut Grid)->(u32,u32) {
    let mut rows=full(board);
    let initial=rows.iter().filter(|&&v|v).count() as u32;
    if initial==0 {return (0,0);}
    erase(board,bonds,&rows);
    if initial<4 {
        let mut dst=HEIGHT;
        for y in (0..HEIGHT).rev() {
            if !rows[y] {dst-=1;board[dst]=board[y];bonds[dst]=bonds[y];}
        }
        for y in 0..dst {board[y]=[0;WIDTH];bonds[y]=[0;WIDTH];}
        return (initial,0);
    }
    let mut total=initial;
    // Each pass deletes at least WIDTH cells, so at most HEIGHT passes.
    for _ in 0..HEIGHT {
        settle(board,bonds);
        rows=full(board);
        let n=rows.iter().filter(|&&v|v).count() as u32;
        if n==0 {break;}
        erase(board,bonds,&rows);total+=n;
    }
    (total,total-initial)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quad_triggers_extra_row_and_preserves_independent_fragments() {
        let mut b=[[0;WIDTH];HEIGHT];let mut links=b;
        for y in HEIGHT-4..HEIGHT {b[y]=[8;WIDTH];}
        // One independent cell in each column, deliberately staggered.
        for x in 0..WIDTH {b[HEIGHT-5-x%4][x]=1;}
        assert_eq!(clear(&mut b,&mut links),(5,1));
        assert!(b.iter().flatten().all(|&v|v==0));
    }
    #[test]
    fn triple_does_not_cascade() {
        let mut b=[[0;WIDTH];HEIGHT];let mut links=b;
        for y in HEIGHT-3..HEIGHT {b[y]=[8;WIDTH];}
        for x in 0..WIDTH {b[HEIGHT-4-x%4][x]=1;}
        assert_eq!(clear(&mut b,&mut links),(3,0));
        assert_eq!(b.iter().flatten().filter(|&&v|v!=0).count(),WIDTH);
    }
    #[test]
    fn bonded_piece_stays_rigid_and_touching_colour_does_not_fuse() {
        let mut b=[[0;WIDTH];HEIGHT];let mut links=b;
        place(&mut b,&mut links,&[(0,0),(1,0),(2,0),(3,0)],0,1,1);
        place(&mut b,&mut links,&[(0,0)],4,1,1);
        b[HEIGHT-1][0]=8;
        settle(&mut b,&mut links);
        assert_eq!(&b[HEIGHT-2][0..4],&[1,1,1,1]);
        assert_eq!(b[HEIGHT-1][4],1);
        assert_eq!(b[HEIGHT-2][4],0);
    }
    #[test]
    fn clears_sever_bonds_and_hidden_cells_fall() {
        let mut b=[[0;WIDTH];HEIGHT];let mut links=b;
        place(&mut b,&mut links,&[(0,0),(0,1),(0,2),(0,3)],0,1,1);
        for y in 2..6 {for x in 0..WIDTH {if b[y][x]==0 {b[y][x]=8;}}}
        assert_eq!(clear(&mut b,&mut links),(4,0));
        assert_eq!(b[HEIGHT-1][0],1);
        assert_eq!(links[HEIGHT-1][0],0);
    }
    #[test]
    fn garbage_segments_are_rigid_but_not_joined_across_hole() {
        let mut b=[[0;WIDTH];HEIGHT];let mut links=b;
        b[1]=[8;WIDTH];b[1][4]=0;links[1]=garbage_bonds(&b[1]);
        b[HEIGHT-1][0]=1;
        settle(&mut b,&mut links);
        assert_eq!(&b[HEIGHT-2][0..4],&[8;4]);
        assert_eq!(&b[HEIGHT-1][5..],&[8;WIDTH-5]);
    }
}
