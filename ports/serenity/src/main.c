// Experimental local-only C port for SerenityOS and legacy NT. Not an SSH session wrapper.
#ifdef _WIN32
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0502
#endif
#else
#define _POSIX_C_SOURCE 200809L
#endif
#include "paddle.h"
#include "counter.h"
#include "crossing.h"
#include "tarpit.h"
#include "tarpit_defense.h"
#include "bricks.h"
#include <errno.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#else
#include <poll.h>
#include <signal.h>
#include <termios.h>
#include <unistd.h>
#endif

/* Palette entry zero restores the user's ordinary console attributes.
   Entries 1..7 match I,J,L,O,S,T,Z, 8 is garbage, 9 a defensive notice. */
enum { TARPIT_NOTICE = BT_GARBAGE + 1 };
static unsigned active_color;
#ifdef _WIN32
static HANDLE input, output;
static WORD saved_attributes;
static int attributes_saved;
static DWORD saved_mode;
static int raw;
static volatile LONG stopping;
static BOOL WINAPI stop(DWORD event) {
    if (event != CTRL_C_EVENT && event != CTRL_BREAK_EVENT) return FALSE;
    InterlockedExchange(&stopping, 1);
    return TRUE;
}
static int tarpit_color(unsigned kind) {
    // The classic NT console has 16 colours; dark yellow is the orange approximation.
    static const WORD palette[BT_KINDS+1] = {
        BACKGROUND_GREEN|BACKGROUND_BLUE|BACKGROUND_INTENSITY, // I cyan
        BACKGROUND_BLUE|BACKGROUND_INTENSITY,                  // J blue
        BACKGROUND_RED|BACKGROUND_GREEN,                     // L orange
        BACKGROUND_RED|BACKGROUND_GREEN|BACKGROUND_INTENSITY,// O yellow
        BACKGROUND_GREEN|BACKGROUND_INTENSITY,               // S green
        BACKGROUND_RED|BACKGROUND_BLUE|BACKGROUND_INTENSITY,  // T purple
        BACKGROUND_RED|BACKGROUND_INTENSITY,                  // Z red
        BACKGROUND_RED|BACKGROUND_GREEN|BACKGROUND_BLUE       // garbage gray
    };
    if (kind == active_color) return 0;
    WORD attr = saved_attributes;
    if (kind > 0 && kind <= BT_GARBAGE)
        attr = (WORD)((saved_attributes & 0x000f) | palette[kind-1]);
    else if (kind == TARPIT_NOTICE)
        attr = (WORD)((saved_attributes & 0x00f0) | FOREGROUND_RED | FOREGROUND_INTENSITY);
    // stdout may buffer even on the console. Commit characters in the old
    // attributes before changing them; only distinct colours incur a call.
    if (fflush(stdout) == EOF || !SetConsoleTextAttribute(output, attr)) return -1;
    active_color=kind;
    return 0;
}
static void restore(void) {
    if (attributes_saved) {
        (void)fflush(stdout);
        (void)SetConsoleTextAttribute(output, saved_attributes);
        active_color=0;
        attributes_saved=0;
    }
    if (raw) { (void)SetConsoleMode(input, saved_mode); raw = 0; }
}
static int terminal_enter(void) {
    input = GetStdHandle(STD_INPUT_HANDLE);
    output = GetStdHandle(STD_OUTPUT_HANDLE);
    DWORD mode;
    CONSOLE_SCREEN_BUFFER_INFO info;
    if (!GetConsoleMode(input, &saved_mode) || !GetConsoleMode(output, &mode) ||
        !GetConsoleScreenBufferInfo(output, &info)) return -1;
    saved_attributes=info.wAttributes;
    attributes_saved=1;
    if (atexit(restore) != 0 || !SetConsoleCtrlHandler(stop, TRUE)) return -1;
    mode = (saved_mode | ENABLE_EXTENDED_FLAGS) &
        ~(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT | ENABLE_QUICK_EDIT_MODE);
    if (!SetConsoleMode(input, mode)) return -1;
    raw = 1;
    return 0;
}
static int is_interactive(void) { return 1; }
static int should_stop(void) { return InterlockedCompareExchange(&stopping, 0, 0) != 0; }
static int64_t milliseconds(void) {
    static DWORD last;
    static uint64_t elapsed;
    static int initialized;
    DWORD now = GetTickCount();
    if (initialized) elapsed += (DWORD)(now-last);
    last = now;
    initialized = 1;
    return (int64_t)elapsed;
}
static int screen_clear(void) {
    CONSOLE_SCREEN_BUFFER_INFO info;
    if (!GetConsoleScreenBufferInfo(output, &info)) return -1;
    if (info.srWindow.Right < info.srWindow.Left || info.srWindow.Bottom < info.srWindow.Top) return -1;
    DWORD width = (DWORD)(info.srWindow.Right - info.srWindow.Left + 1), count;
    COORD point = {info.srWindow.Left, info.srWindow.Top};
    if (fflush(stdout) == EOF) return -1;
    for (int y = info.srWindow.Top; y <= info.srWindow.Bottom; ++y) {
        point.Y = (SHORT)y;
        if (!FillConsoleOutputCharacterA(output, ' ', width, point, &count) || count != width) return -1;
        if (!FillConsoleOutputAttribute(output, info.wAttributes, width, point, &count) || count != width) return -1;
    }
    point.Y = info.srWindow.Top;
    return SetConsoleCursorPosition(output, point) ? 0 : -1;
}
#else
static struct termios saved;
static int raw;
static volatile sig_atomic_t stopping;
static void stop(int sig) { (void)sig; stopping = 1; }
static int tarpit_color(unsigned kind) {
    // Match the original Rust renderer's xterm palette using background
    // spaces, which avoids relying on Unicode block glyphs or fonts.
    static const unsigned palette[BT_KINDS+1]={45,69,215,222,77,141,203,245};
    if (kind==active_color) return 0;
    int result;
    if (!kind) result=fputs("\033[0m",stdout);
    else if (kind==TARPIT_NOTICE) result=fputs("\033[1;91m",stdout);
    else result=printf("\033[48;5;%um",palette[kind-1]);
    if (result<0)return -1;
    active_color=kind;
    return 0;
}
static void restore(void) {
    if(active_color){(void)tarpit_color(0);(void)fflush(stdout);}
    if (raw) { (void)tcsetattr(STDIN_FILENO, TCSANOW, &saved); raw = 0; }
}
static int terminal_enter(void) {
    if (!isatty(STDIN_FILENO)) return 0;
    if (tcgetattr(STDIN_FILENO, &saved) != 0) return -1;
    struct termios mode = saved;
    mode.c_lflag &= (tcflag_t)~(ICANON|ECHO|ISIG|IEXTEN);
    mode.c_iflag &= (tcflag_t)~(IXON|IXOFF|ICRNL|INLCR|IGNCR);
    mode.c_cc[VMIN] = 1;
    mode.c_cc[VTIME] = 0;
    if (atexit(restore) != 0) return -1;
    if (tcsetattr(STDIN_FILENO, TCSANOW, &mode) != 0) return -1;
    raw = 1;
    return 0;
}
static int64_t milliseconds(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) return -1;
    return (int64_t)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}
