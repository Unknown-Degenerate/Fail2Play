#include "bricks.h"
#include <assert.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

static void setup(struct bb_game *g,unsigned level){
    bb_init(g,17);g->level=(uint16_t)level;bb_load(g);
}
static void power(struct bb_game *g,enum bb_power p){
    g->drops[0]=(struct bb_drop){bb_paddle_col(g),BB_PADDLE_Y-0.1f,p,1};
    bb_tick(g);
}
static void safe_ball(struct bb_game *g){
    memset(g->balls,0,sizeof g->balls);
    g->balls[0]=(struct bb_ball){0.f,10.f,0.1f,-0.1f,1};
}
static void check_board(const struct bb_game *g){
    unsigned n=0;
    for(unsigned i=0;i<BB_COLS*BB_ROWS;++i)n+=g->bricks[i]!=0&&g->bricks[i]!=BB_STEEL;
    assert(n==g->remaining);
    assert(bb_count(g)<=BB_BALLS);
    for(unsigned i=0;i<BB_BALLS;++i)if(g->balls[i].active){
        assert(g->balls[i].x>=0.f&&g->balls[i].x<=59.f);
        assert(g->balls[i].y>=0.f&&g->balls[i].y<18.f);
    }
}
static float target(const struct bb_game *g,float offset){
    const struct bb_ball *fall=NULL,*first=NULL;
    for(unsigned i=0;i<BB_BALLS;++i)if(g->balls[i].active){
        const struct bb_ball *b=&g->balls[i];
        if(!first)first=b;
        if(b->vy>0.f&&(!fall||b->y>=fall->y))fall=b;
    }
    float x=30.f;
    if(fall){
        x=fall->x+fall->vx*fmaxf(0.f,(BB_PADDLE_Y-fall->y)/fall->vy);
        x=fmodf(x,118.f);if(x<0.f)x+=118.f;
        if(x>59.f)x=118.f-x;
        x+=offset;
    }else if(g->boss.active)x=g->boss.x;
    else if(first)x=first->x;
    return fminf(55.f,fmaxf(5.f,x));
}
static int legal_clear(unsigned level,unsigned max_seeds){
    for(uint32_t seed=1;seed<=max_seeds;++seed){
        struct bb_game g;bb_init(&g,seed);g.level=(uint16_t)level;bb_load(&g);
        uint32_t rng=seed;float aim=0.f;
        for(unsigned t=0;t<30000&&g.phase!=BB_LOST;++t){
            if(g.level>level)return 1;
            bb_launch(&g);
            rng=rng*1664525U+1013904223U;
            if(level==25)aim=t%120<60?(float)(rng%7)-3.f:0.f;
            else if(t%90==0||g.balls[0].vy<0.f)aim=(float)(rng%9)-4.f;
            float x=target(&g,aim);
            if(g.boss.active){
                for(unsigned j=0;j<6;++j){
                    struct bb_packet p=g.boss.packets[j];
                    if(p.active&&p.y>13.f&&fabsf(p.x-x)<6.f)
                        x=fminf(55.f,fmaxf(5.f,p.x+(x<p.x?-7.f:7.f)));
                }
                if(bb_open(&g.boss)&&fabsf(g.boss.x-g.paddle)<5.f){bb_laser(&g);bb_charge(&g);}
            }
            float d=x-g.paddle;
            if(fabsf(d)>1.5f)bb_move(&g,d>0?1:-1);else bb_stop(&g);
            bb_tick(&g);check_board(&g);
        }
    }
    return 0;
}
int main(void){
    struct bb_game g;
    unsigned char boards[24][72];
    for(unsigned stage=1;stage<=100;++stage){
        setup(&g,stage);check_board(&g);
        if(stage%25==0){
            assert(g.boss.active&&g.boss.hp==18+2*((stage-1)/25));
            assert(g.charges==2&&g.lasers==6);
        }else assert(!g.boss.active&&g.remaining>0);
        if(stage<=24){
            for(unsigned i=0;i<stage-1;++i)assert(memcmp(boards[i],g.bricks,72)!=0);
            memcpy(boards[stage-1],g.bricks,72);
        }
    }
    setup(&g,1);bb_move(&g,-1);
    for(unsigned i=0;i<10;++i)bb_tick(&g);
    assert(g.paddle==24.f);
    bb_apply(&g,(struct bb_actions){.glide=1,.direction=1});
    for(unsigned i=0;i<20;++i)bb_tick(&g);
    assert(g.paddle==54.f);bb_stop(&g);bb_tick(&g);assert(g.paddle==54.f);
    bb_launch(&g);bb_apply(&g,(struct bb_actions){.pause=1});
    struct bb_game previous=g;bb_tick(&g);assert(memcmp(&g,&previous,sizeof g)==0);
    setup(&g,1);bb_launch(&g);safe_ball(&g);
    for(unsigned i=0;i<8;++i){power(&g,BB_MULTI);power(&g,BB_LIFE);}
    assert(bb_count(&g)==6&&g.lives==5);
    power(&g,BB_WIDE);assert(g.wide==450);
    power(&g,BB_SLOW);assert(g.slow==300);
    for(unsigned i=0;i<20;++i){power(&g,BB_CHARGE);power(&g,BB_LASER);}
    assert(g.charges==6&&g.lasers==24);
    memset(g.balls,0,sizeof g.balls);bb_tick(&g);assert(g.lives==4&&g.phase==BB_SERVE);
    setup(&g,1);bb_launch(&g);safe_ball(&g);
    memset(g.bricks,0,sizeof g.bricks);g.bricks[5]=2;g.bricks[6]=BB_STEEL;g.remaining=1;g.lasers=4;
    bb_laser(&g);assert(g.bricks[5]==1&&g.score==12&&g.combo==1);
    bb_laser(&g);assert(g.lasers==3);g.laser_cooldown=0;
    bb_laser(&g);assert(g.bricks[5]==0&&g.score==66);bb_tick(&g);assert(g.level==2&&g.phase==BB_SERVE);
    setup(&g,25);bb_launch(&g);safe_ball(&g);
    bb_laser(&g);assert(g.boss.hp==18);
    g.boss.ticks=90;g.laser_cooldown=0;
    bb_laser(&g);assert(g.boss.hp==17);
    g.boss.invulnerable=0;g.boss.dx=0.f;
    bb_charge(&g);assert(g.charges==1);
    for(unsigned i=0;i<30;++i)bb_tick(&g);
    assert(g.boss.hp==14);
    g.boss.hp=1;g.boss.invulnerable=0;g.laser_cooldown=0;
    bb_laser(&g);bb_tick(&g);assert(g.level==26&&!g.boss.active);
    setup(&g,25);bb_launch(&g);g.boss.packets[0]=(struct bb_packet){g.paddle,15.9f,1};
    bb_tick(&g);assert(g.lives==2&&g.phase==BB_SERVE&&g.boss.hp==18);
    assert(legal_clear(1,12));assert(legal_clear(25,12));
    puts("Brute Force Bricks: 100 stage layouts, power caps, armor, steel, glide, shield, charge, laser, projectile collision and legal-input stage/boss victories passed");
}
