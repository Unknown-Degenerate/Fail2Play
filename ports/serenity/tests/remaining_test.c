#include "invaders.h"
#include "rogue.h"
#include "depths.h"
#include <assert.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>

static int radius(struct iv_enemy e){return e.kind==IV_MOTHER?2:e.kind==IV_COMMAND?3:0;}
static int clamp(int x,int lo,int hi){return x<lo?lo:x>hi?hi:x;}
static int risk(const struct iv_game *g,int x){
    int r=0;for(unsigned i=0;i<g->nh;++i){struct iv_shot s=g->hostile[i];
        if(abs(s.x-x)<=(s.payload==IV_BLAST?1:0)&&s.y>=IV_Y-5)r+=10+(s.y-IV_Y+5)*15;}
    return r;
}
static struct iv_action bot(const struct iv_game *g){
    int base=clamp(8-(g->wave-1)/4,4,8);
    unsigned initial=g->initial?g->initial:1,n=g->ne?g->ne:1;if(n>initial)n=initial;
    unsigned interval=initial<=1?(unsigned)base:2+(unsigned)(base-2)*(n-1)/(initial-1);
    int min=IV_W-1,max=0;
    for(unsigned i=0;i<g->ne;++i){struct iv_enemy e=g->enemies[i];
        if(e.x-radius(e)<min)min=e.x-radius(e);
        if(e.x+radius(e)>max)max=e.x+radius(e);}
    int target=g->x,best_cost=1000,best_boss=1;
    for(unsigned i=0;i<g->ne;++i){
        struct iv_enemy e=g->enemies[i];uint64_t steps=(g->move_clock+(unsigned)clamp(IV_Y-e.y-2,0,IV_H))/interval;
        int dx=0,dir=g->dir;
        for(uint64_t j=0;j<steps;++j){if(min+dx+dir<0||max+dx+dir>=IV_W)dir=-dir;else dx+=dir;}
        int x=clamp(g->x,e.x+dx-radius(e),e.x+dx+radius(e)),cost=abs(g->x-x)*3-e.y,b=radius(e)?0:1;
        if(cost<best_cost||(cost==best_cost&&b<best_boss)){target=x;best_cost=cost;best_boss=b;}
    }
    if(g->courier.active&&!g->courier.dive&&iv_health(g)<38)
        target=clamp(g->courier.x+g->courier.dir*((IV_Y-g->courier.y)/2),0,IV_W-1);
    int direction=0;best_cost=100000;
    for(int d=-1;d<=1;++d){int x=g->x+d;if(x<0||x>=IV_W)continue;
        int cost=risk(g,x)*10+abs(target-x)*3+abs(d);if(cost<best_cost){best_cost=cost;direction=d;}}
    return (struct iv_action){direction,iv_ready(g),g->pulses>0&&risk(g,g->x+direction)>0&&!g->invulnerable};
}
static void test_invaders(void){
    struct iv_game g;iv_init(&g,1);unsigned mothers=0,commands=0;
    for(int w=1;w<=IV_WAVES;++w){
        g.wave=w;iv_setup(&g);assert(g.ne>0&&g.ne<=IV_ENEMIES);
        for(unsigned i=0;i<g.ne;++i){
            struct iv_enemy e=g.enemies[i];assert(e.x-radius(e)>=0&&e.x+radius(e)<IV_W&&e.y<IV_Y);
            mothers+=e.kind==IV_MOTHER;commands+=e.kind==IV_COMMAND;
            for(unsigned j=0;j<i;++j)assert(e.x!=g.enemies[j].x||e.y!=g.enemies[j].y);
        }
        assert((iv_boss(&g)!=NULL)==(w%5==0));
    }assert(mothers==3&&commands==3);
    iv_init(&g,1);iv_step(&g,(struct iv_action){0,1,0});assert(g.fired==1);
    ++g.wave;iv_setup(&g);assert(!iv_ready(&g));
    for(unsigned i=0;i<5;++i){iv_step(&g,(struct iv_action){0,1,0});assert(g.fired==1);}
    iv_step(&g,(struct iv_action){0,1,0});assert(g.fired==2);
    iv_init(&g,5);g.hostile[g.nh++]=(struct iv_shot){7,IV_Y-4,IV_BLAST};iv_step(&g,(struct iv_action){0});
    assert(g.shields[IV_Y-4][7]==0&&g.shields[IV_Y-4][6]==2&&g.shields[IV_Y-4][8]==2);
    iv_init(&g,1);g.ne=1;g.enemies[0]=(struct iv_enemy){10,5,2,IV_GUARD};
    g.friendly[g.nf++]=(struct iv_shot){10,5,IV_BOLT};iv_step(&g,(struct iv_action){0});assert(g.enemies[0].hp==1&&g.score==0);
    g.friendly[g.nf++]=(struct iv_shot){10,5,IV_BOLT};iv_step(&g,(struct iv_action){0});assert(g.wave==2&&g.score==300);
    iv_init(&g,1);g.invulnerable=0;g.tick=1;g.hostile[g.nh++]=(struct iv_shot){g.x,IV_Y-1,IV_BOLT};
    iv_step(&g,(struct iv_action){0,0,1});assert(g.lives==3&&g.pulses==0);
    g.tick=3;g.hostile[g.nh++]=(struct iv_shot){g.x,IV_Y-1,IV_BOLT};iv_step(&g,(struct iv_action){0});assert(g.lives==2);
    for(uint64_t seed=1;seed<=8;++seed){
        iv_init(&g,seed);
        for(unsigned t=0;t<18000&&g.phase==IV_PLAYING;++t){
            iv_step(&g,bot(&g));assert(g.nf<=2&&g.nh<=IV_SHOTS&&g.ne<=IV_ENEMIES&&g.x>=0&&g.x<IV_W);
        }
        assert(g.phase!=IV_PLAYING&&g.cleared>=1);
        // The original Rust model's ignored balance test loses for seed 1
        // at wave 21 with score 92925. Do not silently rebalance the port.
        if(seed==1){
            fprintf(stdout,"Invaders seed 1: wave %d, score %llu, phase %d\n",g.wave,(unsigned long long)g.score,g.phase);
            assert(g.wave==21&&g.phase==IV_LOST&&g.score==92925);
        }
    }
    puts("Port Invaders: 30 waves, six bosses, shields, rate limit, pulse and eight bounded legal-input runs (seed 1 matches Rust baseline) passed");
}
static void check_rogue_floor(const struct ra_game *g){
    const struct ra_floor *f=&g->floor;int queue[RA_CELLS];unsigned head=0,tail=0;unsigned char seen[RA_CELLS]={0},used[RA_CELLS]={0};
    queue[tail++]=f->entry;seen[f->entry]=1;
    const int dx[]={-1,1,0,0},dy[]={0,0,-1,1};
    while(head<tail){
        int p=queue[head++];for(unsigned i=0;i<4;++i){
            int x=p%RA_W+dx[i],y=p/RA_W+dy[i],q=y*RA_W+x;
            if(x>=0&&x<RA_W&&y>=0&&y<RA_H&&f->tiles[q]&&!seen[q]){seen[q]=1;queue[tail++]=q;}
        }
    }
    for(int p=0;p<RA_CELLS;++p){
        assert(seen[p]==f->tiles[p]);
        if(p%RA_W==0||p%RA_W==RA_W-1||p/RA_W==0||p/RA_W==RA_H-1)assert(!f->tiles[p]);
    }
    assert(seen[f->exit]&&abs(f->entry%RA_W-f->exit%RA_W)+abs(f->entry/RA_W-f->exit/RA_W)>=13);
    used[f->entry]=used[f->exit]=used[f->altar]=1;
    for(unsigned i=0;i<f->ni;++i){int p=f->items[i].pos;assert(!used[p]&&seen[p]);used[p]=1;}
    for(unsigned i=0;i<f->ne;++i){int p=f->enemies[i].pos;assert(!used[p]&&seen[p]);used[p]=1;}
    assert(ra_boss(g)==(g->sector==ra_levels(g->depth)));
}
static void test_rogue(void){
    struct ra_game g;
    for(uint64_t seed=1;seed<=64;++seed){
        ra_init(&g,seed);
        for(int depth=1;depth<=5;++depth)for(int sector=1;sector<=ra_levels(depth);++sector){
            assert(g.depth==depth&&g.sector==sector);check_rogue_floor(&g);g.player=g.floor.exit;
            if(ra_boss(&g)){assert(ra_command(&g,'>')&&g.depth==depth&&g.sector==sector);--g.floor.ne;}
            assert(ra_command(&g,'>'));
        }
        assert(g.status==RA_CLEARED&&g.cleared_sectors==13&&ra_score(&g)==955);
    }
    ra_init(&g,9);g.floor.ne=0;g.ni=3;g.inventory[0]=RA_MAUL;g.inventory[1]=RA_PLATE;g.inventory[2]=RA_CORPSE;
    assert(ra_command(&g,'i')&&g.turns==0);assert(ra_command(&g,'1')&&g.weapon==RA_MAUL&&g.inventory[0]==RA_KNIFE);
    ra_command(&g,'i');ra_command(&g,'2');assert(g.armor==RA_PLATE);
    g.player=g.floor.altar;ra_command(&g,'v');ra_command(&g,'2');assert(g.temper==1&&g.sacrifices==1&&g.floor.altar_uses==1);
    ra_init(&g,4);g.floor.ne=0;g.floor.ni=1;g.floor.items[0]=(struct ra_ground){g.player,RA_COIN};
    ra_command(&g,'.');assert(ra_score(&g)==10);
    g.hp=1;g.food=0;g.turns=4;ra_command(&g,'.');assert(g.status==RA_DEAD);
    ra_init(&g,20);g.floor.ne=1;int p=g.player;g.floor.enemies[0]=(struct ra_enemy){p+1,20,4,p,RA_WARDEN};
    g.player=p+RA_W;int hp=g.hp;ra_command(&g,'.');assert(g.hp==hp&&g.floor.enemies[0].marked==-1);
    g.floor.enemies[0].marked=g.player;ra_command(&g,'.');assert(g.hp<hp);
    puts("Rogue Access: 832 connected sectors, Wardens, progression, inventory, blessings, hunger and marked strikes passed");
}
static unsigned char dp_dir(int p,int q){
    if(q==p-DP_W)return 'w';
    if(q==p+DP_W)return 's';
    return q==p-1?'a':'d';
}
static void test_depths(void){
    for(uint64_t seed=0;seed<128;++seed){
        struct dp_game g;dp_init(&g,seed);
        assert(g.food==3&&g.ne==6&&dp_toward(&g,g.pos,g.key_pos,0)>=0&&dp_toward(&g,g.pos,g.exit,0)<0);
        for(unsigned i=0;i<12;++i)dp_command(&g,'.');
        uint64_t turns=g.tick;for(unsigned i=0;i<6;++i)dp_command(&g,'w');assert(g.tick==turns);
        int targets[]={3*DP_W+2,2*DP_W+4,g.blade_pos,g.key_pos,g.door-1,g.exit};
        unsigned stage=0;
        for(unsigned t=0;t<350&&g.end==DP_PLAYING;++t){
            unsigned char action;
            if((g.hunger<=12||g.hp<=8)&&g.food>0)action='e';
            else if(g.pos==targets[stage])action=stage==1?'f':stage==4?'d':stage==5?'>':'g';
            else {int q=dp_toward(&g,g.pos,targets[stage],0);assert(q>=0);action=dp_dir(g.pos,q);}
            dp_command(&g,action);
            if(stage==0&&action=='g')stage=1;
            else if(stage==1&&g.owner)stage=2;
            else if(stage==2&&g.blade)stage=3;
            else if(stage==3&&g.key)stage=4;
            else if(stage==4&&g.unlocked)stage=5;
            assert(g.ne<=6&&g.ni<=DP_ITEMS&&g.food>=0&&g.food<=8);
        }
        if(g.end!=DP_ESCAPED)fprintf(stderr,"Depths seed %llu stage %u HP %d\n",(unsigned long long)seed,stage,g.hp);
        assert(g.end==DP_ESCAPED);
    }
    puts("The Depths: 128 connected seed expeditions with real combat, feeding, inventory, hunger, key/gate and exit passed");
}
int main(void){test_invaders();test_rogue();test_depths();return 0;}
