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
#include "invaders.h"
#include "rogue.h"
#include "depths.h"
#include <errno.h>
#include <stdarg.h>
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
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <unistd.h>
#endif

/* Palette entry zero restores the user's ordinary console attributes.
   Entries 1..7 match I,J,L,O,S,T,Z, 8 is garbage, 9 a defensive notice. */
enum { TARPIT_NOTICE = BT_GARBAGE + 1, FG_GREEN, FG_CYAN, FG_ORANGE, FG_YELLOW, FG_RED, FG_MAGENTA, FG_GRAY, FG_BLUE };
static unsigned active_color;
static void frame_leave(void);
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
static WORD console_attr(unsigned kind) {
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
    WORD attr = saved_attributes;
    if (kind > 0 && kind <= BT_GARBAGE)
        attr = (WORD)((saved_attributes & 0x000f) | palette[kind-1]);
    else if (kind == TARPIT_NOTICE)
        attr = (WORD)((saved_attributes & 0x00f0) | FOREGROUND_RED | FOREGROUND_INTENSITY);
    else if(kind>=FG_GREEN&&kind<=FG_BLUE){
        static const WORD fg[]={FOREGROUND_GREEN|FOREGROUND_INTENSITY,
            FOREGROUND_GREEN|FOREGROUND_BLUE|FOREGROUND_INTENSITY,
            FOREGROUND_RED|FOREGROUND_GREEN,FOREGROUND_RED|FOREGROUND_GREEN|FOREGROUND_INTENSITY,
            FOREGROUND_RED|FOREGROUND_INTENSITY,FOREGROUND_RED|FOREGROUND_BLUE|FOREGROUND_INTENSITY,
            FOREGROUND_RED|FOREGROUND_GREEN|FOREGROUND_BLUE,FOREGROUND_BLUE|FOREGROUND_INTENSITY};
        attr=(WORD)((saved_attributes&0x00f0)|fg[kind-FG_GREEN]);
    }
    return attr;
}
static int tarpit_color(unsigned kind) {
    if (kind == active_color) return 0;
    WORD attr=console_attr(kind);
    // stdout may buffer even on the console. Commit characters in the old
    // attributes before changing them; only distinct colours incur a call.
    if (fflush(stdout) == EOF || !SetConsoleTextAttribute(output, attr)) return -1;
    active_color=kind;
    return 0;
}
static void restore(void) {
    frame_leave();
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
    else if(kind>=FG_GREEN&&kind<=FG_BLUE){
        static const unsigned fg[]={46,51,208,214,196,201,240,147};
        result=printf("\033[38;5;%um",fg[kind-FG_GREEN]);
    }else if(kind<=BT_GARBAGE)result=printf("\033[48;5;%um",palette[kind-1]);
    else return -1;
    if (result<0)return -1;
    active_color=kind;
    return 0;
}
static void restore(void) {
    frame_leave();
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
// Construct a complete logical frame, then update only changed rows. No
// frame is ever erased before redrawing; a clear is used at scene entry.
enum { FRAME_W=128,FRAME_H=40 };
struct frame_cell { unsigned char ch,color; };
static struct frame_cell current_frame[FRAME_H][FRAME_W],old_frame[FRAME_H][FRAME_W];
static unsigned frame_x,frame_y,frame_rows,old_rows,frame_hue;
static unsigned lengths[FRAME_H],old_lengths[FRAME_H],old_width,old_height;
static int managed_frame,building_frame,frame_valid,frame_error;
#ifdef _WIN32
static SMALL_RECT old_window;
#else
static int cursor_hidden;
#endif
static int frame_begin(int interactive){
    if(!interactive)return 0;
    if(!managed_frame)return screen_clear();
    memset(current_frame,0,sizeof current_frame);
    memset(lengths,0,sizeof lengths);
    frame_x=frame_y=frame_rows=frame_hue=0;frame_error=0;building_frame=1;
    return 0;
}
static int frame_char(int ch){
    if(!building_frame)return putchar(ch);
    if(ch=='\n'){
        if(frame_y<FRAME_H){frame_rows=frame_y+1;frame_y++;}else frame_error=1;
        frame_x=0;return ch;
    }
    if(frame_y>=FRAME_H||frame_x>=FRAME_W){frame_error=1;return EOF;}
    current_frame[frame_y][frame_x]=(struct frame_cell){(unsigned char)ch,(unsigned char)frame_hue};
    lengths[frame_y]=++frame_x;frame_rows=frame_y+1;return ch;
}
static int frame_text(const char *s,FILE *stream){
    if(!building_frame)return fputs(s,stream);
    for(;*s;++s)if(frame_char((unsigned char)*s)==EOF)return EOF;
    return 0;
}
static int frame_line(const char *s){
    if(!building_frame)return puts(s);
    return frame_text(s,stdout)==EOF||frame_char('\n')==EOF?EOF:0;
}
static int frame_printf(const char *fmt,...){
    va_list args;va_start(args,fmt);
    if(!building_frame){int n=vprintf(fmt,args);va_end(args);return n;}
    char buf[512];int n=vsnprintf(buf,sizeof buf,fmt,args);va_end(args);
    if(n<0||(size_t)n>=sizeof buf){frame_error=1;return -1;}
    return frame_text(buf,stdout)==EOF?-1:n;
}
static int frame_color(unsigned kind){
    if(!building_frame)return tarpit_color(kind);
    frame_hue=kind;return 0;
}
static int frame_present(void){
    if(!building_frame)return fflush(stdout)==EOF||ferror(stdout)?-1:0;
    building_frame=0;if(frame_error)return -1;
    unsigned width=80,height=25;
#ifdef _WIN32
    CONSOLE_SCREEN_BUFFER_INFO info;
    if(!GetConsoleScreenBufferInfo(output,&info))return -1;
    SMALL_RECT win=info.srWindow;
    if(win.Right<win.Left||win.Bottom<win.Top)return -1;
    width=(unsigned)(win.Right-win.Left+1);height=(unsigned)(win.Bottom-win.Top+1);
    if(frame_valid&&memcmp(&win,&old_window,sizeof win)!=0)frame_valid=0;
    old_window=win;
#else
    struct winsize ws;
    if(ioctl(STDOUT_FILENO,TIOCGWINSZ,&ws)==0){
        if(ws.ws_col)width=ws.ws_col;
        if(ws.ws_row)height=ws.ws_row;
    }
#endif
    if(width>FRAME_W)width=FRAME_W;
    if(height>FRAME_H)height=FRAME_H;
    if(frame_valid&&(width!=old_width||height!=old_height))frame_valid=0;
    old_width=width;old_height=height;
    if(!frame_valid){
        if(screen_clear()<0)return -1;
        old_rows=0;memset(old_lengths,0,sizeof old_lengths);
#ifndef _WIN32
        cursor_hidden=1;
        if(fputs("\033[?25l",stdout)==EOF)return -1;
#endif
    }
    unsigned rows=frame_rows>old_rows?frame_rows:old_rows;
    if(rows>height)rows=height;
    for(unsigned y=0;y<rows;++y){
        unsigned n=lengths[y]>old_lengths[y]?lengths[y]:old_lengths[y];
        if(n>width)n=width;
        if(frame_valid&&lengths[y]==old_lengths[y]&&memcmp(current_frame[y],old_frame[y],n*sizeof(struct frame_cell))==0)continue;
        if(!n)continue;
#ifdef _WIN32
        CHAR_INFO line[FRAME_W];
        for(unsigned x=0;x<n;++x){
            struct frame_cell c=current_frame[y][x];
            line[x].Char.UnicodeChar=0;
            line[x].Char.AsciiChar=(CHAR)(c.ch?c.ch:' ');
            line[x].Attributes=console_attr(c.color);
        }
        COORD size={(SHORT)n,1},origin={0,0};
        SMALL_RECT target={win.Left,(SHORT)(win.Top+y),(SHORT)(win.Left+n-1),(SHORT)(win.Top+y)};
        if(!WriteConsoleOutputA(output,line,size,origin,&target))return -1;
#else
        if(printf("\033[%u;1H",y+1)<0)return -1;
        for(unsigned x=0;x<n;++x){
            struct frame_cell c=current_frame[y][x];
            if(tarpit_color(c.color)<0||putchar(c.ch?c.ch:' ')==EOF)return -1;
        }
        if(tarpit_color(0)<0)return -1;
#endif
    }
    memcpy(old_frame,current_frame,sizeof old_frame);memcpy(old_lengths,lengths,sizeof lengths);
    old_rows=frame_rows;frame_valid=1;
    return fflush(stdout)==EOF||ferror(stdout)?-1:0;
}
static void frame_leave(void){
    building_frame=0;
#ifdef _WIN32
    if(!frame_valid)return;
    CONSOLE_SCREEN_BUFFER_INFO info;
    if(GetConsoleScreenBufferInfo(output,&info)){
        int y=info.srWindow.Top+(int)old_rows;
        if(y>info.srWindow.Bottom)y=info.srWindow.Bottom;
        COORD p={info.srWindow.Left,(SHORT)y};(void)SetConsoleCursorPosition(output,p);
    }
#else
    if(!frame_valid&&!cursor_hidden)return;
    (void)printf("\033[0m\033[?25h\033[%u;1H\n",old_rows+1);
    cursor_hidden=0;
#endif
    (void)fflush(stdout);frame_valid=0;old_rows=0;
}
static int draw_paddle(const struct paddle_game *g, int interactive) {
    if(frame_begin(interactive)<0) return -1;
    frame_printf("PACKET PADDLE\nSOLO | YOU LEFT | AI RIGHT\n"
           "LEFT %u : %u RIGHT | FIRST TO %d | SCORE %" PRIu64 "\n"
           "PADDLE ROW %d | LEFT ROW %d | RIGHT ROW %d\n",
           g->points[LEFT], g->points[RIGHT], PADDLE_TARGET, paddle_score(g, LEFT),
           g->paddles[LEFT]+1, g->paddles[LEFT]+1, g->paddles[RIGHT]+1);
    enum side winner = paddle_winner(g);
    if (winner != NO_WINNER) frame_printf("%s | FINAL RALLY %u\n", winner == LEFT ? "YOU WIN" : "YOU LOSE", (unsigned)g->rally);
    else if (g->serve) frame_printf("SERVE %u | RALLY %u\n", g->serve, (unsigned)g->rally);
    else frame_printf("RALLY %u | RETURNS %u\n", (unsigned)g->rally, (unsigned)g->returns[LEFT]);
    frame_line("+------------------------------------+");
    for (int y = 0; y < PADDLE_HEIGHT; ++y) {
        frame_char('|');
        for (int x = 0; x < PADDLE_WIDTH; ++x) {
            if (x == g->x && y == g->y) frame_char('o');
            else if (x == 0 && abs(y-g->paddles[LEFT]) <= PADDLE_HALF) frame_char('#');
            else if (x == PADDLE_WIDTH-1 && abs(y-g->paddles[RIGHT]) <= PADDLE_HALF) frame_char('#');
            else frame_char(x == PADDLE_WIDTH/2 ? '.' : ' ');
        }
        frame_line("|");
    }
    frame_line("+------------------------------------+\nW/S  K/J  8/2  UP/DOWN  MOVE | Q QUIT");
    return frame_present();
}
enum game_id { GAME_PADDLE, GAME_COUNTER, GAME_CROSSING, GAME_TARPIT, GAME_BRICKS,
    GAME_INVADERS, GAME_ROGUE, GAME_DEPTHS, GAME_NETHACK, GAME_BROGUE, GAME_ANGBAND, GAME_LOCAL, GAME_MENU };
static const char *const game_names[] = {"packet-paddle", "the-counter", "packet-crossing", "block-tarpit",
    "brute-force-bricks", "port-invaders", "rogue-access", "the-depths","nethack","brogue-ce","angband"};
static const char *const game_titles[] = {"Packet Paddle","The Counter","Packet Crossing","Block Tarpit",
    "Brute Force Bricks","Port Invaders","Rogue Access","The Depths","NetHack","Brogue CE","Angband"};
/* A user-supplied, local-only menu entry. No shell or command arguments. */
static char local_name[40],local_title[48],local_path[1024];
static unsigned game_count(void){return local_name[0]?GAME_MENU:GAME_LOCAL;}
static const char *game_name(unsigned i){return i==GAME_LOCAL?local_name:game_names[i];}
static const char *game_title(unsigned i){return i==GAME_LOCAL?local_title:game_titles[i];}
static int local_line(FILE *f,char *buf,size_t size){
    if(!fgets(buf,(int)size,f))return 0;
    size_t n=strlen(buf);
    if(!n||buf[n-1]!='\n')return 0;
    buf[--n]='\0';
    if(n&&buf[n-1]=='\r')buf[--n]='\0';
    if(!n)return 0;
    for(size_t i=0;i<n;++i)if((unsigned char)buf[i]<32||(unsigned char)buf[i]>126)return 0;
    return 1;
}
static void load_local_game(void){
    const char *config=getenv("FAIL2PLAY_LOCAL_GAME_CONFIG");
    if(!config||!*config){
#ifdef _WIN32
        config="C:\\Fail2Play\\engines\\local-game.txt";
#else
        config="/usr/local/etc/fail2play.local-game";
#endif
    }
    FILE *f=fopen(config,"r");if(!f)return;
    int valid=local_line(f,local_name,sizeof local_name)&&
        local_line(f,local_title,sizeof local_title)&&local_line(f,local_path,sizeof local_path)&&
        fgetc(f)==EOF&&!ferror(f);
    fclose(f);
    for(const char *c=local_name;valid&&*c;++c)
        if(!((*c>='a'&&*c<='z')||(*c>='0'&&*c<='9')||*c=='-'))valid=0;
    for(unsigned i=0;i<GAME_LOCAL&&valid;++i)if(!strcmp(local_name,game_names[i]))valid=0;
#ifdef _WIN32
    if(strlen(local_path)<3||local_path[1]!=':'||(local_path[2]!='\\'&&local_path[2]!='/')||strchr(local_path,'"'))valid=0;
#else
    if(local_path[0]!='/')valid=0;
#endif
    if(!valid){local_name[0]='\0';fprintf(stderr,"Invalid local game configuration: %s\n",config);}
}
struct keys { unsigned escape, parameters; struct bb_actions bricks; struct iv_action invaders;
    unsigned char command; int64_t fire_until; };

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
    if(game==GAME_MENU||game==GAME_ROGUE||game==GAME_DEPTHS){
        keys->command=byte;*move=MOVE_COMMAND;return 0;
    }
    if(game==GAME_INVADERS){
        switch(byte){
            case 'a':case 'A':case 'h':case 'H':case '4':*move=MOVE_LEFT;break;
            case 'd':case 'D':case 'l':case 'L':case '6':*move=MOVE_RIGHT;break;
            case ' ':keys->fire_until=milliseconds()+250;*move=MOVE_LASER;break;
            case 'f':case 'F':case 'w':case 'W':case '8':*move=MOVE_LASER;break;
            case 'e':case 'E':*move=MOVE_PULSE;break;
        }return 0;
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
    if(game==GAME_MENU||game==GAME_ROGUE||game==GAME_DEPTHS){
        if(candidate==MOVE_NONE)return 0;
        if(game!=GAME_MENU&&candidate!=MOVE_COMMAND){
            keys->command=candidate==MOVE_UP?'k':candidate==MOVE_DOWN?'j':candidate==MOVE_LEFT?'h':candidate==MOVE_RIGHT?'l':0;
            candidate=MOVE_COMMAND;
        }
        *move=candidate;return 1;
    }
    if(game==GAME_INVADERS){
        if(candidate==MOVE_LEFT||candidate==MOVE_RIGHT)keys->invaders.direction=candidate==MOVE_LEFT?-1:1;
        else if(candidate==MOVE_LASER)keys->invaders.fire=1;
        else if(candidate==MOVE_PULSE)keys->invaders.pulse=1;
        return 0;
    }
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
static int input_timeout(struct keys *keys,enum game_id game,enum move *move){
    if((game==GAME_ROGUE||game==GAME_DEPTHS)&&keys->escape==1){
        keys->escape=0;keys->command=27;*move=MOVE_COMMAND;
    }return 0;
}
#ifdef _WIN32
static int collect(int64_t deadline, struct keys *keys, enum game_id game, enum move *move) {
    unsigned count = 0;
    while (!should_stop()) {
        int64_t now = milliseconds();
        if (now >= deadline) return input_timeout(keys,game,move);
        DWORD timeout = (DWORD)(deadline-now);
        if (count >= 64) { Sleep(timeout); continue; }
        DWORD wait = WaitForSingleObject(input, timeout);
        if (wait == WAIT_TIMEOUT) return input_timeout(keys,game,move);
        if (wait != WAIT_OBJECT_0) return -1;
        INPUT_RECORD record;
        DWORD read;
        if (!ReadConsoleInputW(input, &record, 1, &read) || read != 1) return -1;
        ++count;
        if (record.EventType != KEY_EVENT || !record.Event.KeyEvent.bKeyDown) continue;
        KEY_EVENT_RECORD event = record.Event.KeyEvent;
        enum move candidate = MOVE_NONE;
        if(event.wVirtualKeyCode==VK_ESCAPE&&(game==GAME_ROGUE||game==GAME_DEPTHS)){
            keys->escape=0;keys->command=27;candidate=MOVE_COMMAND;
        }
        else if (event.wVirtualKeyCode == VK_UP) candidate = MOVE_UP;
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
        if (now >= deadline) return input_timeout(keys,game,move);
        int timeout = (int)(deadline - now);
        if (count >= 64) {
            if (poll(NULL, 0, timeout) < 0 && errno != EINTR) return -1;
            continue;
        }
        struct pollfd pfd = { .fd = STDIN_FILENO, .events = POLLIN };
        int status = poll(&pfd, 1, timeout);
        if (status < 0) { if (errno == EINTR) continue; return -1; }
        if (status == 0) return input_timeout(keys,game,move);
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
    if(frame_begin(interactive)<0) return -1;
    frame_printf("THE COUNTER | SOLO | LEVEL %u/%d | SIZE %ux%u\n", step+1, COUNTER_LEVELS, g->width, g->height);
    frame_printf("CRATES ON TARGETS %u/%u | MOVES %" PRIu64 " | SCORE %" PRIu64 "\n",
           counter_covered(g), g->crates, moves, score);
    for (unsigned y = 0; y < g->height; ++y) {
        for (unsigned x = 0; x < g->width; ++x) frame_char(counter_glyph(g, y*g->width+x));
        frame_char('\n');
    }
    frame_line("@ YOU  $ CRATE  o TARGET  * CRATE ON TARGET");
    frame_line("WASD/HJKL/ARROWS MOVE & PUSH | R RESET | Q QUIT");
    frame_line(message);
    return frame_present();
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
    if(frame_begin(interactive)<0) return -1;
    frame_printf("PACKET CROSSING\nSTAGE %u/%d %s | LIVES %u | SCORE %" PRIu64 "\n",
           g->stage, CROSS_STAGES, cross_title(g), g->lives, g->score);
    frame_printf("ROW %u | COL %u | MOVES %" PRIu64 " | DELIVERED %u\n",
           g->y+1, g->x+1, g->moves, g->delivered);
    frame_line("+---------------------------------+");
    for (unsigned y = 0; y < CROSS_HEIGHT; ++y) {
        frame_char('|');
        for (unsigned x = 0; x < CROSS_WIDTH; ++x)
            frame_char(x == g->x && y == g->y ? '@' : cross_glyph(g,x,y));
        frame_line("|");
    }
    frame_line("+---------------------------------+");
    frame_line("@ YOU G GATE = RELAY <> TRAFFIC ~ WATER [] RAFTS # WALL");
    frame_line("WASD/HJKL/ARROWS/NUMPAD MOVE | SPACE WAIT | Q QUIT");
    frame_line(message);
    return frame_present();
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
        if(frame_color(kind)<0)return -1;
        // Adjacent two-column tiles are visually solid on both consoles.
        return frame_text("  ",stdout)==EOF?-1:0;
    }
    char c = !kind ? ' ' : kind == BT_GARBAGE ? '#' : falling ? '@' : bt_names[kind-1];
    if(frame_char(c)==EOF||frame_char(c)==EOF)return -1;
    return 0;
}
static int tarpit_well(const struct bt_game *g,unsigned y,int color) {
    frame_char('|');
    for(unsigned x=0;x<BT_WIDTH;++x) {
        int falling;
        unsigned kind=bt_cell_at(g,x,y,&falling);
        if(tarpit_cell(kind,falling,color)<0)return -1;
    }
    if(color&&frame_color(0)<0)return -1;
    frame_char('|');
    return 0;
}
static int tarpit_preview(unsigned kind,unsigned y,int color){
    frame_text("        ",stdout);
    for(unsigned x=0;x<4;++x){
        unsigned present=0;
        for(unsigned i=0;i<4;++i)
            if(bt_shapes[kind][i].x==(int)x&&bt_shapes[kind][i].y==(int)y)present=kind+1;
        if(tarpit_cell(present,0,color)<0)return -1;
    }
    if(color&&frame_color(0)<0)return -1;
    frame_text("         ",stdout);
    return 0;
}
static int draw_tarpit(const struct bt_game *g,const struct bt_defense *d,uint64_t now,int interactive) {
    int color=tarpit_has_color(interactive);
    if(frame_begin(interactive)<0)return -1;
    frame_line("ACCESS VERIFICATION");
    frame_printf("2000 rows for release | ELAPSED %5" PRIu64 "s",now/1000);
    if(g->cascade_bonus)frame_printf(" | CASCADE +%u",g->cascade_bonus);
    frame_char('\n');
    int duel=d->tier!=0,paused=bt_defense_paused(d,now);
    if(duel && !paused)frame_printf("DUEL ACTIVE // SCORE x2 | ADH-D-DoS%s\n",
                             g->attack_received?" | INCOMING":"");
    else if(duel)frame_line("DUEL INITIALIZING");
    frame_text("+--------------------+   +-------------------------+",stdout);
    if(duel)frame_text("   +--------------------+",stdout);
    frame_char('\n');
    for(unsigned y=0;y<BT_VISIBLE;++y) {
        if(paused&&(y==7||y==8)) {
            unsigned phase=(unsigned)((now-d->started)/300%4);
            const char *notice="";
            if(y==7&&(phase==0||phase==2))notice=d->tier==6?"Defensive measures insufficient":"bot play detected";
            if(y==8&&(phase==1||phase==2))notice=d->tier==6?"Enacting Divine Smite":"enacting defensive measures";
            if(color&&*notice&&frame_color(TARPIT_NOTICE)<0)return -1;
            frame_printf("%*s%s",(int)((77-strlen(notice))/2),"",notice);
            if(color&&frame_color(0)<0)return -1;
            frame_char('\n');
            continue;
        }
        if(tarpit_well(g,BT_VANISH+y,color)<0)return -1;
        frame_text("   |",stdout);
        char status[64]="";
        if(y==0)snprintf(status,sizeof status," NEXT PIECE: %c",bt_names[g->next_kind]);
        else if(y<=4) {
            if(tarpit_preview(g->next_kind,y-1,color)<0)return -1;
        } else if(y==5)snprintf(status,sizeof status,"-------------------------");
        else if(y==6)snprintf(status,sizeof status," SCORE: %" PRIu64,bt_score(g));
        else if(y==7)snprintf(status,sizeof status," ROWS: %04" PRIu64 "/2000",g->rows);
        else if(y==8)snprintf(status,sizeof status," PIECES DRAWN");
        else snprintf(status,sizeof status," %c  %12" PRIu64,bt_names[y-9],g->drawn[y-9]);
        if(y<1||y>4)frame_printf("%-25.25s",status);
        frame_char('|');
        if(duel){
            frame_text("   ",stdout);
            if(tarpit_well(&d->opponent,BT_VANISH+y,color)<0)return -1;
        }
        frame_char('\n');
    }
    frame_text("+--------------------+   +-------------------------+",stdout);
    if(duel)frame_text("   +--------------------+",stdout);
    frame_line("\nA/D MOVE  W CW  Z CCW  S STEP  X DROP  Q QUIT");
    if(duel)frame_printf("RIVAL SCORE %" PRIu64 " | ROWS %" PRIu64 " | WAVE %u/6\n",
                   bt_score(&d->opponent),d->opponent.rows,d->tier);
    return frame_present();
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
    if(frame_begin(interactive)<0)return -1;
    frame_line("BRUTE FORCE BRICKS");
    if(g->boss.active)
        frame_printf("STAGE %u %s | HP %u %s | LIVES %u | SCORE %" PRIu64 "\n",
            (unsigned)g->level,bb_title(g),(unsigned)g->boss.hp,bb_open(&g->boss)?"OPEN":"SHIELD",g->lives,g->score);
    else frame_printf("STAGE %u %s | LIVES %u | SCORE %" PRIu64 " | BRICKS %u\n",
            (unsigned)g->level,bb_title(g),g->lives,g->score,g->remaining);
    frame_printf("%s | PADDLE COL %d\n",g->phase==BB_SERVE?"READY: SPACE TO SERVE":
           g->phase==BB_LOST?"NO LIVES LEFT":g->paused?"PAUSED: P TO RESUME":"BALL ACTIVE",bb_paddle_col(g)+1);
    frame_printf("COMBO %u | BALLS %u | W %us S %us | GLIDE %s | C %u%s F %u\n",
           g->combo*2,bb_count(g),(g->wide+29)/30,(g->slow+29)/30,g->glide?"ON":"OFF",
           g->charges,g->charging?"*":"",g->lasers);
    for(int y=0;y<BB_HEIGHT;++y){
        frame_char('|');
        for(int x=0;x<BB_WIDTH;++x){
            char c=bb_glyph(g,x,y);
            unsigned hue=c=='#'||c=='='?1:c=='2'?3:c=='3'||c=='b'?7:c=='X'||c=='B'?BT_GARBAGE:0;
            if(color&&frame_color(hue)<0)return -1;
            frame_char(color&&hue?' ':c);
        }
        if(color&&frame_color(0)<0)return -1;
        frame_line("|");
    }
    frame_char('+');for(int x=0;x<BB_WIDTH;++x)frame_char('-');frame_line("+");
    frame_line("A/D MOVE SPACE SERVE G GLIDE S STOP C CHARGE F LASER P PAUSE Q QUIT");
    return frame_present();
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

static const char *invader_sprite(char glyph,int alternate){
    switch(glyph){
        case '^':return "/\\";
        case 'v':return alternate?"\\/":"<>";
        case 'H':return "[]";case 'h':return "][";
        case 'r':return alternate?"}{":"{}";
        case 'B':return "!!";case 'V':return "vv";case '~':return "..";case 'T':return "><";
        case 'M':return "MM";case 'm':return "==";case 'C':return "CC";case 'c':return "##";
        case '[':return "<<";case ']':return ">>";case 'U':return "<+";
        case '*':return "**";case '?':return " ?";case '|':return " |";case '!':return " !";
        case '#':return "##";case '+':return "++";case '.':return "..";
        default:return "  ";
    }
}
static int draw_invaders(const struct iv_game *g,const char *notice,int interactive){
    if(frame_begin(interactive)<0)return -1;
    int color=tarpit_has_color(interactive);
    const struct iv_enemy *b=iv_boss(g);
    frame_printf("PORT INVADERS%s%s\n",b?" | ":"",iv_boss_title(g));
    frame_printf("WAVE %d/%d %s | LIVES %d | SCORE %" PRIu64,g->wave,IV_WAVES,iv_chapter(g),g->lives,g->score);
    if(b)frame_printf(" | BOSS HP %d",b->hp);
    frame_char('\n');
    frame_printf("SHIP COL %d | MOVES %" PRIu64 " | SHOTS %" PRIu64 " | PULSES %d | HOSTILES %u\n",g->x+1,g->moves,g->fired,g->pulses,g->ne);
    frame_printf("SHIELDS %u | LASER %s\n",iv_health(g),iv_ready(g)?"READY":"RECHARGING");
    frame_line("A/D MOVE | HOLD SPACE AUTO-FIRE | F FIRE | E PULSE | Q QUIT");
    frame_line(notice);
    for(int y=0;y<IV_H;++y){
        frame_char('|');
        for(int x=0;x<IV_W;++x){
            char glyph=iv_glyph(g,x,y);
            unsigned hue=glyph=='^'||glyph=='v'||glyph=='#'||glyph=='+'?FG_GREEN:
                glyph=='U'||glyph=='|'?FG_CYAN:glyph=='H'||glyph=='h'||glyph=='B'||glyph=='*'?FG_ORANGE:
                glyph=='M'||glyph=='m'||glyph=='['||glyph==']'||glyph=='!'?FG_RED:
                glyph=='C'||glyph=='c'||glyph=='r'||glyph=='T'||glyph=='?'?FG_MAGENTA:
                glyph=='V'?FG_BLUE:glyph=='~'||glyph=='.'?FG_GRAY:0;
            if(color&&frame_color(hue)<0)return -1;
            frame_text(invader_sprite(glyph,g->tick/4%2!=0),stdout);
        }
        if(color&&frame_color(0)<0)return -1;
        frame_line("|");
    }
    frame_char('+');for(int x=0;x<IV_W*2;++x)frame_char('-');frame_line("+");
    frame_line("/\\ YOU [] ARMOR !! BOMB .. CLOAK >< TRACK <+ REPAIR ## SHIELD");
    return frame_present();
}
static int run_invaders(int interactive){
    struct iv_game g;struct keys keys={0};
    int64_t opened=milliseconds(),last=opened;
    if(opened<0)return 1;
    iv_init(&g,(uint64_t)time(NULL)^(uint64_t)opened);
    const char *notice="Clear the formation before it breaches your line.";
    if(draw_invaders(&g,notice,interactive)<0)return 1;
    while(!should_stop()&&g.phase==IV_PLAYING){
        int64_t now=milliseconds();if(now<0)return 1;if(now-opened>=30*60*1000)break;
        keys.invaders=(struct iv_action){0};enum move move=MOVE_NONE;
        int status=collect(min_time(now+IV_FRAME_MS,opened+30*60*1000),&keys,GAME_INVADERS,&move);
        if(status<0)return 1;
        if(status>0)break;
        now=milliseconds();if(now<0)return 1;
        struct iv_action a=keys.invaders;a.fire|=now<keys.fire_until;
        if(a.fire||a.direction||a.pulse)last=now;
        if(now-last>=300*1000||now-opened>=30*60*1000)break;
        iv_step(&g,a);
        static const char *const messages[]={"","Ship hit! Brief recovery.","Formation breached! Surviving hostiles regroup.",
            "Wave cleared. Next formation incoming.","Defensive pulse cleared nearby hostile shots.",
            "Supply courier intercepted; damaged bunker repaired.","Capital ship destroyed; field repair awarded."};
        if(g.event)notice=messages[g.event];
        if(g.phase==IV_WON)notice="CHALLENGE COMPLETE";
        if(g.phase==IV_LOST)notice="NO LIVES LEFT";
        if(draw_invaders(&g,notice,interactive)<0)return 1;
    }
    return finish(g.score,g.phase==IV_WON);
}
static int draw_rogue(const struct ra_game *g,int interactive){
    if(frame_begin(interactive)<0)return -1;
    frame_line("FAIL2PLAY | ROGUE ACCESS");
    frame_printf("DEPTH %d/5 SECTOR %d/%d HP %02d/%d FOOD %03d/%d\n",g->depth,g->sector,ra_levels(g->depth),g->hp,RA_HP,g->food,RA_FOOD);
    frame_printf("ATK %d DEF %d WARD %d SCORE %" PRIu64 " TURNS %" PRIu64 "\n",ra_attack(g),ra_defense(g),g->ward,ra_score(g),g->turns);
    if(g->menu==RA_INVENTORY||g->menu==RA_DROP){
        frame_printf("%s | %u/%d SLOTS\n",g->menu==RA_DROP?"DROP ITEM":"INVENTORY",g->ni,RA_INV);
        frame_printf("Weapon: %s (+%d) | Armor: %s\n",ra_name(g->weapon),g->temper,ra_name(g->armor));
        for(unsigned i=0;i<g->ni;++i)frame_printf("%u  %s\n",i+1,ra_name(g->inventory[i]));
        frame_line("Select slot 1-9 | X toggles drop mode | I / ESC closes");
        frame_line(g->message);
    }else if(g->menu==RA_ALTAR){
        unsigned remains=0;for(unsigned i=0;i<g->ni;++i)remains+=g->inventory[i]==RA_CORPSE;
        frame_printf("OFFERING ALTAR | %d uses remaining | %u remains carried\n",g->floor.altar_uses,remains);
        frame_line("1 Renewal: +14 HP and +35 food");
        frame_line("2 Temper: +1 permanent attack (up to +3)");
        frame_line("3 Ward: protect the next four hits");
        frame_line("V / ESC closes");frame_line(g->message);
    }else{
        frame_line("HJKL/WASD MOVE YUBN DIAGONAL . WAIT > DESCEND G PICK I PACK V ALTAR Q QUIT");
        frame_line(g->message);
        for(int y=0;y<RA_H;++y){
            for(int x=0;x<RA_W;++x)frame_char(ra_cell(g,y*RA_W+x));
            frame_char('\n');
        }
    }
    return frame_present();
}
static int run_rogue(int interactive){
    struct ra_game g;struct keys keys={0};int64_t opened=milliseconds();if(opened<0)return 1;
    ra_init(&g,(uint64_t)time(NULL)^(uint64_t)opened);
    if(draw_rogue(&g,interactive)<0)return 1;
    while(!should_stop()&&g.status==RA_PLAYING){
        int64_t now=milliseconds();if(now<0)return 1;
        enum move m=MOVE_NONE;keys.command=0;
        int status=collect(now+100,&keys,GAME_ROGUE,&m);
        if(status<0)return 1;
        if(status>0)break;
        if(m==MOVE_COMMAND&&ra_command(&g,keys.command)){
            if(draw_rogue(&g,interactive)<0||delay_ms(150)<0)return 1;
        }
    }
    return finish(ra_score(&g),g.status==RA_CLEARED);
}
static int draw_depths(const struct dp_game *g,int interactive){
    if(frame_begin(interactive)<0)return -1;
    frame_line("THE DEPTHS | LOCAL DUNGEON");
    frame_printf("TURNS %" PRIu64 " | HP %d/%d | HUNGER %d/%d | FOOD %d | SCORE %" PRIu64 "\n",g->tick,g->hp,DP_HP,g->hunger,DP_HUNGER,g->food,g->score);
    frame_printf("KEY %s | BLADE %s | PET %s\n",g->key?"Y":"N",g->blade?"Y":"N",g->owner?"FOLLOWING":"UNCLAIMED");
    if(g->inventory){
        frame_line("INVENTORY");frame_printf("RATIONS %d/8 | 1/E EAT | 2/F FEED PET\n",g->food);
        frame_line("Eat: restores up to 24 hunger and 4 HP.");
        frame_line("Feed: one ration; pet must be next to you.");
        frame_printf("PET IN REACH: %s\n",dp_distance(g->pos,g->pet)==1?"YES":"NO");
        frame_line("I / ESC BACK | Q QUIT");
        frame_line(g->message);
    }else{
        frame_line("I INVENTORY | E EAT | F FEED | G PICK | Q QUIT");
        frame_line("WASD/HJKL MOVE/ATTACK | . WAIT | > EXIT | ? WHO");
        frame_line(g->message);
        if(g->warning)frame_line(g->warning);else frame_line("");
        for(int y=0;y<DP_H;++y){for(int x=0;x<DP_W;++x)frame_char(dp_glyph(g,y*DP_W+x));frame_char('\n');}
        frame_line("@ YOU g FOE p PET + LOCK ? KEY ! FOOD ) BLADE > EXIT");
        if(g->who)frame_line("WHO: P1 (you) | Local solo session");
    }
    return frame_present();
}
static int run_depths(int interactive){
    struct dp_game g;struct keys keys={0};int64_t opened=milliseconds();if(opened<0)return 1;
    dp_init(&g,(uint64_t)time(NULL)^(uint64_t)opened);
    if(draw_depths(&g,interactive)<0)return 1;
    while(!should_stop()&&g.end==DP_PLAYING){
        int64_t now=milliseconds();if(now<0)return 1;
        enum move m=MOVE_NONE;keys.command=0;
        int status=collect(now+100,&keys,GAME_DEPTHS,&m);
        if(status<0)return 1;
        if(status>0)break;
        if(m==MOVE_COMMAND&&dp_command(&g,keys.command)){
            if(draw_depths(&g,interactive)<0||delay_ms(100)<0)return 1;
        }
    }
    return finish(g.score,g.end==DP_ESCAPED);
}

// These engines are not reimplementations. Launch a separately installed,
// trusted native executable only in the local guest (no SSH transport).
static const char *const engine_vars[]={"FAIL2PLAY_NETHACK","FAIL2PLAY_BROGUE","FAIL2PLAY_ANGBAND"};
#ifdef _WIN32
static const char *const engine_paths[][4]={
    {"C:\\Fail2Play\\engines\\nethack\\nethack.exe",NULL},
    {"C:\\Fail2Play\\engines\\brogue\\brogue.exe",NULL},
    {"C:\\Fail2Play\\engines\\angband\\angband.exe",NULL}
};
#else
static const char *const engine_paths[][4]={
    {"/usr/local/bin/nethack","/usr/local/games/nethack","/usr/games/nethack",NULL},
    {"/usr/local/bin/brogue","/usr/local/games/brogue","/usr/games/brogue",NULL},
    {"/usr/local/bin/angband","/usr/local/games/angband","/usr/games/angband",NULL}
};
#endif
static int engine_exists(const char *path){
#ifdef _WIN32
    if(!path||strlen(path)<3||path[1]!=':'||(path[2]!='\\'&&path[2]!='/')||strchr(path,'"'))return 0;
    DWORD attr=GetFileAttributesA(path);
    return attr!=INVALID_FILE_ATTRIBUTES&&!(attr&FILE_ATTRIBUTE_DIRECTORY);
#else
    struct stat st;
    return path&&path[0]=='/'&&stat(path,&st)==0&&S_ISREG(st.st_mode)&&access(path,X_OK)==0;
#endif
}
static const char *engine_path(enum game_id game){
    if(game==GAME_LOCAL)return local_name[0]&&engine_exists(local_path)?local_path:NULL;
    if(game<GAME_NETHACK||game>GAME_ANGBAND)return NULL;
    unsigned i=(unsigned)(game-GAME_NETHACK);
    const char *override=getenv(engine_vars[i]);
    if(override&&*override)return engine_exists(override)?override:NULL;
    for(unsigned j=0;j<4&&engine_paths[i][j];++j)if(engine_exists(engine_paths[i][j]))return engine_paths[i][j];
    return NULL;
}
static int run_engine(enum game_id game){
    const char *path=engine_path(game);restore();
    if(!path){
        if(game==GAME_LOCAL)fprintf(stderr,"%s: local native engine not installed at %s.\n",local_title,local_path);
        else fprintf(stderr,"%s: native engine not installed. Set %s to its absolute executable path.\n",
                game_title(game),engine_vars[game-GAME_NETHACK]);
        return 2;
    }
#ifdef _WIN32
    char cmd[MAX_PATH+3],dir[MAX_PATH];
    size_t len=strlen(path);if(len>=sizeof dir){fputs("Engine path too long.\n",stderr);return 2;}
    memcpy(dir,path,len+1);
    char *slash=strrchr(dir,'\\'),*forward=strrchr(dir,'/');
    if(forward&&(!slash||forward>slash))slash=forward;
    if(!slash)return 2;
    if(slash==dir+2)slash[1]='\0';else *slash='\0';
    snprintf(cmd,sizeof cmd,"\"%s\"",path);
    STARTUPINFOA si;PROCESS_INFORMATION pi;memset(&si,0,sizeof si);si.cb=sizeof si;
    memset(&pi,0,sizeof pi);
    if(!CreateProcessA(path,cmd,NULL,NULL,FALSE,0,NULL,dir,&si,&pi)){
        fprintf(stderr,"Cannot start %s (Windows error %lu).\n",path,(unsigned long)GetLastError());return 1;
    }
    CloseHandle(pi.hThread);
    DWORD code=1;if(WaitForSingleObject(pi.hProcess,INFINITE)==WAIT_OBJECT_0)(void)GetExitCodeProcess(pi.hProcess,&code);
    CloseHandle(pi.hProcess);return code?1:0;
#else
    char *const args[]={(char *)path,NULL};
    execv(path,args);
    perror(path);return 1;
#endif
}
static int draw_menu(unsigned selected,int interactive){
    if(frame_begin(interactive)<0)return -1;
    frame_line("FAIL2PLAY | LOCAL GAMES");
    frame_line("");
    for(unsigned i=0;i<game_count();++i){
        char hot=i<9?(char)('1'+i):(char)('A'+i-9);
        frame_printf("%c %c. %-23s%s\n",i==selected?'>':' ',hot,game_title(i),
            i>=GAME_NETHACK?(engine_path((enum game_id)i)?" [native engine]":" [install native engine]"):"");
    }
    frame_line("");
    frame_line(local_name[0]?"1-9 / A-C select | Up/Down + Enter launch | Q quit":
        "1-9 / A / B select | Up/Down + Enter launch | Q quit");
    return frame_present();
}
static int choose_game(int interactive,enum game_id *game){
    struct keys keys={0};unsigned selected=0;
    if(draw_menu(selected,interactive)<0)return -1;
    while(!should_stop()){
        int64_t now=milliseconds();if(now<0)return -1;
        enum move m=MOVE_NONE;keys.command=0;
        int status=collect(now+150,&keys,GAME_MENU,&m);
        if(status)return status;
        if(m==MOVE_UP)selected=(selected+game_count()-1)%game_count();
        else if(m==MOVE_DOWN)selected=(selected+1)%game_count();
        else if(m==MOVE_COMMAND){
            unsigned char k=keys.command;
            if(k=='0')return 1;
            if(k>='1'&&k<='9')selected=(unsigned)(k-'1');
            else if(k=='a'||k=='A')selected=9;
            else if(k=='b'||k=='B')selected=10;
            else if((k=='c'||k=='C')&&local_name[0])selected=GAME_LOCAL;
            else if(k!='\r'&&k!='\n'&&k!=' ')continue;
            *game=(enum game_id)selected;frame_leave();return 0;
        }else continue;
        if(draw_menu(selected,interactive)<0)return -1;
    }
    return 1;
}

int main(int argc, char **argv) {
    if (getenv("SSH_CONNECTION")) {
        fputs("C port is local-only until confinement and transport are verified.\n", stderr);
        return 1;
    }
    load_local_game();
    enum game_id game = GAME_PADDLE;
    if (argc == 2 && !strcmp(argv[1], "--today")) { puts(game_names[game]); return 0; }
    if (argc == 2 && !strcmp(argv[1], "--list")) {
        for (unsigned i = 0; i < game_count(); ++i) puts(game_name(i));
        return 0;
    }
    if (argc == 3 && !strcmp(argv[1], "--game")) {
        unsigned i;
        for (i = 0; i < game_count(); ++i)
            if (!strcmp(argv[2], game_name(i))) break;
        if (i == game_count()) {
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
    managed_frame=interactive;
    if(argc==1){
        int status=choose_game(interactive,&game);
        if(status){restore();return status<0?1:0;}
    }
    if(game>=GAME_NETHACK)return run_engine(game);
    switch (game) {
        case GAME_INVADERS: return run_invaders(interactive);
        case GAME_ROGUE: return run_rogue(interactive);
        case GAME_DEPTHS: return run_depths(interactive);
        case GAME_TARPIT: return run_tarpit(interactive);
        case GAME_BRICKS: return run_bricks(interactive);
        case GAME_COUNTER: return run_counter(interactive);
        case GAME_CROSSING: return run_crossing(interactive);
        default: return run_paddle(interactive);
    }
}
