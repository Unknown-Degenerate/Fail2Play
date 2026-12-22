// Local solo rules of The Depths; shared SQLite world and leases are Linux-only.
#include "depths.h"
#include <stdlib.h>
#include <string.h>
static int pos(int x,int y){return y*DP_W+x;}
static int safe(int p){return p%DP_W>=1&&p%DP_W<=4&&p/DP_W>=1&&p/DP_W<=3;}
int dp_distance(int a,int b){return abs(a%DP_W-b%DP_W)+abs(a/DP_W-b/DP_W);}
static int neighbor(int p,unsigned d){
    switch(d){
        case 0:return p>=DP_W?p-DP_W:-1;
        case 1:return p%DP_W>0?p-1:-1;
        case 2:return p%DP_W<DP_W-1?p+1:-1;
        default:return p<DP_CELLS-DP_W?p+DP_W:-1;
    }
}
static int walk(const struct dp_game *g,int p,int open){return p>=0&&p<DP_CELLS&&g->floor[p]&&(p!=g->door||open);}
static unsigned rnd(uint64_t *r,unsigned n){
    uint64_t z=(*r+=UINT64_C(0x9e3779b97f4a7c15));
    z=(z^(z>>30))*UINT64_C(0xbf58476d1ce4e5b9);z=(z^(z>>27))*UINT64_C(0x94d049bb133111eb);
    return (unsigned)((z^(z>>31))%n);
}
static unsigned reachable(const struct dp_game *g){
    unsigned char seen[DP_CELLS]={0};int q[DP_CELLS];unsigned head=0,tail=0;
    q[tail++]=pos(1,1);seen[q[0]]=1;
    while(head<tail){int p=q[head++];for(unsigned d=0;d<4;++d){int x=neighbor(p,d);if(walk(g,x,1)&&!seen[x]){seen[x]=1;q[tail++]=x;}}}
    return tail;
}
static int enemy_at(const struct dp_game *g,int p){for(unsigned i=0;i<g->ne;++i)if(g->enemies[i].pos==p)return (int)i;return -1;}
static int occupied(const struct dp_game *g,int p){return p==g->pos||p==g->pet||enemy_at(g,p)>=0;}
int dp_toward(const struct dp_game *g,int start,int target,int mode){
    // mode 0: terrain only; 1: enemy, avoid safe cells; 2: pet, avoid occupants.
    if(start==target||!walk(g,start,g->unlocked)||!walk(g,target,g->unlocked))return -1;
    int q[DP_CELLS],first[DP_CELLS];unsigned char seen[DP_CELLS]={0};
    unsigned head=0,tail=0;q[tail]=start;first[tail++]=-1;seen[start]=1;
    while(head<tail){
        int p=q[head],step=first[head++];
        if(p==target)return step;
        for(unsigned d=0;d<4;++d){
            int n=neighbor(p,d);
            if(!walk(g,n,g->unlocked)||seen[n])continue;
            if(n!=target&&mode&&(occupied(g,n)||(mode==1&&safe(n))))continue;
            seen[n]=1;q[tail]=n;first[tail++]=step<0?n:step;
        }
    }return -1;
}
static int item_at(const struct dp_game *g,int p,enum dp_kind k){for(unsigned i=0;i<g->ni;++i)if(g->items[i].pos==p&&g->items[i].kind==k)return (int)i;return -1;}
static void remove_item(struct dp_game *g,unsigned i){--g->ni;memmove(g->items+i,g->items+i+1,(g->ni-i)*sizeof g->items[0]);}
static void add(struct dp_game *g,int p,enum dp_kind k,int qty){
    if(qty<=0||!walk(g,p,g->unlocked))return;
    int cap=k==DP_FOOD?8:1,i=item_at(g,p,k);
    if(i>=0){qty+=g->items[i].qty;g->items[i].qty=qty>cap?cap:qty;return;}
    if(g->ni>=DP_ITEMS&&k!=DP_FOOD)for(unsigned j=0;j<g->ni;++j)if(g->items[j].kind==DP_FOOD){remove_item(g,j);break;}
    if(g->ni<DP_ITEMS)g->items[g->ni++]=(struct dp_item){p,k,qty>cap?cap:qty};
}
void dp_init(struct dp_game *g,uint64_t seed){
    memset(g,0,sizeof *g);g->seed=seed;
    uint64_t r=seed^UINT64_C(0x9e3779b97f4a7c15);
    g->door=pos(DP_GATE,3+(int)rnd(&r,DP_H-6));g->exit=pos(DP_W-2,DP_H-2);
    g->key_pos=pos(10,4+(int)rnd(&r,DP_H-6));g->blade_pos=pos(11,2+(int)rnd(&r,DP_H-4));g->pet=pos(5,2);
    unsigned count=1;
    for(int y=1;y<DP_H-1;++y)for(int x=1;x<DP_W-1;++x)if(x!=DP_GATE){g->floor[pos(x,y)]=1;++count;}
    g->floor[g->door]=1;
    for(unsigned i=0;i<50;++i){
        int x=1+(int)rnd(&r,DP_W-2),y=1+(int)rnd(&r,DP_H-2),p=pos(x,y);
        if(!g->floor[p]||safe(p)||dp_distance(p,g->door)<=1||p==g->exit||p==g->key_pos||p==g->blade_pos||p==g->pet)continue;
        g->floor[p]=0;if(reachable(g)!=count-1)g->floor[p]=1;else --count;
    }
    int candidates[DP_CELLS],indices[DP_CELLS];unsigned n=0;
    for(int p=0;p<DP_CELLS;++p)if(g->floor[p]&&!safe(p)&&p!=g->door&&dp_distance(p,pos(4,3))>=4&&
        p!=g->exit&&p!=g->key_pos&&p!=g->blade_pos&&p!=g->pet)candidates[n++]=p;
    for(unsigned i=0;i<6;++i){
        unsigned m=0;for(unsigned j=0;j<n;++j)if(i<3?candidates[j]%DP_W>DP_GATE:candidates[j]%DP_W<DP_GATE)indices[m++]=(int)j;
        // Connected floor generator leaves ample space on each side.
        if(!m)break;
        unsigned j=(unsigned)indices[rnd(&r,m)];int p=candidates[j];candidates[j]=candidates[--n];
        g->lairs[i]=p;g->enemies[g->ne++]=(struct dp_enemy){(int)i,p,3};
    }
    g->pos=pos(1,1);g->hp=DP_HP;g->hunger=DP_HUNGER;g->food=3;g->message="Explore the western galleries and unlock the gate.";
    add(g,g->key_pos,DP_KEY,1);add(g,g->blade_pos,DP_BLADE,1);
    add(g,pos(2,3),DP_FOOD,3);add(g,pos(4,3),DP_FOOD,3);add(g,pos(3,2),DP_FOOD,3);
}
static void earn(struct dp_game *g,unsigned n){g->score+=n;if(g->score>1000000000)g->score=1000000000;}
static void replenish(struct dp_game *g){
    int key=0,blade=0;for(unsigned i=0;i<g->ni;++i){key|=g->items[i].kind==DP_KEY;blade|=g->items[i].kind==DP_BLADE;}
    if(!g->unlocked&&!g->key&&!key)add(g,g->key_pos,DP_KEY,1);
    if(g->tick%12)return;
    const int supplies[]={3*DP_W+2,3*DP_W+4};
    for(unsigned i=0;i<2;++i){int p=supplies[i],j=item_at(g,p,DP_FOOD),count=j<0?0:g->items[j].qty;
        if(!count&&g->ni>=DP_ITEMS)for(unsigned k=0;k<g->ni;++k)if(g->items[k].kind==DP_FOOD&&g->items[k].pos!=supplies[0]&&g->items[k].pos!=supplies[1]){remove_item(g,k);break;}
        add(g,p,DP_FOOD,3-count);
    }
    if(!blade&&!g->blade)add(g,g->blade_pos,DP_BLADE,1);
    if(g->tick%24==0)for(int id=0;id<6&&g->ne<6;++id){
        int found=0;for(unsigned j=0;j<g->ne;++j)found|=g->enemies[j].id==id;
        int p=g->lairs[id];if(!found&&walk(g,p,g->unlocked)&&!occupied(g,p)&&dp_distance(g->pos,p)>3){
            g->enemies[g->ne++]=(struct dp_enemy){id,p,3};break;
        }
    }
}
static int move_player(struct dp_game *g,unsigned d){
    int q=neighbor(g->pos,d);
    if(q==g->door&&!g->unlocked){
        if(!g->key){g->message="Locked gate - find a key in the western galleries.";return 0;}
        g->key=0;g->unlocked=1;earn(g,5);g->pos=q;g->message="Gate unlocked.";return 1;
    }
    if(!walk(g,q,g->unlocked)){g->message="Blocked.";return 0;}
    int j=enemy_at(g,q);
    if(j>=0){
        g->enemies[j].hp-=g->blade?2:1;
        if(g->enemies[j].hp<=0){--g->ne;memmove(g->enemies+j,g->enemies+j+1,(g->ne-(unsigned)j)*sizeof g->enemies[0]);
            earn(g,10);add(g,q,DP_FOOD,1);g->message="Foe defeated. Loot dropped.";}
        else g->message="You strike the foe.";
        return 1;
    }
    if(q==g->pet){g->pet=g->pos;g->pos=q;g->message="The pet steps aside.";return 1;}
    g->pos=q;g->message="Moved.";return 1;
}
static int pick(struct dp_game *g){
    int got=0;
    for(unsigned i=0;i<g->ni;){
        struct dp_item *a=&g->items[i];if(a->pos!=g->pos){++i;continue;}
        int n=a->kind==DP_FOOD?(8-g->food<a->qty?8-g->food:a->qty):a->kind==DP_KEY?!g->key:!g->blade;
        if(n>0){
            if(a->kind==DP_FOOD)g->food+=n;else if(a->kind==DP_KEY)g->key=1;else g->blade=1;
            a->qty-=n;got=1;
        }if(!a->qty)remove_item(g,i);else ++i;
    }g->message=got?"Loot collected.":"Nothing you can carry here.";return got;
}
static void enemy_turn(struct dp_game *g){
    if(safe(g->pos))return;
    int best=-1,dist=7;
    for(unsigned j=0;j<g->ne;++j){int d=dp_distance(g->enemies[j].pos,g->pos);
        if(d<dist||(d==dist&&best>=0&&g->enemies[j].id<g->enemies[best].id)){best=(int)j;dist=d;}}
    if(best<0)return;
    if(dist==1){if(g->tick%2==0){--g->hp;g->warning="A foe hits you!";}else g->warning="A foe prepares to strike.";return;}
    int q=dp_toward(g,g->enemies[best].pos,g->pos,1);if(q>=0&&q!=g->pos&&!occupied(g,q)&&!safe(q))g->enemies[best].pos=q;
}
int dp_command(struct dp_game *g,unsigned char k){
    if(g->end!=DP_PLAYING)return 0;
    if(k>='A'&&k<='Z')k=(unsigned char)(k-'A'+'a');
    if(k=='i'){g->inventory=!g->inventory;g->who=0;return 1;}
    if(k==27){g->inventory=g->who=0;return 1;}
    if(k=='?'){g->inventory=0;g->who=!g->who;return 1;}
    if(g->inventory){if(k=='1')k='e';else if(k=='2')k='f';else if(k!='e'&&k!='f')return 0;}
    int spent=0;g->warning=NULL;
    switch(k){
        case 'w':case 'k':spent=move_player(g,0);break;
        case 'a':case 'h':spent=move_player(g,1);break;
        case 'd':case 'l':spent=move_player(g,2);break;
        case 's':case 'j':spent=move_player(g,3);break;
        case '.':spent=1;g->message="Waited.";break;
        case 'g':spent=pick(g);break;
        case 'e':
            if(g->food){--g->food;g->hunger+=24;if(g->hunger>DP_HUNGER)g->hunger=DP_HUNGER;
                g->hp+=4;if(g->hp>DP_HP)g->hp=DP_HP;spent=1;g->message="Ate a ration.";}
            else g->message="No food. Pick up rations with G.";
            break;
        case 'f':
            if(!g->food)g->message="No food. Pick up rations with G.";
            else if(dp_distance(g->pos,g->pet)==1){--g->food;g->owner=1;spent=1;g->message="The pet follows you.";}
            else g->message="Stand next to the pet to feed it.";
            break;
        case '>':
            if(g->pos==g->exit&&g->unlocked){++g->tick;earn(g,25);g->end=DP_ESCAPED;g->message="Expedition completed.";}
            else g->message="Find the exit beyond the gate.";
            return 1;
        default:return 0;
    }
    if(!spent)return 1;
    ++g->tick;if(g->tick%3==0&&g->hunger)--g->hunger;
    if(!g->hunger){--g->hp;g->warning="Starving!";}else if(g->hunger<=8)g->warning="Hungry - press I or E to eat.";
    if(g->hp>0)enemy_turn(g);
    if(g->hp<=0){g->hp=0;g->end=DP_DEAD;g->message="You died.";return 1;}
    if(g->owner&&dp_distance(g->pet,g->pos)>1){int q=dp_toward(g,g->pet,g->pos,2);if(q>=0&&q!=g->pos&&!occupied(g,q))g->pet=q;}
    replenish(g);return 1;
}
char dp_glyph(const struct dp_game *g,int p){
    if(p==g->pos)return '@';
    if(p==g->pet)return 'p';
    if(enemy_at(g,p)>=0)return 'g';
    if(!g->floor[p])return '#';
    if(p==g->door&&!g->unlocked)return '+';
    if(item_at(g,p,DP_KEY)>=0)return '?';
    if(item_at(g,p,DP_BLADE)>=0)return ')';
    if(item_at(g,p,DP_FOOD)>=0)return '!';
    if(p==g->exit)return '>';
    return '.';
}
