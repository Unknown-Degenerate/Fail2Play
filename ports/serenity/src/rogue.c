// Native C translation of the original Rogue Access dungeon rules.
#include "rogue.h"
#include <stdlib.h>
#include <string.h>
static const int dxs[]={-1,1,0,0},dys[]={0,0,-1,1};
static int min_i(int a,int b){return a<b?a:b;}
static int max_i(int a,int b){return a>b?a:b;}
static int pos(int x,int y){return y*RA_W+x;}
static int offset(int p,int dx,int dy){int x=p%RA_W+dx,y=p/RA_W+dy;return x>=0&&x<RA_W&&y>=0&&y<RA_H?pos(x,y):-1;}
static int distance(int a,int b){return abs(a%RA_W-b%RA_W)+abs(a/RA_W-b/RA_W);}
static unsigned rnd(uint64_t *r,unsigned n){*r^=*r<<13;*r^=*r>>7;*r^=*r<<17;return (unsigned)(*r%n);}
int ra_levels(int depth){return depth<=2?2:3;}
static int walk(const struct ra_floor *f,int p){return p>=0&&p<RA_CELLS&&f->tiles[p];}
static int pop_pos(int *v,unsigned *n,unsigned i){int p=v[i];v[i]=v[--*n];return p;}
static void add_item(struct ra_floor *f,int p,enum ra_item k){if(f->ni<RA_ITEMS)f->items[f->ni++]=(struct ra_ground){p,k};}
static void generate(struct ra_game *g){
    struct ra_floor *f=&g->floor;memset(f,0,sizeof *f);uint64_t *r=&g->rng;
    int centers[6],edges[7][2]={{0,1},{1,2},{0,3},{1,4},{2,5},{3,4},{4,5}};
    for(int row=0;row<2;++row)for(int col=0;col<3;++col){
        int x=1+col*12+(int)rnd(r,2),y=1+row*8+(int)rnd(r,2);
        int w=5+(int)rnd(r,5),h=4+(int)rnd(r,3);
        for(int yy=y;yy<y+h;++yy)for(int xx=x;xx<x+w;++xx)f->tiles[pos(xx,yy)]=1;
        centers[row*3+col]=pos(x+w/2,y+h/2);
    }
    for(unsigned i=6;i>0;--i){unsigned j=rnd(r,i+1);int a=edges[i][0],b=edges[i][1];edges[i][0]=edges[j][0];edges[i][1]=edges[j][1];edges[j][0]=a;edges[j][1]=b;}
    int groups[]={0,1,2,3,4,5};
    for(unsigned i=0;i<7;++i){
        int ia=edges[i][0],ib=edges[i][1],ga=groups[ia],gb=groups[ib];
        if(ga==gb&&rnd(r,3)!=0)continue;
        for(int j=0;j<6;++j)if(groups[j]==gb)groups[j]=ga;
        int ax=centers[ia]%RA_W,ay=centers[ia]/RA_W,bx=centers[ib]%RA_W,by=centers[ib]/RA_W;
        if(rnd(r,2)==0){
            for(int x=min_i(ax,bx);x<=max_i(ax,bx);++x)f->tiles[pos(x,ay)]=1;
            for(int y=min_i(ay,by);y<=max_i(ay,by);++y)f->tiles[pos(bx,y)]=1;
        }else{
            for(int y=min_i(ay,by);y<=max_i(ay,by);++y)f->tiles[pos(ax,y)]=1;
            for(int x=min_i(ax,bx);x<=max_i(ax,bx);++x)f->tiles[pos(x,by)]=1;
        }
    }
    f->entry=centers[rnd(r,6)];int choices[6];unsigned nc=0;
    for(unsigned i=0;i<6;++i)if(distance(centers[i],f->entry)>=13)choices[nc++]=centers[i];
    f->exit=choices[rnd(r,nc)];
    int available[RA_CELLS];unsigned n=0;
    for(int y=1;y<RA_H-1;++y)for(int x=1;x<RA_W-1;++x){
        int p=pos(x,y);if(walk(f,p)&&p!=f->entry&&p!=f->exit&&distance(p,f->entry)>4)available[n++]=p;
    }
    f->altar=pop_pos(available,&n,rnd(r,n));f->altar_uses=2;
    enum ra_item weapon=rnd(r,3)==0||(g->depth>=3&&rnd(r,2)==0)?RA_MAUL:RA_SABRE;
    enum ra_item armor=g->depth>=2&&rnd(r,2)==0?RA_PLATE:RA_VEST;
    const enum ra_item items[]={RA_COIN,RA_COIN,RA_COIN,RA_POTION,RA_POTION,RA_RATION,RA_RATION,weapon,armor};
    for(unsigned i=0;i<sizeof items/sizeof items[0];++i){int p=pop_pos(available,&n,rnd(r,n));add_item(f,p,items[i]);}
    for(int i=0;i<g->depth+2;++i){
        int p=pop_pos(available,&n,rnd(r,n));enum ra_kind k=(enum ra_kind)((i+(int)rnd(r,3))%3);
        int hp=k==RA_SCOUT?4+g->depth/2:k==RA_GUARD?7+g->depth:5+g->depth/2;
        int dmg=k==RA_SCOUT?1+g->depth/3:k==RA_GUARD?2+g->depth/3:2;
        f->enemies[f->ne++]=(struct ra_enemy){p,hp,dmg,-1,k};
    }
    if(g->sector==ra_levels(g->depth)){
        unsigned j=0;for(unsigned i=1;i<n;++i)if(distance(available[i],f->exit)<distance(available[j],f->exit))j=i;
        f->enemies[f->ne++]=(struct ra_enemy){pop_pos(available,&n,j),12+g->depth*4,4+g->depth/2,-1,RA_WARDEN};
    }
}
static int los(const struct ra_floor *f,int from,int to){
    int x=from%RA_W,y=from/RA_W,tx=to%RA_W,ty=to/RA_W,dx=abs(tx-x),dy=-abs(ty-y),sx=x<tx?1:-1,sy=y<ty?1:-1,err=dx+dy;
    for(;;){
        if(x==tx&&y==ty)return 1;
        if(pos(x,y)!=from&&!walk(f,pos(x,y)))return 0;
        int e=2*err;if(e>=dy){err+=dy;x+=sx;}if(e<=dx){err+=dx;y+=sy;}
    }
}
static int visible(const struct ra_game *g,int p){return distance(g->player,p)<=8&&los(&g->floor,g->player,p);}
static void reveal(struct ra_game *g){for(int p=0;p<RA_CELLS;++p)if(visible(g,p))g->known[p]=1;}
void ra_init(struct ra_game *g,uint64_t seed){
    memset(g,0,sizeof *g);g->depth=g->sector=1;g->rng=seed?seed:1;generate(g);
    g->player=g->floor.entry;g->hp=RA_HP;g->food=RA_FOOD;g->weapon=RA_KNIFE;g->armor=RA_CLOTH;
    g->inventory[0]=RA_POTION;g->inventory[1]=RA_RATION;g->ni=2;
    g->message="Explore the sectors and defeat the Wardens.";reveal(g);
}
int ra_attack(const struct ra_game *g){return 3+2*(g->weapon-RA_KNIFE)+g->temper;}
int ra_defense(const struct ra_game *g){return g->armor-RA_CLOTH;}
const char *ra_name(enum ra_item k){
    static const char *names[]={"Data token","Restorative tonic (+12 HP)","Trail ration (+65 food)","Field knife","Glass sabre","Iron maul","Travel clothes","Padded vest","Iron plate","Sentinel remains (altar offering)"};
    return names[k];
}
int ra_boss(const struct ra_game *g){for(unsigned i=0;i<g->floor.ne;++i)if(g->floor.enemies[i].kind==RA_WARDEN)return 1;return 0;}
uint64_t ra_score(const struct ra_game *g){
    return 20*g->kills+10*g->coins+35*g->cleared_sectors+100*g->bosses+15*g->sacrifices+(g->status==RA_CLEARED?500:0);
}
static int enemy_at(const struct ra_floor *f,int p){for(unsigned i=0;i<f->ne;++i)if(f->enemies[i].pos==p)return (int)i;return -1;}
char ra_cell(const struct ra_game *g,int p){
    const struct ra_floor *f=&g->floor;
    if(g->player==p)return '@';
    if(!g->known[p])return ' ';
    if(visible(g,p)){
        for(unsigned i=0;i<f->ne;++i)if(f->enemies[i].marked==p)return '*';
        int e=enemy_at(f,p);if(e>=0)return "sGrB"[f->enemies[e].kind];
        for(unsigned i=0;i<f->ni;++i)if(f->items[i].pos==p)return "$!%)))[[[&"[f->items[i].kind];
    }
    if(p==f->exit)return ra_boss(g)?'X':'>';
    if(p==f->altar)return f->altar_uses?'A':'a';
    return walk(f,p)?'.':'#';
}
static void hurt(struct ra_game *g,int damage){
    int hit=max_i(1,damage-ra_defense(g));
    if(g->ward){--g->ward;hit=max_i(0,hit-3);}g->hp=max_i(0,g->hp-hit);
}
static void enemies_act(struct ra_game *g){
    struct ra_floor *f=&g->floor;
    int dist[RA_CELLS],q[RA_CELLS];for(int p=0;p<RA_CELLS;++p)dist[p]=1000;
    unsigned head=0,tail=0;dist[g->player]=0;q[tail++]=g->player;
    while(head<tail){
        int p=q[head++],d=dist[p];if(d>=10)continue;
        for(unsigned i=0;i<4;++i){int n=offset(p,dxs[i],dys[i]);if(walk(f,n)&&dist[n]==1000){dist[n]=d+1;q[tail++]=n;}}
    }
    for(unsigned i=0;i<f->ne;++i){
        struct ra_enemy *e=&f->enemies[i];int d=dist[e->pos];
        if(e->kind==RA_WARDEN){
            if(e->marked>=0){
                int p=e->marked;e->marked=-1;
                if(g->player==p){hurt(g,e->damage+3);g->message="Warden's marked strike hits.";}else g->message="The marked strike misses.";
                if(!g->hp)break;
                continue;
            }
            if(g->turns%2==0&&d<=4&&los(f,e->pos,g->player)){e->marked=g->player;g->message="Warden marks your tile! Move away.";continue;}
        }
        if(g->turns%(e->kind==RA_GUARD?3U:2U))continue;
        if(d==1){hurt(g,e->damage);g->message="An enemy wounds you.";if(!g->hp)break;}
        else if(e->kind==RA_SPITTER&&d<=4&&los(f,e->pos,g->player)){
            hurt(g,e->damage);g->message="A ranged sentinel strikes. Break line of sight.";if(!g->hp)break;
        }else if(d<=10){
            for(unsigned j=0;j<4;++j){int n=offset(e->pos,dxs[j],dys[j]);
                if(n>=0&&dist[n]<d&&n!=g->player&&enemy_at(f,n)<0){e->pos=n;break;}}
        }
    }
}
static void tick(struct ra_game *g,int extra){
    ++g->turns;g->food=max_i(0,g->food-1-extra-(g->armor==RA_PLATE?1:0));
    if(!g->food&&g->turns%5==0)g->hp=max_i(0,g->hp-1);
    if(g->hp)enemies_act(g);
    if(!g->hp){g->status=RA_DEAD;g->menu=RA_CLOSED;g->message="Your journey ends.";}
    reveal(g);
}
static void collect_coin(struct ra_game *g){
    struct ra_floor *f=&g->floor;
    for(unsigned i=0;i<f->ni;++i)if(f->items[i].pos==g->player&&f->items[i].kind==RA_COIN){
        f->items[i]=f->items[--f->ni];++g->coins;g->message="Data token collected.";return;
    }
}
static int pickup(struct ra_game *g){
    if(g->ni>=RA_INV){g->message="Pack full. Drop or use something.";return 0;}
    struct ra_floor *f=&g->floor;
    for(unsigned i=0;i<f->ni;++i)if(f->items[i].pos==g->player&&f->items[i].kind!=RA_COIN){
        g->inventory[g->ni++]=f->items[i].kind;f->items[i]=f->items[--f->ni];g->message="Item collected.";return 1;
    }g->message="Nothing to pick up.";return 0;
}
static enum ra_item remove_inv(struct ra_game *g,unsigned i){
    enum ra_item item=g->inventory[i];--g->ni;memmove(g->inventory+i,g->inventory+i+1,(g->ni-i)*sizeof item);return item;
}
static int inventory(struct ra_game *g,unsigned char k){
    if(k=='i'||k==27){g->menu=RA_CLOSED;return 1;}
    if(k=='x'){g->menu=g->menu==RA_DROP?RA_INVENTORY:RA_DROP;return 1;}
    if(k<'1'||k>'9')return 0;
    unsigned i=k-'1';if(i>=g->ni){g->message="That slot is empty.";return 1;}
    enum ra_item item=g->inventory[i];
    if(g->menu==RA_DROP){
        if(g->floor.ni>=RA_ITEMS){g->message="Floor item limit reached.";return 1;}
        add_item(&g->floor,g->player,remove_inv(g,i));g->message="Item placed on the floor.";
    }else if(item==RA_POTION){
        if(g->hp==RA_HP){g->message="Already at full health.";return 1;}
        remove_inv(g,i);g->hp=min_i(RA_HP,g->hp+12);g->message="You drink the tonic.";
    }else if(item==RA_RATION){
        if(g->food==RA_FOOD){g->message="Already full.";return 1;}
        remove_inv(g,i);g->food=min_i(RA_FOOD,g->food+65);g->message="You eat a ration.";
    }else if(item>=RA_KNIFE&&item<=RA_MAUL){g->inventory[i]=g->weapon;g->weapon=item;g->message="Weapon equipped.";}
    else if(item>=RA_CLOTH&&item<=RA_PLATE){g->inventory[i]=g->armor;g->armor=item;g->message="Armor equipped.";}
    else if(item==RA_CORPSE){g->message="Offer remains at an active altar with V.";return 1;}
    else return 0;
    g->menu=RA_CLOSED;tick(g,0);return 1;
}
static int altar(struct ra_game *g,unsigned char k){
    if(k==27||k=='v'||k=='i'){g->menu=RA_CLOSED;return 1;}
    if(k<'1'||k>'3')return 0;
    if(g->player!=g->floor.altar||!g->floor.altar_uses){g->menu=RA_CLOSED;g->message="Altar unavailable.";return 1;}
    unsigned i=0;while(i<g->ni&&g->inventory[i]!=RA_CORPSE)++i;
    if(i==g->ni){g->menu=RA_CLOSED;g->message="You carry no remains.";return 1;}
    if(k=='2'&&g->temper>=3){g->message="Weapon blessing already at its limit.";return 1;}
    if(k=='3'&&g->ward>=4){g->message="Ward already full.";return 1;}
    remove_inv(g,i);--g->floor.altar_uses;++g->sacrifices;
    if(k=='1'){g->hp=min_i(RA_HP,g->hp+14);g->food=min_i(RA_FOOD,g->food+35);g->message="Offering grants renewal.";}
    else if(k=='2'){++g->temper;g->message="Offering strengthens your attacks.";}
    else {g->ward=4;g->message="Offering grants four guarded strikes.";}
    g->menu=RA_CLOSED;tick(g,0);return 1;
}
static int descend(struct ra_game *g){
    if(g->player!=g->floor.exit){g->message="Stand on the stairs.";return 1;}
    if(ra_boss(g)){g->message="Defeat this depth's Warden to unlock the stairs.";return 1;}
    ++g->cleared_sectors;++g->turns;
    if(g->depth==5&&g->sector==ra_levels(g->depth)){g->status=RA_CLEARED;g->message="Archive recovered.";return 1;}
    if(g->sector==ra_levels(g->depth)){++g->depth;g->sector=1;}else ++g->sector;
    generate(g);g->player=g->floor.entry;memset(g->known,0,sizeof g->known);
    g->hp=min_i(RA_HP,g->hp+3);g->food=min_i(RA_FOOD,g->food+12);g->message="New sector. Supplies restored slightly.";reveal(g);return 1;
}
int ra_command(struct ra_game *g,unsigned char k){
    if(g->status!=RA_PLAYING)return 0;
    if(k>='A'&&k<='Z')k=(unsigned char)(k-'A'+'a');
    if(g->menu==RA_INVENTORY||g->menu==RA_DROP)return inventory(g,k);
    if(g->menu==RA_ALTAR)return altar(g,k);
    int dx=0,dy=0,extra=0;
    switch(k){
        case 'h':case 'a':case '4':dx=-1;break;
        case 'l':case 'd':case '6':dx=1;break;
        case 'k':case 'w':case '8':dy=-1;break;
        case 'j':case 's':case '2':dy=1;break;
        case 'y':case '7':dx=-1;dy=-1;break;
        case 'u':case '9':dx=1;dy=-1;break;
        case 'b':case '1':dx=-1;dy=1;break;
        case 'n':case '3':dx=1;dy=1;break;
        case '.':case '5':break;
        case '>':return descend(g);
        case 'i':g->menu=RA_INVENTORY;return 1;
        case 'g':if(pickup(g))tick(g,0);return 1;
        case 'v':
            if(g->player==g->floor.altar&&g->floor.altar_uses)g->menu=RA_ALTAR;
            else g->message="Stand at an active altar (A).";
            return 1;
        default:return 0;
    }
    g->message="You wait.";
    if(dx||dy){
        int p=offset(g->player,dx,dy);
        if(walk(&g->floor,p)&&(!dx||!dy||(walk(&g->floor,offset(g->player,dx,0))&&walk(&g->floor,offset(g->player,0,dy))))){
            int i=enemy_at(&g->floor,p);
            if(i>=0){
                struct ra_enemy *e=&g->floor.enemies[i];extra=g->weapon==RA_MAUL?2:0;
                int damage=max_i(1,ra_attack(g)+(int)rnd(&g->rng,3)-(e->kind==RA_GUARD?1:0));e->hp-=damage;
                if(e->hp<=0){
                    if(e->kind==RA_WARDEN){++g->bosses;g->message="Warden defeated. Stairs unlocked.";}
                    else g->message="Sentinel defeated. Press G to collect remains.";
                    *e=g->floor.enemies[--g->floor.ne];++g->kills;add_item(&g->floor,p,RA_CORPSE);g->player=p;
                }else g->message="You strike the enemy.";
            }else{g->player=p;g->message="You move.";}
        }else g->message="A wall blocks you.";
    }
    collect_coin(g);tick(g,extra);return 1;
}