static int is_interactive(void) { return isatty(STDOUT_FILENO); }
static int should_stop(void) { return stopping != 0; }
static int screen_clear(void) { return fputs("\033[2J\033[H", stdout) == EOF ? -1 : 0; }
#endif
static int draw_paddle(const struct paddle_game *g, int interactive) {
    if (interactive && screen_clear() < 0) return -1;
    printf("PACKET PADDLE\nSOLO | YOU LEFT | AI RIGHT\n"
           "LEFT %u : %u RIGHT | FIRST TO %d | SCORE %" PRIu64 "\n"
           "PADDLE ROW %d | LEFT ROW %d | RIGHT ROW %d\n",
           g->points[LEFT], g->points[RIGHT], PADDLE_TARGET, paddle_score(g, LEFT),
           g->paddles[LEFT]+1, g->paddles[LEFT]+1, g->paddles[RIGHT]+1);
    enum side winner = paddle_winner(g);
    if (winner != NO_WINNER) printf("%s | FINAL RALLY %u\n", winner == LEFT ? "YOU WIN" : "YOU LOSE", (unsigned)g->rally);
    else if (g->serve) printf("SERVE %u | RALLY %u\n", g->serve, (unsigned)g->rally);
    else printf("RALLY %u | RETURNS %u\n", (unsigned)g->rally, (unsigned)g->returns[LEFT]);
    puts("+------------------------------------+");
    for (int y = 0; y < PADDLE_HEIGHT; ++y) {
        putchar('|');
        for (int x = 0; x < PADDLE_WIDTH; ++x) {
            if (x == g->x && y == g->y) putchar('o');
            else if (x == 0 && abs(y-g->paddles[LEFT]) <= PADDLE_HALF) putchar('#');
            else if (x == PADDLE_WIDTH-1 && abs(y-g->paddles[RIGHT]) <= PADDLE_HALF) putchar('#');
            else putchar(x == PADDLE_WIDTH/2 ? '.' : ' ');
        }
        puts("|");
    }
    puts("+------------------------------------+\nW/S  K/J  8/2  UP/DOWN  MOVE | Q QUIT");
    return fflush(stdout) == EOF || ferror(stdout) ? -1 : 0;
}
enum game_id { GAME_PADDLE, GAME_COUNTER, GAME_CROSSING, GAME_TARPIT, GAME_BRICKS };
static const char *const game_names[] = {"packet-paddle", "the-counter", "packet-crossing", "block-tarpit", "brute-force-bricks"};
struct keys { unsigned escape, parameters; struct bb_actions bricks; };

