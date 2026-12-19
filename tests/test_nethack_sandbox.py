"""Exercise the exact adapter with a benign static confinement probe.

This test runs as an ordinary local user, with an isolated temporary engine
installation. It never requires permission to access the real score files.
"""
import os
import pathlib
import subprocess
import tempfile

ROOT=pathlib.Path(__file__).resolve().parents[1]
PROBE=r'''
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <sys/types.h>
#include <unistd.h>
int main(void) {
    int fd=open("probe-state", O_CREAT|O_WRONLY, 0600);
    if (fd<0 || write(fd,"ok",2)!=2 || close(fd)) return 11;
    fd=open("/etc/passwd",O_RDONLY);
    if(fd>=0) {close(fd);return 12;}
    fd=open("../outside-probe",O_CREAT|O_WRONLY,0600);
    if(fd>=0) {close(fd);return 13;}
    if(socket(AF_INET,SOCK_STREAM,0)>=0) return 14;
    if(socket(AF_UNIX,SOCK_STREAM,0)>=0) return 15;
    pid_t pid=fork();
    if(pid>=0) return 16;
    if(getenv("FAIL2PLAY_PROBE_SECRET") || getenv("SSH_CONNECTION") ||
        getenv("TARPIT_SCORE_DB")) return 17;
    puts("SANDBOX PROBE PASSED"); fflush(stdout); return 0;
}
'''
def main():
    with tempfile.TemporaryDirectory() as temp:
        path=pathlib.Path(temp)
        engine=path/".nethack";engine.mkdir()
        src=path/"probe.c";src.write_text(PROBE)
        subprocess.run(["cc","-static","-O2",str(src),"-o",str(engine/"nethack")],check=True)
        for name in ("nhdat","license","symbols"): (engine/name).touch()
        (engine/"keypad-version").write_text("fail2play-keypad-v1\n")
        env=dict(os.environ,FAIL2PLAY_PROBE_SECRET="not inherited")
        # Keep stdin open until the probe finishes. EOF is an intentional quit.
        proc=subprocess.Popen([str(ROOT/"target/release/fail2play"),"--game","nethack"],
            cwd=path,env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
        try:
            proc.stdin.write(b" "); proc.stdin.flush()
            assert proc.wait(timeout=10)==0,proc.stdout.read()
            output=proc.stdout.read()
            assert b"SANDBOX PROBE PASSED" in output,output
            assert not pathlib.Path("/tmp/outside-probe").exists()
        finally:
            if proc.poll() is None:proc.kill();proc.wait()
            proc.stdin.close()
    print("PASS: private state writable; host file, outside writes, sockets, fork and secret environment denied")

if __name__ == "__main__":
    main()
