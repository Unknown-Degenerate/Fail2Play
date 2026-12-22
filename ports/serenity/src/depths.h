#ifndef F2P_DEPTHS_H
#define F2P_DEPTHS_H
#include <stdint.h>
enum { DP_W=29,DP_H=15,DP_CELLS=DP_W*DP_H,DP_GATE=14,DP_HP=12,DP_HUNGER=40,DP_ITEMS=96 };
enum dp_kind { DP_FOOD,DP_KEY,DP_BLADE };
enum dp_end { DP_PLAYING,DP_DEAD,DP_ESCAPED };
struct dp_enemy { int id,pos,hp; };
struct dp_item { int pos;enum dp_kind kind;int qty; };
struct dp_game {
    unsigned char floor[DP_CELLS];
    int door,exit,key_pos,blade_pos,pet,lairs[6];
    int pos,hp,hunger,food,key,blade,unlocked,owner,inventory,who;
    uint64_t tick,score,seed;
    struct dp_enemy enemies[6];unsigned ne;
    struct dp_item items[DP_ITEMS];unsigned ni;
    enum dp_end end;
    const char *message,*warning;
};
void dp_init(struct dp_game *,uint64_t);
int dp_command(struct dp_game *,unsigned char);
char dp_glyph(const struct dp_game *,int);
int dp_toward(const struct dp_game *,int,int,int);
int dp_distance(int,int);
#endif