static int key(unsigned char byte, struct keys *keys, enum game_id game, enum move *move) {
    if (byte == 'q' || byte == 'Q' || byte == 3) return 1;
    if (byte == 27) { keys->escape = 1; keys->parameters = 0; return 0; }
    if (keys->escape == 1) {
        keys->escape = byte == '[' ? 2U : byte == 'O' ? 3U : 0U;
        if (keys->escape) return 0;
    } else if (keys->escape >= 2) {
        if (keys->escape == 2 && byte >= '0' && byte <= '?') {
            if (++keys->parameters >= 8) keys->escape = 0;
            return 0;
        }
        int ss3 = keys->escape == 3;
        keys->escape = 0;
        switch (byte) {
            case 'A': *move = MOVE_UP; break;
            case 'B': *move = MOVE_DOWN; break;
            case 'C': *move = MOVE_RIGHT; break;
            case 'D': *move = MOVE_LEFT; break;
            case 'x': if (ss3 && game!=GAME_BRICKS) *move = MOVE_UP; break;
            case 'r': if (ss3 && game!=GAME_BRICKS) *move = MOVE_DOWN; break;
            case 't': if (ss3) *move = MOVE_LEFT; break;
            case 'v': if (ss3) *move = MOVE_RIGHT; break;
        }
        return 0;
    }
    if(game==GAME_BRICKS){
        switch(byte){
            case 'a':case 'A':case 'h':case 'H':case '4':*move=MOVE_LEFT;break;
            case 'd':case 'D':case 'l':case 'L':case '6':*move=MOVE_RIGHT;break;
            case ' ':*move=MOVE_UP;break;
            case 's':case 'S':*move=MOVE_DOWN;break;
            case 'p':case 'P':*move=MOVE_PAUSE;break;
            case 'g':case 'G':*move=MOVE_GLIDE;break;
            case 'c':case 'C':*move=MOVE_CHARGE;break;
            case 'f':case 'F':*move=MOVE_LASER;break;
        }
        return 0;
    }
    switch (byte) {
        case 'w': case 'W': case 'k': case 'K': case '8': *move = MOVE_UP; break;
        case 's': case 'S': case 'j': case 'J': case '2': *move = MOVE_DOWN; break;
        case 'a': case 'A': case 'h': case 'H': case '4': *move = MOVE_LEFT; break;
        case 'd': case 'D': case 'l': case 'L': case '6': *move = MOVE_RIGHT; break;
        case ' ': case '.': case '5': *move = MOVE_WAIT; break;
        case 'r': case 'R': *move = MOVE_RESET; break;
        case 'z': case 'Z': *move = MOVE_CCW; break;
        case 'x': case 'X': *move = MOVE_DROP; break;
    }
    return 0;
}
// Timed games keep the last valid move per tick. Counter keeps each action
// in order instead of losing queued puzzle moves during a timed frame.
static int accept(enum game_id game, enum move candidate, enum move *move,struct keys *keys) {
    if(game==GAME_BRICKS){
        struct bb_actions *a=&keys->bricks;
        switch(candidate){
            case MOVE_LEFT: case MOVE_RIGHT:a->direction=candidate==MOVE_LEFT?-1:1;a->stop=0;break;
            case MOVE_UP:a->launch=1;break;
            case MOVE_DOWN:a->stop=1;a->direction=0;break;
            case MOVE_PAUSE:a->pause=!a->pause;break;
            case MOVE_GLIDE:a->glide=!a->glide;break;
            case MOVE_CHARGE:a->charge=1;break;
            case MOVE_LASER:a->laser=1;break;
            default:break;
        }
        return 0;
    }
    if (candidate == MOVE_NONE) return 0;
    if (game == GAME_PADDLE && candidate != MOVE_UP && candidate != MOVE_DOWN) return 0;
    if (game == GAME_CROSSING && (candidate == MOVE_RESET || candidate == MOVE_CCW || candidate == MOVE_DROP)) return 0;
    if (game == GAME_COUNTER && (candidate == MOVE_WAIT || candidate == MOVE_CCW || candidate == MOVE_DROP)) return 0;
    if (game == GAME_TARPIT) {
        if (candidate == MOVE_RESET) return 0;
        if (candidate == MOVE_WAIT) candidate = MOVE_DROP;
    }
    *move = candidate;
    return game == GAME_COUNTER || game == GAME_TARPIT;
}
#ifdef _WIN32
static int collect(int64_t deadline, struct keys *keys, enum game_id game, enum move *move) {
    unsigned count = 0;
    while (!should_stop()) {
        int64_t now = milliseconds();
        if (now >= deadline) return 0;
        DWORD timeout = (DWORD)(deadline-now);
        if (count >= 64) { Sleep(timeout); continue; }
        DWORD wait = WaitForSingleObject(input, timeout);
        if (wait == WAIT_TIMEOUT) return 0;
        if (wait != WAIT_OBJECT_0) return -1;
        INPUT_RECORD record;
        DWORD read;
        if (!ReadConsoleInputW(input, &record, 1, &read) || read != 1) return -1;
        ++count;
        if (record.EventType != KEY_EVENT || !record.Event.KeyEvent.bKeyDown) continue;
        KEY_EVENT_RECORD event = record.Event.KeyEvent;
        enum move candidate = MOVE_NONE;
        if (event.wVirtualKeyCode == VK_UP) candidate = MOVE_UP;
        else if (event.wVirtualKeyCode == VK_DOWN) candidate = MOVE_DOWN;
        else if (event.wVirtualKeyCode == VK_LEFT) candidate = MOVE_LEFT;
        else if (event.wVirtualKeyCode == VK_RIGHT) candidate = MOVE_RIGHT;
        else if (event.wVirtualKeyCode == 'C' &&
                 (event.dwControlKeyState & (LEFT_CTRL_PRESSED|RIGHT_CTRL_PRESSED))) return 1;
        else if (event.uChar.UnicodeChar > 0 && event.uChar.UnicodeChar <= 127 &&
                 key((unsigned char)event.uChar.UnicodeChar, keys, game, &candidate)) return 1;
        if (accept(game, candidate, move, keys)) return 0;
    }
    return 1;
}
#else
static int collect(int64_t deadline, struct keys *keys, enum game_id game, enum move *move) {
    unsigned count = 0;
    while (!should_stop()) {
        int64_t now = milliseconds();
        if (now < 0) return -1;
        if (now >= deadline) return 0;
        int timeout = (int)(deadline - now);
        if (count >= 64) {
            if (poll(NULL, 0, timeout) < 0 && errno != EINTR) return -1;
            continue;
        }
        struct pollfd pfd = { .fd = STDIN_FILENO, .events = POLLIN };
        int status = poll(&pfd, 1, timeout);
        if (status < 0) { if (errno == EINTR) continue; return -1; }
        if (status == 0) return 0;
        if (!(pfd.revents & POLLIN)) return 1;
        unsigned char byte;
        ssize_t amount = read(STDIN_FILENO, &byte, 1);
        if (amount < 0 && errno == EINTR) continue;
        if (amount <= 0) return amount == 0 ? 1 : -1;
        ++count;
        enum move candidate = MOVE_NONE;
        if (key(byte, keys, game, &candidate)) return 1;
        if (accept(game, candidate, move, keys)) return 0;
    }
    return 1;
}
#endif
static int finish(uint64_t score, int complete) {
    restore();
    printf("%s - SESSION CLOSED | Score %" PRIu64 "\n",
           complete ? "CHALLENGE COMPLETE" : "ACCESS DENIED", score);
    return fflush(stdout) == EOF ? 1 : 0;
}

