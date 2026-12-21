#ifndef F2P_BRICKS_H
#define F2P_BRICKS_H
#include <stdint.h>
enum { BB_WIDTH=60, BB_HEIGHT=18, BB_PADDLE_Y=16, BB_FRAME_MS=33,
       BB_COLS=12, BB_ROWS=6, BB_BALLS=6, BB_DROPS=12, BB_STEEL=4 };
enum bb_phase { BB_SERVE, BB_PLAYING, BB_LOST };
enum bb_power { BB_WIDE, BB_SLOW, BB_LIFE, BB_MULTI, BB_CHARGE, BB_LASER };
struct bb_ball { float x,y,vx,vy; int active; };
struct bb_drop { int x; float y; enum bb_power power; int active; };
struct bb_packet { float x,y; int active; };
struct bb_boss {
    int active;
    uint16_t hp,ticks;
    float x,dx;
    unsigned invulnerable;
    struct bb_packet packets[6];
};
struct bb_game {
    unsigned char bricks[BB_COLS*BB_ROWS];
    struct bb_ball balls[BB_BALLS];
    struct bb_drop drops[BB_DROPS];
    struct bb_boss boss;
    uint16_t level;
    unsigned lives,remaining;
    uint64_t score;
    float paddle;
    enum bb_phase phase;
    int paused,glide,direction;
    unsigned hold,wide,slow,combo;
    uint32_t rng;
    unsigned charges,lasers,charging,laser_cooldown,flash_ticks;
    int flash[2];
};
struct bb_actions { int direction, launch, pause, stop, glide, charge, laser; };
void bb_init(struct bb_game *g,uint32_t seed);
void bb_load(struct bb_game *g);
void bb_tick(struct bb_game *g);
void bb_apply(struct bb_game *g,struct bb_actions a);
void bb_move(struct bb_game *g,int direction);
void bb_stop(struct bb_game *g);
void bb_launch(struct bb_game *g);
void bb_charge(struct bb_game *g);
void bb_laser(struct bb_game *g);
int bb_open(const struct bb_boss *b);
int bb_paddle_col(const struct bb_game *g);
unsigned bb_count(const struct bb_game *g);
int bb_covered(const struct bb_game *g,int x);
const char *bb_title(const struct bb_game *g);
char bb_glyph(const struct bb_game *g,int x,int y);
#endif
