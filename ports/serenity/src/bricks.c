// C11 translation of Fail2Play's original Brute Force Bricks model.
#include "bricks.h"
#include "bricks-levels.h"
#include <math.h>
#include <string.h>

static unsigned min_u(unsigned a,unsigned b){return a<b?a:b;}
static float clamp(float n,float lo,float hi){return n<lo?lo:n>hi?hi:n;}
static unsigned dec(unsigned n){return n?n-1:0;}
static void score(struct bb_game *g,uint64_t n){
    g->score=UINT64_MAX-g->score<n?UINT64_MAX:g->score+n;
}
static uint32_t random_next(struct bb_game *g){
    g->rng^=g->rng<<13;g->rng^=g->rng>>17;g->rng^=g->rng<<5;return g->rng;
}
int bb_open(const struct bb_boss *b){return b->ticks%180>=70;}
static int occupies(const struct bb_boss *b,int x,int y){
    return b->active && y>=2 && y<=3 && fabsf((float)x-b->x)<=6.f;
}
static int half(const struct bb_game *g){return g->wide?8:5;}
int bb_paddle_col(const struct bb_game *g){return (int)roundf(g->paddle);}
int bb_covered(const struct bb_game *g,int x){
    int col=bb_paddle_col(g);return x>=col-half(g)&&x<col+half(g);
}
static void clamp_paddle(struct bb_game *g){g->paddle=clamp(g->paddle,(float)half(g),BB_WIDTH-(float)half(g));}
static void reset_serve(struct bb_game *g){
    g->wide=g->slow=g->combo=0;
    memset(g->drops,0,sizeof g->drops);
    g->charges=g->lasers=g->charging=g->laser_cooldown=g->flash_ticks=0;
    if(g->boss.active){
        memset(g->boss.packets,0,sizeof g->boss.packets);
        g->charges=2;g->lasers=6;
    }
    memset(g->balls,0,sizeof g->balls);
    g->paddle=30.f;g->paused=0;g->direction=0;g->hold=0;g->phase=BB_SERVE;
    g->balls[0]=(struct bb_ball){30.f,BB_PADDLE_Y-1.f,
        (g->level%2+g->lives)%2==0?0.70f:-0.70f,-0.48f,1};
}
void bb_load(struct bb_game *g){
    unsigned index=(g->level-1U)%25U,cycle=(g->level-1U)/25U;
    g->remaining=0;memset(g->bricks,0,sizeof g->bricks);
    memset(&g->boss,0,sizeof g->boss);
    if(index==24){
        g->boss.active=1;g->boss.hp=(uint16_t)(18+2*min_u(cycle,12));
        g->boss.x=30.f;g->boss.dx=0.28f;
    }else{
        for(unsigned y=0;y<BB_ROWS;++y)for(unsigned x=0;x<BB_COLS;++x){
            char c=levels[index][y][cycle%2?BB_COLS-1-x:x];
            unsigned n=c=='X'?BB_STEEL:c=='.'?0:min_u((c=='#'?1U:(unsigned)(c-'0'))+min_u(cycle,2),3);
            g->bricks[y*BB_COLS+x]=(unsigned char)n;
            if(n&&n!=BB_STEEL)++g->remaining;
        }
    }
    reset_serve(g);
}
void bb_init(struct bb_game *g,uint32_t seed){
    memset(g,0,sizeof *g);g->level=1;g->lives=3;g->rng=seed?seed:1;
    g->flash[0]=g->flash[1]=-1;bb_load(g);
}
const char *bb_title(const struct bb_game *g){
    unsigned index=(g->level-1U)%25U;return index==24?"Checksum Sentinel":titles[index];
}
unsigned bb_count(const struct bb_game *g){
    unsigned n=0;for(unsigned i=0;i<BB_BALLS;++i)n+=(unsigned)g->balls[i].active;return n;
}
static int brick_at(int x,int y){
    if(x<0||x>=BB_WIDTH||y<2||y>=2+BB_ROWS)return -1;
    return (y-2)*BB_COLS+x/5;
}
char bb_glyph(const struct bb_game *g,int x,int y){
    for(unsigned i=0;i<BB_BALLS;++i){
        const struct bb_ball *b=&g->balls[i];
        if(b->active&&(int)roundf(b->x)==x&&(int)roundf(b->y)==y)return 'o';
    }
    if(y==BB_PADDLE_Y&&bb_covered(g,x))return '=';
    for(unsigned i=0;i<BB_DROPS;++i){
        const struct bb_drop *d=&g->drops[i];
        if(d->active&&d->x==x&&(int)roundf(d->y)==y)return "WS+MCL"[d->power];
    }
    if(g->flash_ticks&&y<BB_PADDLE_Y&&(x==g->flash[0]||x==g->flash[1]))return '|';
    if(occupies(&g->boss,x,y))return bb_open(&g->boss)?'b':'B';
    if(g->boss.active)for(unsigned i=0;i<6;++i){
        const struct bb_packet *p=&g->boss.packets[i];
        if(p->active&&(int)roundf(p->x)==x&&(int)roundf(p->y)==y)return '!';
    }
    int at=brick_at(x,y);return at<0?' ':" #23X"[g->bricks[at]];
}
static int done(const struct bb_game *g){return g->boss.active?g->boss.hp==0:g->remaining==0;}
static void hurt_boss(struct bb_game *g,unsigned damage){
    struct bb_boss *b=&g->boss;
    if(b->active&&bb_open(b)&&!b->invulnerable&&b->hp){
        damage=min_u(damage,b->hp);b->hp=(uint16_t)(b->hp-damage);
        b->invulnerable=3;score(g,100U*damage);
    }
}
static int damage_brick(struct bb_game *g,int i,unsigned damage){
    unsigned hp=g->bricks[i];if(!hp||hp==BB_STEEL)return hp==BB_STEEL;
    g->combo=min_u(g->combo+1,10);score(g,10+2*g->combo);
    if(hp>damage){g->bricks[i]=(unsigned char)(hp-damage);return 1;}
    g->bricks[i]=0;--g->remaining;score(g,40);
    if(random_next(g)%100<14){
        enum bb_power p=(enum bb_power)(random_next(g)%6);
        for(unsigned j=0;j<BB_DROPS;++j)if(!g->drops[j].active){
            g->drops[j]=(struct bb_drop){i%BB_COLS*5+2,(float)(2+i/BB_COLS),p,1};break;
        }
    }
    return 1;
}
static void beam(struct bb_game *g,int x,unsigned damage){
    for(int y=BB_PADDLE_Y-1;y>=0;--y){
        if(occupies(&g->boss,x,y)){hurt_boss(g,damage);return;}
        int i=brick_at(x,y);if(i>=0&&g->bricks[i]){damage_brick(g,i,damage);return;}
    }
}
void bb_charge(struct bb_game *g){
    if(g->phase==BB_PLAYING&&!g->paused&&g->charges&&!g->charging){--g->charges;g->charging=30;}
}
void bb_laser(struct bb_game *g){
    if(g->phase!=BB_PLAYING||g->paused||!g->lasers||g->laser_cooldown)return;
    --g->lasers;g->laser_cooldown=7;
    int x=bb_paddle_col(g),left=x-3,right=x+3;
    if(left<0)left=0;
    if(right>=BB_WIDTH)right=BB_WIDTH-1;
    beam(g,left,1);beam(g,right,1);g->flash[0]=left;g->flash[1]=right;g->flash_ticks=3;
}
void bb_move(struct bb_game *g,int d){
    if(!g->paused&&g->phase!=BB_LOST){g->direction=(d>0)-(d<0);g->hold=4;}
}
void bb_stop(struct bb_game *g){g->direction=0;g->hold=0;}
void bb_launch(struct bb_game *g){if(g->phase==BB_SERVE)g->phase=BB_PLAYING;}
void bb_apply(struct bb_game *g,struct bb_actions a){
    if(a.pause&&g->phase==BB_PLAYING){g->paused=!g->paused;bb_stop(g);}
    if(a.glide){g->glide=!g->glide;bb_stop(g);}
    if(a.stop)bb_stop(g);
    if(a.direction)bb_move(g,a.direction);
    if(a.launch)bb_launch(g);
    if(a.charge)bb_charge(g);
    if(a.laser)bb_laser(g);
}
static void catch_power(struct bb_game *g,enum bb_power p){
    score(g,100);
    switch(p){
        case BB_WIDE:g->wide=450;break;
        case BB_SLOW:g->slow=300;break;
        case BB_LIFE:g->lives=min_u(g->lives+1,5);break;
        case BB_CHARGE:g->charges=min_u(g->charges+2,6);break;
        case BB_LASER:g->lasers=min_u(g->lasers+6,24);break;
        case BB_MULTI:
            for(unsigned i=0;i<BB_BALLS;++i)if(g->balls[i].active){
                struct bb_ball b=g->balls[i];
                for(unsigned n=0;n<2;++n)for(unsigned j=0;j<BB_BALLS;++j)if(!g->balls[j].active){
                    g->balls[j]=b;g->balls[j].vx=n?0.85f:-0.85f;break;
                }
                break;
            }
            break;
    }
    clamp_paddle(g);
}
static void move_drops(struct bb_game *g){
    for(unsigned i=0;i<BB_DROPS;++i){
        struct bb_drop *d=&g->drops[i];if(!d->active)continue;d->y+=0.20f;
        if(d->y>=BB_PADDLE_Y){d->active=0;if(bb_covered(g,d->x))catch_power(g,d->power);}
    }
}
static void complete(struct bb_game *g){
    score(g,250U*(uint64_t)g->level);if(g->level<UINT16_MAX)++g->level;bb_load(g);
}
static int hit(struct bb_game *g,float x,float y){
    int rx=(int)roundf(x),ry=(int)roundf(y);
    if(occupies(&g->boss,rx,ry)){hurt_boss(g,1);return 1;}
    int i=brick_at(rx,ry);return i>=0&&damage_brick(g,i,1);
}
static struct bb_ball advance(struct bb_game *g,struct bb_ball b){
    float speed=(1.f+(float)min_u(g->level-1U,12)*0.065f)*(g->slow?0.65f:1.f);
    for(unsigned i=0;i<4;++i){
        float nx=b.x+b.vx*speed/4.f;
        if(nx<0.f||nx>BB_WIDTH-1||hit(g,nx,b.y))b.vx=-b.vx;else b.x=nx;
        float ny=b.y+b.vy*speed/4.f;
        if(ny<0.f)b.vy=fabsf(b.vy);
        else if(b.vy>0.f&&b.y<BB_PADDLE_Y&&ny>=BB_PADDLE_Y&&bb_covered(g,(int)roundf(b.x))){
            float off=clamp((b.x-g->paddle)/(float)half(g),-1.f,1.f);
            b.vx=fabsf(off)<0.15f?0.28f*copysignf(1.f,b.vx):off*0.9f;
            b.vy=-(0.56f-0.18f*fabsf(off));g->combo=0;
        }else if(ny>=BB_HEIGHT-0.5f){b.active=0;return b;}
        else if(hit(g,b.x,ny))b.vy=-b.vy;else b.y=ny;
        if(done(g))break;
    }
    return b;
}
static void lose(struct bb_game *g){
    g->lives=dec(g->lives);
    if(g->lives==0){g->phase=BB_LOST;memset(g->drops,0,sizeof g->drops);memset(g->balls,0,sizeof g->balls);}
    else reset_serve(g);
}
void bb_tick(struct bb_game *g){
    if(g->paused||g->phase==BB_LOST)return;
    if(g->hold||g->glide){g->paddle+=1.5f*(float)g->direction;g->hold=dec(g->hold);clamp_paddle(g);}
    if(g->phase==BB_SERVE){if(g->balls[0].active)g->balls[0].x=g->paddle;return;}
    g->wide=dec(g->wide);g->slow=dec(g->slow);clamp_paddle(g);
    g->laser_cooldown=dec(g->laser_cooldown);g->flash_ticks=dec(g->flash_ticks);
    if(g->charging&&!--g->charging){
        int x=bb_paddle_col(g);beam(g,x,3);g->flash[0]=x;g->flash[1]=-1;g->flash_ticks=5;
    }
    if(done(g)){complete(g);return;}
    if(g->boss.active){
        struct bb_boss *b=&g->boss;
        ++b->ticks;b->invulnerable=dec(b->invulnerable);b->x+=b->dx;
        if(b->x<8.f||b->x>51.f){b->x=clamp(b->x,8.f,51.f);b->dx=-b->dx;}
        if(b->ticks%90==0)for(unsigned i=0;i<6;++i)if(!b->packets[i].active){
            b->packets[i]=(struct bb_packet){b->x,4.f,1};break;
        }
        int struck=0;
        for(unsigned i=0;i<6;++i){
            struct bb_packet *p=&b->packets[i];if(!p->active)continue;
            float y=p->y+0.18f;
            if(p->y<BB_PADDLE_Y&&y>=BB_PADDLE_Y&&bb_covered(g,(int)roundf(p->x))){struck=1;p->active=0;}
            else if(y>=BB_HEIGHT)p->active=0;else p->y=y;
        }
        if(struck){lose(g);return;}
    }
    for(unsigned i=0;i<BB_BALLS;++i){
        if(g->balls[i].active)g->balls[i]=advance(g,g->balls[i]);
        if(done(g)){complete(g);return;}
    }
    if(!bb_count(g))lose(g);else move_drops(g);
}
