#include "tarpit.h"
#include <string.h>
#include <limits.h>

const struct bt_cell bt_shapes[BT_KINDS][4] = {
    {{0,0},{1,0},{2,0},{3,0}}, {{0,0},{0,1},{1,1},{2,1}},
    {{2,0},{0,1},{1,1},{2,1}}, {{0,0},{1,0},{0,1},{1,1}},
    {{1,0},{2,0},{0,1},{1,1}}, {{1,0},{0,1},{1,1},{2,1}},
    {{0,0},{1,0},{1,1},{2,1}}
};
const char bt_names[] = "IJLOSTZ";
enum { N=1,E=2,S=4,W=8 };
static const int dxs[]={0,1,0,-1}, dys[]={-1,0,1,0};
static const unsigned dirs[]={N,E,S,W}, opposite[]={S,W,N,E};
static int inside(int x,int y) {return x>=0 && x<BT_WIDTH && y>=0 && y<BT_HEIGHT;}
static uint64_t add(uint64_t a,uint64_t b){return UINT64_MAX-a<b?UINT64_MAX:a+b;}
static uint64_t mul(uint64_t a,uint64_t b){return b && a>UINT64_MAX/b?UINT64_MAX:a*b;}
uint64_t bt_random(uint64_t *state) {
    *state ^= *state<<13; *state ^= *state>>7; *state ^= *state<<17;
    return *state;
}
void bt_pose(struct bt_piece *p,unsigned kind) {
    p->kind=kind;
    memcpy(p->cells,bt_shapes[kind],sizeof p->cells);
    int w=0,bottom=0;
    for (unsigned i=0;i<4;++i) {
        if(p->cells[i].x>w)w=p->cells[i].x;
        if(p->cells[i].y>bottom)bottom=p->cells[i].y;
    }
    p->x=(BT_WIDTH-w-1)/2;p->y=BT_VANISH-bottom;
}
int bt_fits(const struct bt_game *g,const struct bt_piece *p) {
    for(unsigned i=0;i<4;++i){
        int x=p->x+p->cells[i].x,y=p->y+p->cells[i].y;
        if(!inside(x,y)||g->board[y][x])return 0;
    }
    return 1;
}
static void spawn(struct bt_game *g) {
    bt_pose(&g->active,g->next_kind);
    g->next_kind=(unsigned)(bt_random(&g->state)%BT_KINDS);
    g->dead=!bt_fits(g,&g->active);
    if(!g->dead)g->drawn[g->active.kind]=add(g->drawn[g->active.kind],1);
}
void bt_init(struct bt_game *g,uint64_t seed){
    memset(g,0,sizeof *g);
    g->state=seed?seed:1;
    g->garbage_state=seed^UINT64_C(0x9e3779b97f4a7c15);
    if(!g->garbage_state)g->garbage_state=1;
    g->last_formation=-1;
    g->next_kind=(unsigned)(bt_random(&g->state)%BT_KINDS);
    spawn(g);
}
int bt_shift(struct bt_game *g,int dx,int dy){
    struct bt_piece p=g->active;
    p.x+=dx;p.y+=dy;
    if(!bt_fits(g,&p))return 0;
    g->active=p;return 1;
}
void bt_rotate(struct bt_game *g,int clockwise){
    struct bt_piece p=g->active;
    int min_x=INT_MAX,min_y=INT_MAX;
    static const int kicks[]={0,-1,1,-2,2};
    for(unsigned i=0;i<4;++i){
        int x=p.cells[i].x,y=p.cells[i].y;
        p.cells[i].x=clockwise?-y:y;
        p.cells[i].y=clockwise?x:-x;
        if(p.cells[i].x<min_x)min_x=p.cells[i].x;
        if(p.cells[i].y<min_y)min_y=p.cells[i].y;
    }
    for(unsigned i=0;i<4;++i){p.cells[i].x-=min_x;p.cells[i].y-=min_y;}
    for(unsigned i=0;i<sizeof kicks/sizeof *kicks;++i){
        p.x=g->active.x+kicks[i];
        if(bt_fits(g,&p)){g->active=p;break;}
    }
}
void bt_place(bt_grid b,bt_grid bonds,const struct bt_piece *p,unsigned kind){
    for(unsigned i=0;i<4;++i){
        int dx=p->cells[i].x,dy=p->cells[i].y;
        int x=p->x+dx,y=p->y+dy;
        b[y][x]=(uint8_t)kind; bonds[y][x]=0;
        for(unsigned d=0;d<4;++d)
            for(unsigned j=0;j<4;++j)
                if(p->cells[j].x==dx+dxs[d]&&p->cells[j].y==dy+dys[d])
                    bonds[y][x]|=(uint8_t)dirs[d];
    }
}
static unsigned full(bt_grid b,int rows[BT_HEIGHT]){
    unsigned total=0;
    for(unsigned y=0;y<BT_HEIGHT;++y){
        rows[y]=1;
        for(unsigned x=0;x<BT_WIDTH;++x)if(!b[y][x]){rows[y]=0;break;}
        total+=(unsigned)rows[y];
    }
    return total;
}
static void erase(bt_grid b,bt_grid bonds,const int rows[BT_HEIGHT]){
    for(unsigned y=0;y<BT_HEIGHT;++y){
        if(rows[y]){memset(b[y],0,BT_WIDTH);memset(bonds[y],0,BT_WIDTH);}
        else for(unsigned x=0;x<BT_WIDTH;++x){
            if(y>0&&rows[y-1])bonds[y][x]&=(uint8_t)~N;
            if(y+1<BT_HEIGHT&&rows[y+1])bonds[y][x]&=(uint8_t)~S;
        }
    }
}
static unsigned fragments(bt_grid b,bt_grid bonds,unsigned labels[BT_HEIGHT][BT_WIDTH]){
    unsigned count=0;
    struct bt_cell stack[BT_CELLS];
    for(int y=0;y<BT_HEIGHT;++y)for(int x=0;x<BT_WIDTH;++x){
        if(!b[y][x]||labels[y][x])continue;
        labels[y][x]=++count;
        unsigned len=1;stack[0]=(struct bt_cell){x,y};
        while(len){
            struct bt_cell cell=stack[--len];
            for(unsigned d=0;d<4;++d){
                if(!(bonds[cell.y][cell.x]&dirs[d]))continue;
                int nx=cell.x+dxs[d],ny=cell.y+dys[d];
                if(inside(nx,ny)&&b[ny][nx]&&(bonds[ny][nx]&opposite[d])&&!labels[ny][nx]){
                    labels[ny][nx]=count; stack[len++]=(struct bt_cell){nx,ny};
                }
            }
        }
    }
    return count;
}
static void settle(bt_grid b,bt_grid bonds){
    unsigned labels[BT_HEIGHT][BT_WIDTH]={{0}};
    unsigned count=fragments(b,bonds,labels);
    for(unsigned pass=0;pass<=BT_CELLS*(BT_HEIGHT-1);++pass){
        unsigned char can[BT_CELLS+1];
        memset(can,1,sizeof can);can[0]=0;
        for(unsigned x=0;x<BT_WIDTH;++x)can[labels[BT_HEIGHT-1][x]]=0;
        int changed;
        do{
            changed=0;
            for(int y=BT_HEIGHT-2;y>=0;--y)for(unsigned x=0;x<BT_WIDTH;++x){
                unsigned id=labels[y][x],below=labels[y+1][x];
                if(id&&below&&id!=below&&can[id]&&!can[below]){can[id]=0;changed=1;}
            }
        }while(changed);
        unsigned n=0;
        for(unsigned i=1;i<=count;++i)n+=can[i];
        if(!n)break;
        for(int y=BT_HEIGHT-2;y>=0;--y)for(unsigned x=0;x<BT_WIDTH;++x){
            unsigned id=labels[y][x];
            if(can[id]){
                labels[y+1][x]=id;labels[y][x]=0;
                b[y+1][x]=b[y][x];b[y][x]=0;
                bonds[y+1][x]=bonds[y][x];bonds[y][x]=0;
            }
        }
    }
}
unsigned bt_cascade(bt_grid b,bt_grid bonds,unsigned *bonus){
    int rows[BT_HEIGHT];
    unsigned initial=full(b,rows);*bonus=0;
    if(!initial)return 0;
    erase(b,bonds,rows);
    if(initial<4){
        unsigned dest=BT_HEIGHT;
        for(int y=BT_HEIGHT-1;y>=0;--y)if(!rows[y]){
            --dest;memmove(b[dest],b[y],BT_WIDTH);memmove(bonds[dest],bonds[y],BT_WIDTH);
        }
        for(unsigned y=0;y<dest;++y){memset(b[y],0,BT_WIDTH);memset(bonds[y],0,BT_WIDTH);}
        return initial;
    }
    unsigned total=initial;
    for(unsigned pass=0;pass<BT_HEIGHT;++pass){
        settle(b,bonds);unsigned n=full(b,rows);
        if(!n)break;
        erase(b,bonds,rows);total+=n;
    }
    *bonus=total-initial;return total;
}
unsigned bt_clear(struct bt_game *g){
    unsigned n=bt_cascade(g->board,g->bonds,&g->cascade_bonus);
    g->rows=add(g->rows,n);
    if(g->versus)g->versus_rows=add(g->versus_rows,n);
    uint64_t bonus=(uint64_t)n*(n?n-1:0)*50;
    g->multi_clear_bonus=add(g->multi_clear_bonus,bonus*(g->versus?2U:1U));
    return n;
}
unsigned bt_lock(struct bt_game *g){
    if(g->dead||!bt_fits(g,&g->active)){g->dead=1;return 0;}
    int visible=0;
    for(unsigned i=0;i<4;++i)if(g->active.y+g->active.cells[i].y>=BT_VANISH)visible=1;
    if(!visible){g->dead=1;return 0;}
    bt_place(g->board,g->bonds,&g->active,g->active.kind+1);
    g->placed=add(g->placed,1);
    if(g->versus)g->versus_placed=add(g->versus_placed,1);
    unsigned n=bt_clear(g);spawn(g);return n;
}
unsigned bt_step(struct bt_game *g){return !g->dead&&!bt_shift(g,0,1)?bt_lock(g):0;}
unsigned bt_drop(struct bt_game *g){
    if(g->dead)return 0;
    while(bt_shift(g,0,1)){}
    return bt_lock(g);
}
unsigned bt_action(struct bt_game *g,enum move action){
    if(g->dead)return 0;
    switch(action){
        case MOVE_LEFT:bt_shift(g,-1,0);break;
        case MOVE_RIGHT:bt_shift(g,1,0);break;
        case MOVE_UP:bt_rotate(g,1);break;
        case MOVE_CCW:bt_rotate(g,0);break;
        case MOVE_DOWN:return bt_step(g);
        case MOVE_DROP:return bt_drop(g);
        default:break;
    }
    return 0;
}
uint64_t bt_score(const struct bt_game *g){
    return add(add(mul(add(g->rows,g->versus_rows),100),g->multi_clear_bonus),
               mul(add(g->placed,g->versus_placed),5));
}
unsigned bt_cell_at(const struct bt_game *g,unsigned x,unsigned y,int *active){
    *active=0;
    if(!g->dead)for(unsigned i=0;i<4;++i)
        if(g->active.x+g->active.cells[i].x==(int)x&&g->active.y+g->active.cells[i].y==(int)y){
            *active=1;return g->active.kind+1;
        }
    return g->board[y][x];
}
static const unsigned formations[10][8]={
    {682,341}, {132,378,561}, {48,204,819}, {252,438,510,180},
    {903,693,903}, {513,510,510,693}, {132,462,891}, {513,819,765},
    {510,510,682}, {512,512,512,512,512,512,512,341}
};
static const unsigned lengths[]={2,3,3,4,3,4,3,3,3,8};
void bt_insert_mask(struct bt_game *g,unsigned mask){
    if(g->dead)return;
    for(unsigned x=0;x<BT_WIDTH;++x)if(g->board[0][x]){g->dead=1;return;}
    memmove(g->board[0],g->board[1],(BT_HEIGHT-1)*BT_WIDTH);
    memmove(g->bonds[0],g->bonds[1],(BT_HEIGHT-1)*BT_WIDTH);
    unsigned y=BT_HEIGHT-1;
    for(unsigned x=0;x<BT_WIDTH;++x)
        g->board[y][x]=mask&(1U<<(BT_WIDTH-1-x))?BT_GARBAGE:0;
    for(unsigned x=0;x<BT_WIDTH;++x){
        g->bonds[y][x]=0;
        if(g->board[y][x]){
            if(x&&g->board[y][x-1])g->bonds[y][x]|=W;
            if(x+1<BT_WIDTH&&g->board[y][x+1])g->bonds[y][x]|=E;
        }
    }
    if(!bt_fits(g,&g->active)&&!bt_shift(g,0,-1))g->dead=1;
}
static unsigned select_formation(struct bt_game *g,unsigned size){
    unsigned occupied=0;
    for(unsigned y=0;y<BT_HEIGHT;++y)for(unsigned x=0;x<BT_WIDTH;++x)
        if(g->board[y][x]){++occupied;break;}
    unsigned eligible=occupied>=1&&occupied<=2&&size>=8?10:9;
    int excluded=g->last_formation>=0&&(unsigned)g->last_formation<eligible;
    unsigned index=(unsigned)(bt_random(&g->garbage_state)%(eligible-(unsigned)excluded));
    if(excluded&&index>=(unsigned)g->last_formation)++index;
    g->last_formation=(int)index;return index;
}
struct bt_attack bt_attacks(struct bt_game *g,unsigned cleared){
    struct bt_attack a={0,0,0};
    if(!g->versus)return a;
    if(cleared==2||cleared==3)a.lines=cleared-1;
    else if(cleared==4){
        if(++g->quads==4){g->quads=0;a.patterns=1;}
        else a.lines=3;
    }else if(cleared>=5&&cleared<=20)a.cascade=cleared;
    return a;
}
void bt_receive(struct bt_game *g,struct bt_attack a){
    if(a.lines||a.patterns||a.cascade)g->attack_received=1;
    for(unsigned i=0;i<a.lines&&i<32&&!g->dead;++i){
        unsigned hole=(unsigned)(bt_random(&g->garbage_state)%BT_WIDTH);
        bt_insert_mask(g,1023U^(1U<<(BT_WIDTH-1-hole)));
    }
    for(unsigned i=0;i<a.patterns&&i<4&&!g->dead;++i){
        unsigned index=select_formation(g,8);
        for(unsigned j=0;j<lengths[index]&&!g->dead;++j)bt_insert_mask(g,formations[index][j]);
    }
    if(a.cascade>=5&&a.cascade<=20&&!g->dead){
        unsigned index=select_formation(g,a.cascade);
        for(unsigned j=0;j<a.cascade&&!g->dead;++j)bt_insert_mask(g,formations[index][j%lengths[index]]);
    }
}
