#ifndef F2P_INVADERS_H
#define F2P_INVADERS_H
#include <stdint.h>
enum { IV_W=39, IV_H=15, IV_Y=14, IV_WAVES=30, IV_SHOTS=16, IV_ENEMIES=32, IV_FRAME_MS=100 };
enum iv_phase { IV_PLAYING,IV_WON,IV_LOST };
enum iv_kind { IV_SCOUT,IV_GUARD,IV_RELAY,IV_BOMBER,IV_VEIL,IV_TRACKER,IV_MOTHER,IV_COMMAND };
enum iv_payload { IV_BOLT,IV_BLAST,IV_HOMING };
enum iv_event { IV_NONE,IV_HIT,IV_BREACH,IV_WAVE,IV_PULSE,IV_REPAIR,IV_BOSS };
struct iv_enemy { int x,y,hp;enum iv_kind kind; };
struct iv_shot { int x,y;enum iv_payload payload; };
struct iv_courier { int active,x,y,dir,dive;unsigned age; };
struct iv_action { int direction,fire,pulse; };
struct iv_game {
    int x,lives,wave,cleared,pulses;
    uint64_t score,moves,fired,tick,wave_tick,seed,move_clock;
    enum iv_phase phase;enum iv_event event;
    int dir,cooldown,invulnerable;
    struct iv_enemy enemies[IV_ENEMIES];
    struct iv_shot friendly[IV_SHOTS],hostile[IV_SHOTS];
    unsigned ne,nf,nh,initial;
    struct iv_courier courier;
    unsigned char shields[IV_H][IV_W];
};
void iv_init(struct iv_game *,uint64_t);
void iv_setup(struct iv_game *);
void iv_step(struct iv_game *,struct iv_action);
int iv_ready(const struct iv_game *);
unsigned iv_health(const struct iv_game *);
const struct iv_enemy *iv_boss(const struct iv_game *);
const char *iv_chapter(const struct iv_game *);
const char *iv_boss_title(const struct iv_game *);
char iv_glyph(const struct iv_game *,int,int);
#endif