static int run_paddle(int interactive) {
    struct paddle_game g;
    paddle_init(&g);
    uint64_t score = 0;
    int64_t opened = milliseconds(), restart = 0;
    struct keys keys = {0};
    if (opened < 0 || draw_paddle(&g, interactive) < 0) return 1;
    while (!should_stop()) {
        int64_t now = milliseconds();
        if (now < 0) return 1;
        if (now - opened >= 30*60*1000) break;
        enum move move = MOVE_NONE;
        int status = collect(now+100, &keys, GAME_PADDLE, &move);
        if (status < 0) return 1;
        if (status > 0) break;
        if (restart) {
            now = milliseconds();
            if (now < 0) return 1;
            if (now < restart) continue;
            paddle_init(&g);
            restart = 0;
        } else {
            paddle_move(&g, LEFT, move == MOVE_UP ? -1 : move == MOVE_DOWN ? 1 : 0);
            paddle_ai(&g);
            paddle_tick(&g);
            uint64_t current = paddle_score(&g, LEFT);
            if (current > score) score = current;
            if (paddle_winner(&g) != NO_WINNER) {
                now = milliseconds();
                if (now < 0) return 1;
                restart = now+1000;
            }
        }
        if (draw_paddle(&g, interactive) < 0) return 1;
    }
    return finish(score, 0);
}
static int draw_counter(const struct counter_game *g, unsigned step, uint64_t moves,
                        uint64_t score, const char *message, int interactive) {
    if (interactive && screen_clear() < 0) return -1;
    printf("THE COUNTER | SOLO | LEVEL %u/%d | SIZE %ux%u\n", step+1, COUNTER_LEVELS, g->width, g->height);
    printf("CRATES ON TARGETS %u/%u | MOVES %" PRIu64 " | SCORE %" PRIu64 "\n",
           counter_covered(g), g->crates, moves, score);
    for (unsigned y = 0; y < g->height; ++y) {
        for (unsigned x = 0; x < g->width; ++x) putchar(counter_glyph(g, y*g->width+x));
        putchar('\n');
    }
    puts("@ YOU  $ CRATE  o TARGET  * CRATE ON TARGET");
    puts("WASD/HJKL/ARROWS MOVE & PUSH | R RESET | Q QUIT");
    puts(message);
    return fflush(stdout) == EOF || ferror(stdout) ? -1 : 0;
}
static int delay_ms(unsigned ms) {
#ifdef _WIN32
    Sleep(ms);
    return 0;
#else
    return poll(NULL, 0, (int)ms) < 0 && errno != EINTR ? -1 : 0;
#endif
}
static int run_counter(int interactive) {
    struct counter_game g;
    unsigned order[COUNTER_LEVELS], step = 0, best = 0;
    uint64_t moves = 0, previous = 0;
    struct keys keys = {0};
    counter_order(order);
    if (counter_load(&g, order[step]) < 0) return 1;
    int64_t opened = milliseconds();
    if (opened < 0 || draw_counter(&g, step, moves, 0, "Push every crate onto a target.", interactive) < 0) return 1;
    while (!should_stop()) {
        int64_t now = milliseconds();
        if (now < 0) return 1;
        if (now-opened >= 30*60*1000) break;
        enum move move = MOVE_NONE;
        int status = collect(now+100, &keys, GAME_COUNTER, &move);
        if (status < 0) return 1;
        if (status > 0) break;
        if (move == MOVE_NONE) continue;
        const char *message = "Blocked.";
        if (move == MOVE_RESET) {
            if (counter_load(&g, order[step]) < 0) return 1;
            message = "Room reset.";
        } else {
            int result = counter_move(&g, move);
            if (result) { ++moves; message = result == 2 ? "Crate moved." : "Moved."; }
            if (result == 2 && counter_covered(&g) > best) best = counter_covered(&g);
        }
        if (counter_covered(&g) == g.crates) {
            previous += best;
            best = 0;
            if (step+1 == COUNTER_LEVELS) {
                if (draw_counter(&g, step, moves, previous, "Campaign complete.", interactive) < 0) return 1;
                return finish(previous, 1);
            }
            ++step;
            if (counter_load(&g, order[step]) < 0) return 1;
            message = "Level complete - next level loaded.";
        }
        if (draw_counter(&g, step, moves, previous+best, message, interactive) < 0 ||
            delay_ms(75) < 0) return 1;
    }
    return finish(previous+best, 0);
}
static int draw_crossing(const struct cross_game *g, const char *message, int interactive) {
    if (interactive && screen_clear() < 0) return -1;
    printf("PACKET CROSSING\nSTAGE %u/%d %s | LIVES %u | SCORE %" PRIu64 "\n",
           g->stage, CROSS_STAGES, cross_title(g), g->lives, g->score);
    printf("ROW %u | COL %u | MOVES %" PRIu64 " | DELIVERED %u\n",
           g->y+1, g->x+1, g->moves, g->delivered);
    puts("+---------------------------------+");
    for (unsigned y = 0; y < CROSS_HEIGHT; ++y) {
        putchar('|');
        for (unsigned x = 0; x < CROSS_WIDTH; ++x)
            putchar(x == g->x && y == g->y ? '@' : cross_glyph(g,x,y));
        puts("|");
    }
    puts("+---------------------------------+");
    puts("@ YOU G GATE = RELAY <> TRAFFIC ~ WATER [] RAFTS # WALL");
    puts("WASD/HJKL/ARROWS/NUMPAD MOVE | SPACE WAIT | Q QUIT");
    puts(message);
    return fflush(stdout) == EOF || ferror(stdout) ? -1 : 0;
}
static int run_crossing(int interactive) {
    struct cross_game g;
    int64_t opened = milliseconds(), last_input = opened;
    if (opened < 0) return 1;
    cross_init(&g, (uint64_t)time(NULL) ^ (uint64_t)opened);
    struct keys keys = {0};
    const char *message = "Reach the gate; avoid traffic and ride rafts across water.";
    if (draw_crossing(&g, message, interactive) < 0) return 1;
    while (!should_stop() && g.phase == CROSS_PLAYING) {
        int64_t now = milliseconds();
        if (now < 0) return 1;
        if (now-opened >= 30*60*1000) break;
        enum move move = MOVE_NONE;
        int status = collect(now+100, &keys, GAME_CROSSING, &move);
        if (status < 0) return 1;
        if (status > 0) break;
        now = milliseconds();
        if (now < 0) return 1;
        if (move != MOVE_NONE) last_input = now;
        if (now-last_input >= 300*1000 || now-opened >= 30*60*1000) break;
        cross_step(&g, move);
        switch (g.event) {
            case CROSS_TRAFFIC: message = "Traffic collision! Packet lost."; break;
            case CROSS_DROWNED: message = "Packet lost in the water. Ride a raft!"; break;
            case CROSS_SWEPT: message = "Current swept packet off the board!"; break;
            case CROSS_CHECKPOINT: message = "Relay checkpoint established."; break;
            case CROSS_DELIVERY: message = "Packet delivered. Next crossing."; break;
            default: break;
        }
        if (g.phase == CROSS_WON) message = "CHALLENGE COMPLETE";
        if (g.phase == CROSS_LOST) message = "NO LIVES LEFT";
        if (draw_crossing(&g, message, interactive) < 0) return 1;
    }
    return finish(g.score, g.phase == CROSS_WON);
}

