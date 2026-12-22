#ifndef F2P_ROGUE_H
#define F2P_ROGUE_H
#include <stdint.h>
enum { RA_W=37,RA_H=19,RA_CELLS=RA_W*RA_H,RA_HP=32,RA_FOOD=160,RA_INV=9,RA_ENEMIES=8,RA_ITEMS=32 };
enum ra_item { RA_COIN,RA_POTION,RA_RATION,RA_KNIFE,RA_SABRE,RA_MAUL,RA_CLOTH,RA_VEST,RA_PLATE,RA_CORPSE };
enum ra_kind { RA_SCOUT,RA_GUARD,RA_SPITTER,RA_WARDEN };
enum ra_status { RA_PLAYING,RA_DEAD,RA_CLEARED };
enum ra_menu { RA_CLOSED,RA_INVENTORY,RA_DROP,RA_ALTAR };
struct ra_enemy { int pos,hp,damage,marked;enum ra_kind kind; };
struct ra_ground { int pos;enum ra_item kind; };
struct ra_floor {
    unsigned char tiles[RA_CELLS];
    int entry,exit,altar,altar_uses;
    struct ra_ground items[RA_ITEMS];unsigned ni;
    struct ra_enemy enemies[RA_ENEMIES];unsigned ne;
};
struct ra_game {
    struct ra_floor floor;
    int player,depth,sector,hp,food,temper,ward;
    uint64_t turns,kills,coins,bosses,cleared_sectors,sacrifices,rng;
    unsigned char known[RA_CELLS];
    enum ra_status status;enum ra_menu menu;
    const char *message;
    enum ra_item inventory[RA_INV],weapon,armor;unsigned ni;
};
void ra_init(struct ra_game *,uint64_t);
int ra_command(struct ra_game *,unsigned char);
int ra_levels(int);
int ra_attack(const struct ra_game *);
int ra_defense(const struct ra_game *);
int ra_boss(const struct ra_game *);
uint64_t ra_score(const struct ra_game *);
const char *ra_name(enum ra_item);
char ra_cell(const struct ra_game *,int);
#endif
