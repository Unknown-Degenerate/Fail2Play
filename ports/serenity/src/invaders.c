// Native C translation of Fail2Play Port Invaders, bounded arrays.
#include "invaders.h"
#include <stdlib.h>
#include <string.h>
static int sign(int n){return (n>0)-(n<0);}
static int clamp(int n,int lo,int hi){return n<lo?lo:n>hi?hi:n;}
static int radius(struct iv_enemy e){return e.kind==IV_MOTHER?2:e.kind==IV_COMMAND?3:0;}
static int boss(struct iv_enemy e){return e.kind==IV_MOTHER||e.kind==IV_COMMAND;}
static int occupies(struct iv_enemy e,int x,int y){return e.y==y&&abs(x-e.x)<=radius(e);}
static uint64_t rnd(struct iv_game *g){g->seed^=g->seed<<13;g->seed^=g->seed>>7;g->seed^=g->seed<<17;return g->seed;}
static int inside(int x,int y){return x>=0&&x<IV_W&&y>=0&&y<IV_H;}
static void bunker(struct iv_game *g,int c){
    for(int x=c-2;x<=c+2;++x)g->shields[IV_Y-4][x]=3;
    g->shields[IV_Y-3][c-2]=g->shields[IV_Y-3][c+2]=2;
}
static unsigned bunker_hp(const struct iv_game *g,int c){
    unsigned hp=0;for(int x=c-2;x<=c+2;++x)hp+=g->shields[IV_Y-4][x]+g->shields[IV_Y-3][x];return hp;
}
static void repair(struct iv_game *g,unsigned points){
    int c=7;for(int x=19;x<=31;x+=12)if(bunker_hp(g,x)<bunker_hp(g,c))c=x;
    for(unsigned hp=0;hp<3;++hp){
        for(int x=c-2;x<=c+2;++x)if(g->shields[IV_Y-4][x]==hp&&points){++g->shields[IV_Y-4][x];--points;}
        for(int x=c-2;x<=c+2;x+=4)if(hp<2&&g->shields[IV_Y-3][x]==hp&&points){++g->shields[IV_Y-3][x];--points;}
    }g->event=IV_REPAIR;
}
void iv_setup(struct iv_game *g){
    g->ne=g->nf=g->nh=0;g->courier.active=0;g->wave_tick=g->move_clock=0;
    g->dir=g->wave%2?1:-1;g->pulses=g->wave%5==0?2:1;g->invulnerable=8;
    if(g->wave%5==0){
        enum iv_kind k=g->wave%10==0?IV_COMMAND:IV_MOTHER;
        g->enemies[g->ne++]=(struct iv_enemy){IV_W/2,1,8+g->wave/5*2,k};
        const int xs[]={6,12,26,32};
        for(int i=0;i<4;++i){
            k=g->wave>=20&&i%2?IV_TRACKER:g->wave>=10&&i%2==0?IV_BOMBER:IV_GUARD;
            g->enemies[g->ne++]=(struct iv_enemy){xs[i],3+i%2,k==IV_GUARD?2:1,k};
        }
    }else{
        int rows=g->wave<4?2:g->wave<10?3:4,cols=g->wave<7?5:6;
        for(int r=0;r<rows;++r)for(int c=0;c<cols;++c){
            int v=(g->wave+r*3+c*5)%6;if(g->wave>2&&v==0&&r>0)continue;
            enum iv_kind k=g->wave>=9&&v==5?IV_TRACKER:g->wave>=7&&v==4?IV_VEIL:
                g->wave>=3&&v==3?IV_BOMBER:g->wave>=6&&v==1?IV_RELAY:g->wave>=4&&v==2?IV_GUARD:IV_SCOUT;
            g->enemies[g->ne++]=(struct iv_enemy){7+c*4+(r%2?2:0),1+r*2,k==IV_GUARD?2:1,k};
        }
    }g->initial=g->ne;
}
void iv_init(struct iv_game *g,uint64_t seed){
    memset(g,0,sizeof *g);g->x=IV_W/2;g->lives=3;g->wave=1;g->seed=seed?seed:1;
    for(int x=7;x<=31;x+=12)bunker(g,x);
    iv_setup(g);
}
const char *iv_chapter(const struct iv_game *g){return g->wave<=10?"PERIMETER":g->wave<=20?"RELAY BELT":"CORE NETWORK";}
const struct iv_enemy *iv_boss(const struct iv_game *g){
    for(unsigned i=0;i<g->ne;++i)if(boss(g->enemies[i]))return &g->enemies[i];
    return NULL;
}
const char *iv_boss_title(const struct iv_game *g){
    const struct iv_enemy *b=iv_boss(g);if(!b)return "";
    if(b->kind==IV_MOTHER)return g->wave==5?"MOTHERSHIP I":g->wave==15?"MOTHERSHIP II":"MOTHERSHIP III";
    return g->wave==10?"COMMAND & CONTROL I":g->wave==20?"COMMAND & CONTROL II":"COMMAND & CONTROL III";
}
unsigned iv_health(const struct iv_game *g){unsigned n=0;for(int y=0;y<IV_H;++y)for(int x=0;x<IV_W;++x)n+=g->shields[y][x];return n;}
int iv_ready(const struct iv_game *g){return !g->cooldown&&g->nf<2;}
static int strike(struct iv_game *g,int x,int y){
    if(!inside(x,y)||!g->shields[y][x])return 0;
    --g->shields[y][x];return 1;
}
static void remove_shot(struct iv_shot *s,unsigned *n,unsigned i){
    --*n;memmove(s+i,s+i+1,(*n-i)*sizeof *s);
}
static void absorb(struct iv_game *g){
    for(unsigned i=0;i<g->nh;){
        struct iv_shot s=g->hostile[i];
        if(!strike(g,s.x,s.y)){++i;continue;}
        if(s.payload==IV_BLAST){
            strike(g,s.x,s.y);strike(g,s.x,s.y);strike(g,s.x-1,s.y);strike(g,s.x+1,s.y);
            strike(g,s.x,s.y-1);strike(g,s.x,s.y+1);
        }remove_shot(g->hostile,&g->nh,i);
    }
}
static unsigned interval(const struct iv_game *g){
    unsigned base=(unsigned)clamp(8-(g->wave-1)/4,4,8);
    unsigned initial=g->initial?g->initial:1,n=g->ne?g->ne:1;if(n>initial)n=initial;
    return initial<=1?base:2+(base-2)*(n-1)/(initial-1);
}
static void hurt(struct iv_game *g){
    if(!g->invulnerable){--g->lives;g->event=IV_HIT;g->invulnerable=15;if(!g->lives)g->phase=IV_LOST;}
}
static void hits(struct iv_game *g){
    static const unsigned reward[]={50,100,150,125,175,200,1000,1500};
    for(unsigned i=0;i<g->nf;){
        struct iv_shot s=g->friendly[i];
        if(strike(g,s.x,s.y)){remove_shot(g->friendly,&g->nf,i);continue;}
        if(g->courier.active&&g->courier.x==s.x&&g->courier.y==s.y){
            remove_shot(g->friendly,&g->nf,i);g->courier.active=0;g->score+=175;repair(g,12);continue;
        }
        unsigned j=0;while(j<g->ne&&!occupies(g->enemies[j],s.x,s.y))++j;
        if(j==g->ne){++i;continue;}
        remove_shot(g->friendly,&g->nf,i);
        if(--g->enemies[j].hp==0){
            struct iv_enemy e=g->enemies[j];--g->ne;memmove(g->enemies+j,g->enemies+j+1,(g->ne-j)*sizeof e);
            g->score+=reward[e.kind];
            if(boss(e)){repair(g,19);if(e.kind==IV_COMMAND&&g->lives<3)++g->lives;g->event=IV_BOSS;}
        }
    }
}
static void fire_enemies(struct iv_game *g){
    if(!g->ne||g->nh>=IV_SHOTS)return;
    uint64_t entropy=rnd(g);const struct iv_enemy *b=iv_boss(g);struct iv_enemy e;
    if(b&&entropy%2==0)e=*b;
    else{
        unsigned j=0;
        if(entropy%3==0)j=(unsigned)(entropy%g->ne);
        else for(unsigned i=1;i<g->ne;++i)if(abs(g->enemies[i].x-g->x)<abs(g->enemies[j].x-g->x))j=i;
        int x=g->enemies[j].x;e=g->enemies[j];
        for(unsigned i=0;i<g->ne;++i)if(occupies(g->enemies[i],x,g->enemies[i].y)&&g->enemies[i].y>=e.y)e=g->enemies[i];
    }
    int offsets[3]={0,0,0};enum iv_payload payloads[3]={IV_BOLT,IV_BOLT,IV_BOLT};unsigned n=1;
    switch(e.kind){
        case IV_MOTHER:n=3;offsets[0]=-2;offsets[2]=2;if(g->wave>=15)payloads[1]=IV_BLAST;break;
        case IV_COMMAND:n=3;offsets[0]=-3;offsets[2]=3;payloads[1]=IV_BLAST;if(g->wave>=20)payloads[0]=payloads[2]=IV_HOMING;break;
        case IV_RELAY:n=2;offsets[0]=-1;offsets[1]=1;break;
        case IV_BOMBER:payloads[0]=IV_BLAST;break;
        case IV_TRACKER:payloads[0]=IV_HOMING;break;
        default:break;
    }
    for(unsigned i=0;i<n&&g->nh<IV_SHOTS;++i){
        int x=e.x+offsets[i];if(x>=0&&x<IV_W)g->hostile[g->nh++]=(struct iv_shot){x,e.y+1,payloads[i]};
    }
}
static void courier(struct iv_game *g){
    struct iv_courier *c=&g->courier;
    if(!c->active&&g->wave_tick%80==60){
        int dir=rnd(g)%2==0?1:-1;*c=(struct iv_courier){1,dir>0?0:IV_W-1,0,dir,
            g->wave>=11&&(g->wave_tick/80+(unsigned)g->wave)%3==0,0};
    }
    if(!c->active||g->tick%2)return;
    ++c->age;
    if(c->dive&&c->age>=6){
        c->x+=sign(g->x-c->x);++c->y;
        if(c->y>=IV_Y-1){if(abs(c->x-g->x)<=1)hurt(g);c->active=0;return;}
        if(inside(c->x,c->y))g->shields[c->y][c->x]=0;
    }else c->x+=c->dir;
    c->active=c->x>=0&&c->x<IV_W;
}
void iv_step(struct iv_game *g,struct iv_action a){
    if(g->phase!=IV_PLAYING)return;
    g->event=IV_NONE;++g->tick;++g->wave_tick;if(g->cooldown)--g->cooldown;if(g->invulnerable)--g->invulnerable;
    int x=clamp(g->x+clamp(a.direction,-1,1),0,IV_W-1);if(x!=g->x){++g->moves;g->x=x;}
    if(a.pulse&&g->pulses){
        --g->pulses;for(unsigned i=0;i<g->nh;)if(abs(g->hostile[i].x-g->x)<=4)remove_shot(g->hostile,&g->nh,i);else ++i;
        g->event=IV_PULSE;
    }
    if(a.fire&&iv_ready(g)){g->friendly[g->nf++]=(struct iv_shot){g->x,IV_Y-1,IV_BOLT};++g->fired;g->cooldown=6;}
    hits(g);
    for(unsigned i=0;i<g->nf;)if(--g->friendly[i].y<0)remove_shot(g->friendly,&g->nf,i);else ++i;
    hits(g);
    ++g->move_clock;
    if(g->ne&&g->move_clock>=interval(g)){
        g->move_clock=0;int edge=0;
        for(unsigned i=0;i<g->ne;++i){struct iv_enemy e=g->enemies[i];if(e.x+g->dir-radius(e)<0||e.x+g->dir+radius(e)>=IV_W)edge=1;}
        if(edge){g->dir=-g->dir;for(unsigned i=0;i<g->ne;++i)++g->enemies[i].y;}
        else for(unsigned i=0;i<g->ne;++i)g->enemies[i].x+=g->dir;
        for(unsigned i=0;i<g->ne;++i){
            struct iv_enemy e=g->enemies[i];if(e.y>=0&&e.y<IV_H)for(int j=e.x-radius(e);j<=e.x+radius(e);++j)g->shields[e.y][j]=0;
        }hits(g);
    }
    courier(g);hits(g);if(g->phase==IV_LOST)return;
    absorb(g);
    if(g->tick%2==0)for(unsigned i=0;i<g->nh;++i){
        struct iv_shot *s=&g->hostile[i];if(s->payload==IV_HOMING&&g->tick%6==0&&s->y<IV_Y-3)s->x+=sign(g->x-s->x);++s->y;
    }
    absorb(g);int collision=0;
    for(unsigned i=0;i<g->nh;){
        struct iv_shot s=g->hostile[i];
        if(s.y>=IV_Y){if(abs(s.x-g->x)<=(s.payload==IV_BLAST?1:0))collision=1;remove_shot(g->hostile,&g->nh,i);}else ++i;
    }
    if(collision)hurt(g);
    if(g->phase==IV_LOST)return;
    int breach=0,top=IV_H;
    for(unsigned i=0;i<g->ne;++i){int y=g->enemies[i].y;if(y>=IV_Y-1)breach=1;if(y<top)top=y;}
    if(breach){
        --g->lives;g->event=IV_BREACH;if(!g->lives){g->phase=IV_LOST;return;}
        for(unsigned i=0;i<g->ne;++i)g->enemies[i].y-=top-1;
        g->nh=g->nf=0;g->invulnerable=15;
    }
    if(g->wave_tick%(unsigned)clamp(20-g->wave/2,9,20)==0){fire_enemies(g);absorb(g);}
    if(!g->ne){++g->cleared;g->score+=200U*(unsigned)g->wave;g->event=IV_WAVE;
        if(g->cleared==IV_WAVES)g->phase=IV_WON;else{++g->wave;iv_setup(g);}
    }
}
char iv_glyph(const struct iv_game *g,int x,int y){
    if(y==IV_Y&&x==g->x)return '^';
    if(g->courier.active&&g->courier.x==x&&g->courier.y==y)return 'U';
    for(unsigned i=0;i<g->ne;++i){
        struct iv_enemy e=g->enemies[i];if(!occupies(e,x,y))continue;
        switch(e.kind){
            case IV_GUARD:return e.hp>1?'H':'h';
            case IV_VEIL:return g->tick/6%3==0?'~':'V';
            case IV_MOTHER:case IV_COMMAND:return x==e.x?(e.kind==IV_MOTHER?'M':'C'):
                x==e.x-radius(e)?'[':x==e.x+radius(e)?']':e.kind==IV_MOTHER?'m':'c';
            default:return "vHrBVTMC"[e.kind];
        }
    }
    if(g->shields[y][x])return " .+#"[g->shields[y][x]];
    for(unsigned i=0;i<g->nf;++i)if(g->friendly[i].x==x&&g->friendly[i].y==y)return '|';
    for(unsigned i=0;i<g->nh;++i)if(g->hostile[i].x==x&&g->hostile[i].y==y)return "!*?"[g->hostile[i].payload];
    return ' ';
}