static int tarpit_has_color(int interactive) {
    if(!interactive || getenv("NO_COLOR"))return 0;
#ifndef _WIN32
    const char *term=getenv("TERM");
    if(term && strcmp(term,"dumb")==0)return 0;
#endif
    return 1;
}
static int tarpit_cell(unsigned kind, int falling,int color) {
    if(color){
        if(tarpit_color(kind)<0)return -1;
        // Adjacent two-column tiles are visually solid on both consoles.
        return fputs("  ",stdout)==EOF?-1:0;
    }
    char c = !kind ? ' ' : kind == BT_GARBAGE ? '#' : falling ? '@' : bt_names[kind-1];
    if(putchar(c)==EOF||putchar(c)==EOF)return -1;
    return 0;
}
static int tarpit_well(const struct bt_game *g,unsigned y,int color) {
    putchar('|');
    for(unsigned x=0;x<BT_WIDTH;++x) {
        int falling;
        unsigned kind=bt_cell_at(g,x,y,&falling);
        if(tarpit_cell(kind,falling,color)<0)return -1;
    }
    if(color&&tarpit_color(0)<0)return -1;
    putchar('|');
    return 0;
}
static int tarpit_preview(unsigned kind,unsigned y,int color){
    fputs("        ",stdout);
    for(unsigned x=0;x<4;++x){
        unsigned present=0;
        for(unsigned i=0;i<4;++i)
            if(bt_shapes[kind][i].x==(int)x&&bt_shapes[kind][i].y==(int)y)present=kind+1;
        if(tarpit_cell(present,0,color)<0)return -1;
    }
    if(color&&tarpit_color(0)<0)return -1;
    fputs("         ",stdout);
    return 0;
}
static int draw_tarpit(const struct bt_game *g,const struct bt_defense *d,uint64_t now,int interactive) {
    int color=tarpit_has_color(interactive);
    if(interactive && screen_clear()<0)return -1;
    puts("ACCESS VERIFICATION");
    printf("2000 rows for release | ELAPSED %5" PRIu64 "s",now/1000);
    if(g->cascade_bonus)printf(" | CASCADE +%u",g->cascade_bonus);
    putchar('\n');
    int duel=d->tier!=0,paused=bt_defense_paused(d,now);
    if(duel && !paused)printf("DUEL ACTIVE // SCORE x2 | ADH-D-DoS%s\n",
                             g->attack_received?" | INCOMING":"");
    else if(duel)puts("DUEL INITIALIZING");
    fputs("+--------------------+   +-------------------------+",stdout);
    if(duel)fputs("   +--------------------+",stdout);
    putchar('\n');
    for(unsigned y=0;y<BT_VISIBLE;++y) {
        if(paused&&(y==7||y==8)) {
            unsigned phase=(unsigned)((now-d->started)/300%4);
            const char *notice="";
            if(y==7&&(phase==0||phase==2))notice=d->tier==6?"Defensive measures insufficient":"bot play detected";
            if(y==8&&(phase==1||phase==2))notice=d->tier==6?"Enacting Divine Smite":"enacting defensive measures";
            if(color&&*notice&&tarpit_color(TARPIT_NOTICE)<0)return -1;
            printf("%*s%s",(int)((77-strlen(notice))/2),"",notice);
            if(color&&tarpit_color(0)<0)return -1;
            putchar('\n');
            continue;
        }
        if(tarpit_well(g,BT_VANISH+y,color)<0)return -1;
        fputs("   |",stdout);
        char status[64]="";
        if(y==0)snprintf(status,sizeof status," NEXT PIECE: %c",bt_names[g->next_kind]);
        else if(y<=4) {
            if(tarpit_preview(g->next_kind,y-1,color)<0)return -1;
        } else if(y==5)snprintf(status,sizeof status,"-------------------------");
        else if(y==6)snprintf(status,sizeof status," SCORE: %" PRIu64,bt_score(g));
        else if(y==7)snprintf(status,sizeof status," ROWS: %04" PRIu64 "/2000",g->rows);
        else if(y==8)snprintf(status,sizeof status," PIECES DRAWN");
        else snprintf(status,sizeof status," %c  %12" PRIu64,bt_names[y-9],g->drawn[y-9]);
        if(y<1||y>4)printf("%-25.25s",status);
        putchar('|');
        if(duel){
            fputs("   ",stdout);
            if(tarpit_well(&d->opponent,BT_VANISH+y,color)<0)return -1;
        }
        putchar('\n');
    }
    fputs("+--------------------+   +-------------------------+",stdout);
    if(duel)fputs("   +--------------------+",stdout);
    puts("\nA/D MOVE  W CW  Z CCW  S STEP  X DROP  Q QUIT");
    if(duel)printf("RIVAL SCORE %" PRIu64 " | ROWS %" PRIu64 " | WAVE %u/6\n",
                   bt_score(&d->opponent),d->opponent.rows,d->tier);
    return fflush(stdout)==EOF||ferror(stdout)?-1:0;
}
static int64_t min_time(int64_t a,int64_t b){return a<b?a:b;}
static int run_tarpit(int interactive) {
    struct bt_game g;
    struct bt_defense d;
    struct keys keys={0};
    int64_t opened=milliseconds();
    if(opened<0)return 1;
    uint64_t seed=(uint64_t)time(NULL)^(uint64_t)opened;
    bt_init(&g,seed);bt_defense_init(&d,seed);
    int64_t next_tick=opened+BT_TICK_MS,next_render=opened+150;
    int dirty=0,was_paused=0;
    if(draw_tarpit(&g,&d,0,interactive)<0)return 1;
    // The 2000-row display is not a session cap, matching the Rust game.
    while(!should_stop()&&!g.dead){
        int64_t now=milliseconds();
        if(now<0)return 1;
        uint64_t elapsed=(uint64_t)(now-opened);
        if(bt_defense_observe(&d,&g,elapsed)){next_tick=now+BT_TICK_MS;dirty=1;}
        int paused=bt_defense_paused(&d,elapsed);
        if(paused||paused!=was_paused){next_tick=now+BT_TICK_MS;dirty=1;}
        was_paused=paused;
        g.versus=d.tier&&!paused;
        if(!paused&&now>=next_tick){
            unsigned n=bt_step(&g);
            bt_defense_attack(&d,&g,n);
            next_tick=now+BT_TICK_MS;dirty=1;
        }
        if(bt_defense_step(&d,&g,elapsed))dirty=1;
        if(dirty&&now>=next_render){
            if(draw_tarpit(&g,&d,elapsed,interactive)<0)return 1;
            g.attack_received=0;dirty=0;next_render=now+150;
        }
        if(g.dead)break;
        int64_t wake=now+100;
        if(!paused)wake=min_time(wake,next_tick);
        if(d.tier&&!paused)wake=min_time(wake,opened+(int64_t)d.next);
        if(dirty)wake=min_time(wake,next_render);
        enum move move=MOVE_NONE;
        int status=collect(wake,&keys,GAME_TARPIT,&move);
        if(status<0)return 1;
        if(status>0)break;
        if(move!=MOVE_NONE){
            if(!paused){
                unsigned n=bt_action(&g,move);bt_defense_attack(&d,&g,n);dirty=1;
            }
            if(delay_ms(20)<0)return 1;
        }
    }
    restore();
    int64_t closed=milliseconds();
    if(closed<0)return 1;
    printf("\n%s\nACCESS DENIED\nHigh score: %" PRIu64 " | Rows cleared: %" PRIu64
           " | Pieces placed: %" PRIu64 " | Elapsed: %" PRIu64 "s\n",
           g.dead?"GAME OVER":"SESSION CLOSED",bt_score(&g),g.rows,g.placed,(uint64_t)(closed-opened)/1000);
    return fflush(stdout)==EOF||ferror(stdout)?1:0;
}

