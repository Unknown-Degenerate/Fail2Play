#include "tarpit_defense.h"
#include <assert.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>
static void emit(const struct bt_game *g,uint64_t seed,char key,unsigned arg,unsigned cleared,struct bt_attack a){
    uint64_t hash=UINT64_C(14695981039346656037);
    for(unsigned grid=0;grid<2;++grid)
        for(unsigned y=0;y<BT_HEIGHT;++y)for(unsigned x=0;x<BT_WIDTH;++x)
            hash=(hash^(grid?g->bonds[y][x]:g->board[y][x]))*UINT64_C(1099511628211);
    for(unsigned i=0;i<4;++i){
        hash=(hash^(uint64_t)g->active.cells[i].x)*UINT64_C(1099511628211);
        hash=(hash^(uint64_t)g->active.cells[i].y)*UINT64_C(1099511628211);
    }
    for(unsigned i=0;i<BT_KINDS;++i)hash=(hash^g->drawn[i])*UINT64_C(1099511628211);
    printf("%" PRIu64 " %c %u %d %d %u %u %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64
           " %" PRIu64 " %" PRIu64 " %" PRIu64 " %" PRIu64 " %u %d %d %d %u %u %u %u\n",
           seed,key,arg,g->active.x,g->active.y,g->active.kind,g->next_kind,g->state,g->garbage_state,g->rows,g->placed,
           g->versus_rows,g->versus_placed,g->multi_clear_bonus,bt_score(g),g->cascade_bonus,
           g->versus,g->dead,g->last_formation,cleared,a.lines,a.patterns,a.cascade);
    printf("%" PRIu64 "\n",hash);
}
int main(void){
    char line[512],key;
    uint64_t seed,rng=0;
    unsigned arg;
    struct bt_game g;
    while(fgets(line,sizeof line,stdin)){
        assert(sscanf(line,"%" SCNu64 " %c %u",&seed,&key,&arg)==3);
        assert(fgets(line,sizeof line,stdin)); /* Rust reference hash, compared by cmp */
        unsigned cleared=0;struct bt_attack a={0,0,0};
        switch(key){
            case 'I':bt_init(&g,seed);rng=seed;break;
            case 'a':bt_shift(&g,-1,0);break;
            case 'd':bt_shift(&g,1,0);break;
            case 'w':bt_rotate(&g,1);break;
            case 'z':bt_rotate(&g,0);break;
            case 's':cleared=bt_step(&g);break;
            case 'x':cleared=bt_drop(&g);break;
            case 'b':cleared=bt_bot_place(&g,arg,&rng);break;
            case 'v':g.versus=arg!=0;break;
            case 'g':bt_insert_mask(&g,arg);break;
            case 'l':bt_receive(&g,(struct bt_attack){arg,0,0});break;
            case 'p':bt_receive(&g,(struct bt_attack){0,arg,0});break;
            case 'c':bt_receive(&g,(struct bt_attack){0,0,arg});break;
            case 't':a=bt_attacks(&g,arg);break;
            case 'f':
                memset(g.board,0,sizeof g.board);memset(g.bonds,0,sizeof g.bonds);
                for(unsigned y=BT_HEIGHT-arg;y<BT_HEIGHT;++y)memset(g.board[y],8,BT_WIDTH);
                for(unsigned x=0;x<BT_WIDTH;++x)g.board[BT_HEIGHT-arg-1-x%4][x]=1;
                cleared=bt_clear(&g);break;
            default:assert(0);
        }
        emit(&g,seed,key,arg,cleared,a);
    }
    return ferror(stdin)||ferror(stdout);
}
