#include "tarpit_defense.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

static void rotation_and_hidden_rows(void) {
    struct bt_game g;
    for(unsigned kind=0;kind<BT_KINDS;++kind){
        bt_init(&g,13);
        bt_pose(&g.active,kind);
        struct bt_piece original=g.active;
        bt_rotate(&g,0);bt_rotate(&g,1);
        assert(g.active.x==original.x && g.active.y==original.y);
        for(unsigned i=0;i<4;++i){
            assert(g.active.cells[i].x==original.cells[i].x);
            assert(g.active.cells[i].y==original.cells[i].y);
        }
        while(bt_shift(&g,-1,0)){}
        bt_rotate(&g,0);assert(bt_fits(&g,&g.active));
    }
    bt_init(&g,7);bt_pose(&g.active,0);
    g.active.y=BT_VANISH-1;
    assert(bt_lock(&g)==0 && g.dead && g.placed==0);
    bt_init(&g,7);bt_pose(&g.active,3);
    assert(g.active.y==BT_VANISH-1);
    (void)bt_lock(&g);
    assert(g.placed==1 && g.board[BT_VANISH-1][4]!=0);
}
static void cascade_and_score(void){
    struct bt_game g;
    for(unsigned n=3;n<=4;++n){
        bt_init(&g,8);
        for(unsigned y=BT_HEIGHT-n;y<BT_HEIGHT;++y)memset(g.board[y],8,BT_WIDTH);
        for(unsigned x=0;x<BT_WIDTH;++x)g.board[BT_HEIGHT-n-1-x%4][x]=1;
        unsigned cleared=bt_clear(&g);
        assert(cleared==(n==4?5U:3U));
        assert(g.cascade_bonus==(n==4?1U:0U));
        assert(bt_score(&g)==100U*cleared+50U*cleared*(cleared-1));
    }
    bt_init(&g,8);g.rows=1999;
    memset(g.board[BT_HEIGHT-1],8,BT_WIDTH);
    assert(bt_clear(&g)==1 && g.rows==2000 && !g.dead);
    memset(g.board[BT_HEIGHT-1],8,BT_WIDTH);
    assert(bt_clear(&g)==1 && g.rows==2001 && !g.dead);
    g.versus=1;memset(g.board[BT_HEIGHT-1],8,BT_WIDTH);
    uint64_t before=bt_score(&g);assert(bt_clear(&g)==1 && bt_score(&g)==before+200);
}
static void garbage_cycle(void){
    struct bt_game g;bt_init(&g,17);g.versus=1;
    for(unsigned i=1;i<=12;++i){
        struct bt_attack a=bt_attacks(&g,4);
        assert(a.patterns==(i%4==0?1U:0U) && a.lines==(i%4==0?0U:3U) && !a.cascade);
        a=bt_attacks(&g,3);assert(a.lines==2 && !a.patterns && !a.cascade);
        a=bt_attacks(&g,5);assert(a.cascade==5 && !a.lines && !a.patterns);
    }
    for(unsigned seed=1;seed<=64;++seed){
        bt_init(&g,seed);
        bt_receive(&g,(struct bt_attack){0,0,5});
        unsigned occupied=0;
        for(unsigned y=0;y<BT_HEIGHT;++y)for(unsigned x=0;x<BT_WIDTH;++x)
            if(g.board[y][x]){++occupied;break;}
        assert(occupied==5 && g.last_formation<9);
        int previous=g.last_formation;
        bt_receive(&g,(struct bt_attack){0,1,0});
        assert(g.last_formation!=previous);
    }
    bt_init(&g,17);g.board[0][0]=1;
    bt_receive(&g,(struct bt_attack){1,0,0});assert(g.dead && g.board[0][0]==1);
}
static void waves(void){
    struct bt_game g;struct bt_defense d;
    bt_init(&g,17);bt_defense_init(&d,17);
    uint64_t now=0;
    // Ten minutes of human-paced play does not trigger defense.
    for(now=0;now<=60000;now+=250){
        g.placed=now/1000;g.rows=now/4000;
        assert(bt_defense_observe(&d,&g,now)==0);
    }
    uint64_t last_placed=g.placed,last_rows=g.rows,start=now;
    for(unsigned tier=1;tier<=6;++tier){
        assert(!d.tier);
        uint64_t ready_after=tier==1?start:start+BT_COOLDOWN_MS;
        for(;now<start+50000 && !d.tier;now+=250){
            g.placed=last_placed+(now-start)/250;
            g.rows=last_rows+(now-start)/1000;
            int started=bt_defense_observe(&d,&g,now);
            if(started){assert(now>=ready_after);break;}
        }
        assert(d.tier==tier && bt_defense_paused(&d,now));
        assert(bt_defense_step(&d,&g,now+BT_INTRO_MS-1)==0 && !g.versus);
        now+=BT_INTRO_MS;
        assert(!bt_defense_observe(&d,&g,now));
        (void)bt_defense_step(&d,&g,now);assert(g.versus);
        uint64_t before=d.opponent.placed;
        now=d.next;
        assert(!bt_defense_observe(&d,&g,now));
        assert(bt_defense_step(&d,&g,now) && d.opponent.placed==before+1);
        d.opponent.dead=1;assert(!bt_defense_observe(&d,&g,now+1));assert(bt_defense_step(&d,&g,now+1) && !d.tier && !g.versus);
        ++now;
        start=now;last_placed=g.placed;last_rows=g.rows;
    }
    assert(d.survived==5 && d.master_sent);
    for(unsigned i=0;i<200;++i){
        now+=250;g.placed+=1;g.rows+=i%4==0;
        assert(!bt_defense_observe(&d,&g,now));
    }
}
int main(void){
    rotation_and_hidden_rows();cascade_and_score();garbage_cycle();waves();
    puts("Block Tarpit: rotations, vanish zone, recursive cascades, score, garbage cycles and six defensive waves passed");
    return 0;
}