static int draw_bricks(const struct bb_game *g,int interactive){
    int color=tarpit_has_color(interactive);
    if(interactive&&screen_clear()<0)return -1;
    puts("BRUTE FORCE BRICKS");
    if(g->boss.active)
        printf("STAGE %u %s | HP %u %s | LIVES %u | SCORE %" PRIu64 "\n",
            (unsigned)g->level,bb_title(g),(unsigned)g->boss.hp,bb_open(&g->boss)?"OPEN":"SHIELD",g->lives,g->score);
    else printf("STAGE %u %s | LIVES %u | SCORE %" PRIu64 " | BRICKS %u\n",
            (unsigned)g->level,bb_title(g),g->lives,g->score,g->remaining);
    printf("%s | PADDLE COL %d\n",g->phase==BB_SERVE?"READY: SPACE TO SERVE":
           g->phase==BB_LOST?"NO LIVES LEFT":g->paused?"PAUSED: P TO RESUME":"BALL ACTIVE",bb_paddle_col(g)+1);
    printf("COMBO %u | BALLS %u | W %us S %us | GLIDE %s | C %u%s F %u\n",
           g->combo*2,bb_count(g),(g->wide+29)/30,(g->slow+29)/30,g->glide?"ON":"OFF",
           g->charges,g->charging?"*":"",g->lasers);
    for(int y=0;y<BB_HEIGHT;++y){
        putchar('|');
        for(int x=0;x<BB_WIDTH;++x){
            char c=bb_glyph(g,x,y);
            unsigned hue=c=='#'||c=='='?1:c=='2'?3:c=='3'||c=='b'?7:c=='X'||c=='B'?BT_GARBAGE:0;
            if(color&&tarpit_color(hue)<0)return -1;
            putchar(color&&hue?' ':c);
        }
        if(color&&tarpit_color(0)<0)return -1;
        puts("|");
    }
    putchar('+');for(int x=0;x<BB_WIDTH;++x)putchar('-');puts("+");
    puts("A/D MOVE SPACE SERVE G GLIDE S STOP C CHARGE F LASER P PAUSE Q QUIT");
    return fflush(stdout)==EOF||ferror(stdout)?-1:0;
}
static int run_bricks(int interactive){
    struct bb_game g;
    struct keys keys={0};
    int64_t opened=milliseconds(),last_input=opened,last_render=opened;
    int dirty=0;
    if(opened<0)return 1;
    bb_init(&g,(uint32_t)((uint64_t)time(NULL)^(uint64_t)opened));
    if(draw_bricks(&g,interactive)<0)return 1;
    while(!should_stop()&&g.phase!=BB_LOST){
        int64_t now=milliseconds();
        if(now<0)return 1;
        if(now-opened>=30*60*1000)break;
        keys.bricks=(struct bb_actions){0};
        enum move move=MOVE_NONE;
        int result=collect(min_time(now+BB_FRAME_MS,opened+30*60*1000),&keys,GAME_BRICKS,&move);
        if(result<0)return 1;
        if(result>0)break;
        now=milliseconds();
        if(now<0)return 1;
        struct bb_actions a=keys.bricks;
        if(a.direction||a.launch||a.pause||a.stop||a.glide||a.charge||a.laser)last_input=now;
        if(now-last_input>=300*1000||now-opened>=30*60*1000)break;
        enum bb_phase previous=g.phase;
        float paddle_before=g.paddle;
        bb_apply(&g,a);bb_tick(&g);
        dirty|=(g.phase==BB_PLAYING&&!g.paused)||paddle_before!=g.paddle;
        if((dirty&&now-last_render>=66)||previous!=g.phase||a.pause||a.glide){
            if(draw_bricks(&g,interactive)<0)return 1;
            last_render=now;dirty=0;
        }
    }
    return finish(g.score,0);
}

