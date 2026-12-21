#include "tarpit_defense.h"
#include <float.h>
#include <limits.h>
#include <stdlib.h>
#include <string.h>

enum { CANDIDATES=BT_WIDTH*5, FIRST_BEAM=6, SECOND_BEAM=2 };
struct route { int turns,dx; }; /* positive clockwise; negative counterclockwise */
struct pose { int x,y; unsigned mask; };
static unsigned shape_mask(const struct bt_piece *p){
    unsigned mask=0;
    for(unsigned i=0;i<4;++i)mask|=1U<<(4*p->cells[i].y+p->cells[i].x);
    return mask;
}
static int mark(struct pose seen[CANDIDATES],unsigned *n,const struct bt_piece *p){
    unsigned mask=shape_mask(p);
    for(unsigned i=0;i<*n;++i)
        if(seen[i].x==p->x&&seen[i].y==p->y&&seen[i].mask==mask)return 0;
    seen[(*n)++]=(struct pose){p->x,p->y,mask};
    return 1;
}
static void rotate_n(struct bt_game *g,int n){
    for(int i=0;i<abs(n);++i)bt_rotate(g,n>0);
}
static unsigned apply(struct bt_game *g,struct route r){
    rotate_n(g,r.turns);
    for(int i=0;i<abs(r.dx);++i)bt_shift(g,r.dx>0?1:-1,0);
    return bt_drop(g);
}
static int route_len(struct route r){return abs(r.turns)+abs(r.dx)+1;}
struct features {
    int heights[BT_WIDTH],high,sum,holes,covered,rough;
};
static struct features features(const struct bt_game *g){
    struct features f={{0},0,0,0,0,0};
    for(unsigned x=0;x<BT_WIDTH;++x){
        int top=-1;
        for(int y=0;y<BT_HEIGHT;++y){
            if(g->board[y][x]){
                if(top<0){top=y;f.heights[x]=BT_HEIGHT-y;}
            }else if(top>=0){++f.holes;f.covered+=y-top;}
        }
        if(f.high<f.heights[x])f.high=f.heights[x];
        f.sum+=f.heights[x];
        if(x)f.rough+=abs(f.heights[x]-f.heights[x-1]);
    }
    return f;
}
static int lower_value(const struct bt_game *g,unsigned cleared){
    if(g->dead)return -100000;
    struct features f=features(g);
    unsigned well=f.heights[0]<f.heights[BT_WIDTH-1]?0:BT_WIDTH-1;
    unsigned adjacent=well==0?1:BT_WIDTH-2;
    int depth=f.heights[adjacent]-f.heights[well];
    if(depth>4)depth=4;
    if(depth<0)depth=0;
    int surface=0;
    for(unsigned x=0;x<BT_WIDTH-1;++x)
        if(!((x==0&&well==0)||(x==BT_WIDTH-2&&well==BT_WIDTH-1)))
            surface+=abs(f.heights[x]-f.heights[x+1]);
    const int rewards[]={0,45,100,155,330};
    int reward=rewards[cleared<4?cleared:4]+100*(cleared>4?(int)cleared-4:0);
    int excess=f.high>9?f.high-9:0;
    return reward+8*depth-120*f.holes-3*f.covered-4*f.sum-5*surface-10*f.high-8*excess*excess;
}
struct candidate { struct bt_game after; unsigned cleared; int value; };
static unsigned lower_place(struct bt_game *g,unsigned tier,uint64_t *rng){
    static const int rotations[]={0,1,2,-1,-2};
    struct candidate opts[CANDIDATES];
    struct pose seen[CANDIDATES];unsigned n=0,sc=0;
    for(unsigned i=0;i<5;++i){
        struct bt_game trial=*g;rotate_n(&trial,rotations[i]);
        while(bt_shift(&trial,-1,0)){}
        do{
            if(mark(seen,&sc,&trial.active)){
                struct candidate c; c.after=trial;c.cleared=bt_drop(&c.after);
                c.value=lower_value(&c.after,c.cleared);
                unsigned j=n++;
                while(j&&opts[j-1].value<c.value){opts[j]=opts[j-1];--j;}
                opts[j]=c;
            }
        }while(bt_shift(&trial,1,0));
    }
    if(!n)return bt_drop(g);
    unsigned alternatives=tier==1?4:tier==2?3:tier==3?2:1,safe=0;
    while(safe<n&&safe<alternatives&&!opts[safe].after.dead&&opts[safe].value>=opts[0].value-25)++safe;
    if(!safe)safe=1;
    uint64_t word=bt_random(rng);
    unsigned i=word%4==0?(unsigned)(word%safe):0;
    *g=opts[i].after;return opts[i].cleared;
}
// Divine Smite: the same 6-by-2 beam, current piece plus visible preview,
// and a uniform seven-way unknown third piece. No access to the future RNG.
struct landing { struct bt_game after; struct route route; double reward,position; };
static int spawn_possible(struct bt_game *g,unsigned kind){
    bt_pose(&g->active,kind);g->dead=0;
    return bt_fits(g,&g->active);
}
static void value(const struct bt_game *g,unsigned cleared,double *reward,double *position){
    struct features f=features(g);
    static const double rewards[]={0.0,0.76,2.5,4.0,5.5};
    *reward=f.high>=13?0.76*cleared:rewards[cleared<4?cleared:4]+2.0*(cleared>4?cleared-4:0);
    *position=-0.510066*f.sum-0.55*f.holes-0.15*f.rough-0.9*(f.high>11?f.high-11:0);
}
static unsigned landings(const struct bt_game *g,struct landing out[CANDIDATES]){
    static const int rotations[]={0,1,-1,2,-2};
    struct pose seen[CANDIDATES];unsigned n=0,sc=0;
    if(g->dead)return 0;
    for(unsigned i=0;i<5;++i){
        struct bt_game r=*g;rotate_n(&r,rotations[i]);
        struct bt_game p=r;while(bt_shift(&p,-1,0)){}
        do{
            if(!mark(seen,&sc,&p.active))continue;
            struct bt_game b=p;
            if(!bt_fits(&b,&b.active))continue;
            while(bt_shift(&b,0,1)){}
            int visible=0;
            for(unsigned c=0;c<4;++c)if(b.active.y+b.active.cells[c].y>=BT_VANISH)visible=1;
            if(!visible)continue;
            bt_place(b.board,b.bonds,&b.active,1);
            unsigned bonus,cleared=bt_cascade(b.board,b.bonds,&bonus);
            struct landing *l=&out[n++];
            l->after=b;l->route=(struct route){rotations[i],p.active.x-r.active.x};
            value(&b,cleared,&l->reward,&l->position);
        }while(bt_shift(&p,1,0));
    }
    return n;
}
static int ranks_before(const struct landing *a,const struct landing *b){
    double v=a->reward+a->position,w=b->reward+b->position;
    return v>w||(v==w&&route_len(a->route)<route_len(b->route));
}
static void rank(struct landing *l,unsigned n){
    for(unsigned i=1;i<n;++i){
        struct landing a=l[i];unsigned j=i;
        while(j&&ranks_before(&a,&l[j-1])){l[j]=l[j-1];--j;}
        l[j]=a;
    }
}
static double unknown_third(const struct landing *second){
    struct landing third[CANDIDATES];
    double sum=0,worst=DBL_MAX;
    for(unsigned kind=0;kind<BT_KINDS;++kind){
        struct bt_game g=second->after;
        double best=-100000.0;
        if(spawn_possible(&g,kind)){
            unsigned n=landings(&g,third);
            for(unsigned i=0;i<n;++i){
                double v=third[i].reward+third[i].position;
                if(v>best)best=v;
            }
        }
        sum+=best;if(best<worst)worst=best;
    }
    return 0.8*sum/BT_KINDS+0.2*worst;
}
static unsigned smite(struct bt_game *g){
    struct landing first[CANDIDATES],second[CANDIDATES];
    unsigned n=landings(g,first),keep=0;
    for(unsigned i=0;i<n;++i){
        struct bt_game next=first[i].after;
        if(spawn_possible(&next,g->next_kind))first[keep++]=first[i];
    }
    if(!keep)return bt_drop(g);
    rank(first,keep);if(keep>FIRST_BEAM)keep=FIRST_BEAM;
    double best=-DBL_MAX;unsigned picked=0;
    for(unsigned i=0;i<keep;++i){
        struct bt_game next=first[i].after;
        (void)spawn_possible(&next,g->next_kind);
        unsigned count=landings(&next,second);
        rank(second,count);if(count>SECOND_BEAM)count=SECOND_BEAM;
        double v=-100000.0;
        for(unsigned j=0;j<count;++j){
            double score=first[i].reward+second[j].reward+unknown_third(&second[j]);
            if(j==0||score>v)v=score;
        }
        if(v>best){best=v;picked=i;}
    }
    return apply(g,first[picked].route);
}
unsigned bt_bot_place(struct bt_game *g,unsigned tier,uint64_t *rng){
    if(g->dead)return 0;
    return tier==6?smite(g):lower_place(g,tier,rng);
}
static const unsigned intervals[]={1900,1300,900,600,380,60};
void bt_defense_init(struct bt_defense *d,uint64_t seed){
    memset(d,0,sizeof *d);d->seed=seed;d->solo=BT_COOLDOWN_MS;
}
static struct bt_sample sample(const struct bt_defense *d,unsigned i){
    return d->samples[(d->head+i)%BT_SAMPLES];
}
static void observe(struct bt_defense *d,const struct bt_game *g,uint64_t now){
    if(now<d->next_sample)return;
    d->next_sample=now+250;
    if(d->len==BT_SAMPLES){d->head=(d->head+1)%BT_SAMPLES;--d->len;}
    d->samples[(d->head+d->len++)%BT_SAMPLES]=(struct bt_sample){now,g->placed,g->rows};
    while(d->len&&now-sample(d,0).at>15000){d->head=(d->head+1)%BT_SAMPLES;--d->len;}
}
static int exceptional(const struct bt_defense *d,uint64_t now){
    if(d->len<2)return 0;
    struct bt_sample first=sample(d,0),last=sample(d,d->len-1),recent=last;
    if(now-last.at>500||last.at-first.at<12000)return 0;
    for(unsigned i=0;i<d->len;++i)if(last.at-sample(d,i).at<=5000){recent=sample(d,i);break;}
    uint64_t ms=last.at-first.at;
    // Compare rates without multiplying the long-running game counters.
    return last.placed-first.placed>=(3*ms+999)/1000 &&
           last.rows-first.rows>=(4*ms+4999)/5000 &&
           last.placed-recent.placed>=12 && last.rows-recent.rows>=3;
}
int bt_defense_paused(const struct bt_defense *d,uint64_t now){
    return d->tier&&now-d->started<BT_INTRO_MS;
}
int bt_defense_observe(struct bt_defense *d,struct bt_game *g,uint64_t now){
    if(!d->tier){
        uint64_t dt=now-d->last;
        d->solo=dt>=BT_COOLDOWN_MS-d->solo?BT_COOLDOWN_MS:d->solo+dt;
    }
    d->last=now;observe(d,g,now);
    if(d->tier||now<15000||d->solo<BT_COOLDOWN_MS||d->master_sent||!exceptional(d,now))return 0;
    d->tier=d->survived+1;d->started=now;
    uint64_t seed=d->seed+d->tier*UINT64_C(7919);
    bt_init(&d->opponent,seed);d->opponent.versus=1;
    d->rng=d->tier==6?seed^UINT64_C(0xD1B54A32D192ED03):seed;
    if(!d->rng)d->rng=1;
    d->next=now+BT_INTRO_MS+intervals[d->tier-1];
    g->quads=0;g->versus=0;return 1;
}
void bt_defense_attack(struct bt_defense *d,struct bt_game *g,unsigned cleared){
    if(d->tier&&g->versus)bt_receive(&d->opponent,bt_attacks(g,cleared));
}
int bt_defense_step(struct bt_defense *d,struct bt_game *g,uint64_t now){
    if(!d->tier||bt_defense_paused(d,now))return 0;
    int changed=0;g->versus=1;
    if(!g->dead&&!d->opponent.dead&&now>=d->next&&now-d->started<BT_INTRO_MS+BT_WAVE_MS){
        d->next=now+intervals[d->tier-1];
        unsigned cleared=bt_bot_place(&d->opponent,d->tier,&d->rng);
        bt_receive(g,bt_attacks(&d->opponent,cleared));changed=1;
    }
    if(!g->dead&&(d->opponent.dead||now-d->started>=BT_INTRO_MS+BT_WAVE_MS)){
        if(d->tier==6)d->master_sent=1;else ++d->survived;
        d->tier=0;d->solo=0;g->versus=0;g->quads=0;changed=1;
    }
    return changed;
}
