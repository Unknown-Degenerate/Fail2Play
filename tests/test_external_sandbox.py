"""Exercise the actual adapter with a static probe. No upstream installation needed."""
import os
import pathlib
import re
import subprocess
import tempfile
import sys
ROOT=pathlib.Path(__file__).resolve().parents[1]
# Same benign confinement assertions as NetHack, plus a byte without Enter.
from test_nethack_sandbox import PROBE
PROBE=PROBE.replace('puts("SANDBOX PROBE PASSED"); fflush(stdout); return 0;', '''
    struct termios t;
    if (tcgetattr(0,&t)) return 18;
    t.c_lflag &= ~(ICANON|ECHO);
    t.c_cc[VMIN]=1;
    t.c_cc[VTIME]=0;
    if(tcsetattr(0,TCSANOW,&t))return 19;
    // Exercise Linux termios2 directly, even with older glibc. The
    // set/flush operations happen before the test sends its first byte.
    struct termios2 t2;
    if(ioctl(0,TCGETS2,&t2)) return 24;
    if(ioctl(0,TCSETS2,&t2)) return 25;
    if(ioctl(0,TCSETSW2,&t2)) return 26;
    if(ioctl(0,TCSETSF2,&t2)) return 27;
    // An invalid fd makes the checks safe even on a broken policy:
    // an allowed syscall would get EBADF, whereas seccomp returns EPERM.
    char dummy=0;
    if(ioctl(-1,TIOCSTI,&dummy)!=-1||errno!=EPERM) return 28;
    if(ioctl(-1,TIOCLINUX,&dummy)!=-1||errno!=EPERM) return 29;
    puts("PROBE READY"); fflush(stdout);
    char c=0;
    if(read(0,&c,1)!=1||c!='h') return 20;
    puts("SANDBOX PROBE PASSED"); fflush(stdout); return 0;
''').replace('#include <errno.h>', '''#include <errno.h>
#include <termios.h>
#include <sys/ioctl.h>
// asm-generic Linux kernel UAPI layout (x86_64/aarch64).
// Including asm/termbits.h would redefine the libc struct termios.
struct termios2 {
    unsigned int c_iflag, c_oflag, c_cflag, c_lflag;
    unsigned char c_line, c_cc[19];
    unsigned int c_ispeed, c_ospeed;
};
_Static_assert(sizeof(struct termios2)==44, "unexpected termios2 ABI");
''')

def probe_source(game):
    source=PROBE
    if game=="angband":
        source=source.replace("#include <termios.h>","#include <termios.h>\n#include <string.h>")
        source=source.replace("int main(void) {",'''int main(int argc,char **argv) {
            const char *expected[]={"-duser=lib/user","-dsave=lib/save","-dpanic=lib/panic",
                "-dscores=lib/scores","-darchive=lib/user/archive","-n","-uPlayer","-mgcu","--","-n1"};
            if(argc!=11)return 21;
            for(int i=0;i<10;i++)if(strcmp(argv[i+1],expected[i]))return 22;
            int scorefd=open("lib/scores/probe-score",O_CREAT|O_WRONLY,0600);
            if(scorefd<0||close(scorefd))return 23;
        ''')

    # Native engines are fail-closed; emit the exact failing test stage
    # from the benign probe, without exposing the real SSH sandbox policy.
    stages = {
        11:"private state write",12:"host file unexpectedly readable",
        13:"outside write unexpectedly allowed",14:"INET socket unexpectedly allowed",
        15:"UNIX socket unexpectedly allowed",16:"fork unexpectedly allowed",
        17:"inherited environment",18:"tcgetattr",19:"tcsetattr",
        20:"single-byte read",21:"Angband argument count",
        22:"Angband private directory argument",23:"private score write",
        24:"TCGETS2",25:"TCSETS2",26:"TCSETSW2",27:"TCSETSF2",
        28:"TIOCSTI not denied by seccomp",29:"TIOCLINUX not denied by seccomp",
    }
    def diagnostic(match):
        code=int(match.group(1))
        message=f"PROBE FAILED {code}: {stages[code]}\\n"
        return ('{ static const char msg[]="'+message+'"; '
                'ssize_t written=write(2,msg,sizeof(msg)-1); '
                '(void)written; return '+str(code)+'; }')
    return re.sub(r'return (1[1-9]|2[0-9]);',diagnostic,source)

def main(game):
    engines={"brogue-ce":("brogue","1.14.1-f2p1"),"angband":("angband","4.2.5-f2p1")}
    executable,version=engines[game]
    with tempfile.TemporaryDirectory() as work:
        path=pathlib.Path(work);engine=path/("."+game);engine.mkdir()
        src=path/"probe.c"
        source=probe_source(game)
        src.write_text(source)
        subprocess.run(["cc","-static","-O2",str(src),"-o",str(engine/executable)],check=True)
        (engine/"engine-version").write_text(version+"\n")
        # The Angband adapter uses these immutable directory aliases.
        for name in ("gamedata","customize","help","screens","fonts","tiles","sounds","icons"):
            (engine/"lib"/name).mkdir(parents=True)
        env=dict(os.environ,FAIL2PLAY_PROBE_SECRET="not inherited")
        env.pop("SSH_CONNECTION",None);env.pop("SSH_TTY",None)
        proc=subprocess.Popen([str(ROOT/"target/release/fail2play"),"--game",game],cwd=path,
           env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
        try:
            import select,time
            out=bytearray();deadline=time.monotonic()+10
            while b"PROBE READY" not in out and time.monotonic()<deadline:
                if select.select([proc.stdout],[],[],0.2)[0]:
                    buf=os.read(proc.stdout.fileno(),4096)
                    if not buf:break
                    out.extend(buf)
            assert b"PROBE READY" in out,bytes(out)
            proc.stdin.write(b"h");proc.stdin.flush()
            status=proc.wait(timeout=10)
            out.extend(proc.stdout.read())
            assert status==0,bytes(out)
            assert b"SANDBOX PROBE PASSED" in out,bytes(out)
            assert b"ACCESS DENIED" in out,bytes(out)
        finally:
            if proc.poll() is None:proc.kill();proc.wait()
            proc.stdin.close()
    print("PASS:",game,"private state, single-byte input, environment, host files, networking, fork and terminal injection restrictions; termios2")

if __name__=="__main__":main(sys.argv[1])