int main(int argc, char **argv) {
    if (getenv("SSH_CONNECTION")) {
        fputs("C port is local-only until confinement and transport are verified.\n", stderr);
        return 1;
    }
    enum game_id game = GAME_PADDLE;
    if (argc == 2 && !strcmp(argv[1], "--today")) { puts(game_names[game]); return 0; }
    if (argc == 2 && !strcmp(argv[1], "--list")) {
        for (unsigned i = 0; i < sizeof game_names/sizeof game_names[0]; ++i) puts(game_names[i]);
        return 0;
    }
    if (argc == 3 && !strcmp(argv[1], "--game")) {
        unsigned i;
        for (i = 0; i < sizeof game_names/sizeof game_names[0]; ++i)
            if (!strcmp(argv[2], game_names[i])) break;
        if (i == sizeof game_names/sizeof game_names[0]) {
            fputs("Unknown game; use --list.\n", stderr); return 2;
        }
        game = (enum game_id)i;
    } else if (argc != 1) {
        fputs("usage: fail2play [--today | --list | --game NAME]\n", stderr);
        return 2;
    }
    if (terminal_enter() < 0) { fputs("Cannot enable immediate terminal input.\n", stderr); return 1; }
#ifndef _WIN32
    struct sigaction sa = { .sa_handler = stop };
    sigemptyset(&sa.sa_mask);
    if (sigaction(SIGTERM, &sa, NULL) != 0 || sigaction(SIGINT, &sa, NULL) != 0 ||
        sigaction(SIGHUP, &sa, NULL) != 0) { perror("sigaction"); return 1; }
#endif
    int interactive = is_interactive();
    switch (game) {
        case GAME_TARPIT: return run_tarpit(interactive);
        case GAME_BRICKS: return run_bricks(interactive);
        case GAME_COUNTER: return run_counter(interactive);
        case GAME_CROSSING: return run_crossing(interactive);
        default: return run_paddle(interactive);
    }
}
