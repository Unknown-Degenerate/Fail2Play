use super::{sandbox, keys::Keys};
use crate::{games::GameId, score::{Outcome, Recorder}, terminal};
use std::{fs::{self,File,OpenOptions}, io::{self,Read,Write},
    os::{fd::{AsRawFd,FromRawFd},unix::{fs::{symlink,OpenOptionsExt},process::CommandExt}},
    path::{Path,PathBuf},process::{Child,Command,Stdio},
    sync::mpsc::TryRecvError,time::{Duration,Instant}};

struct Area(PathBuf);
impl Area {
    fn new(root: &Path) -> io::Result<Self> {
        let mut name=b"/tmp/f2p-nh-XXXXXX\0".to_vec();
        if unsafe { libc::mkdtemp(name.as_mut_ptr().cast()) }.is_null() {
            return Err(io::Error::last_os_error());
        }
        name.pop();
        let area=Self(PathBuf::from(std::ffi::OsString::from(String::from_utf8(name).unwrap())));
        for file in ["nhdat","license","symbols"] { symlink(root.join(file),area.0.join(file))?; }
        for file in ["perm","record","logfile","xlogfile"] { File::create(area.0.join(file))?; }
        fs::create_dir(area.0.join("save"))?;
        fs::write(area.0.join("sysconf"),"WIZARDS=\nEXPLORERS=\nSHELLERS=\nGENERICUSERS=player\nMAXPLAYERS=1\n")?;
        Ok(area)
    }
}
impl Drop for Area { fn drop(&mut self) { let _=fs::remove_dir_all(&self.0); } }

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) { let _=self.0.kill(); let _=self.0.wait(); }
}
fn pty() -> io::Result<(File,File)> {
    let (mut master,mut slave)=(-1,-1);
    let mut size=libc::winsize{ws_row:24,ws_col:80,ws_xpixel:0,ws_ypixel:0};
    let mut outer=size;
    if unsafe { libc::ioctl(0,libc::TIOCGWINSZ,&mut outer) }==0 {
        size.ws_row=outer.ws_row.clamp(24,80);
        size.ws_col=outer.ws_col.clamp(80,160);
    }
    if unsafe { libc::openpty(&mut master,&mut slave,std::ptr::null_mut(),std::ptr::null(),&size) }!=0 {
        return Err(io::Error::last_os_error());
    }
    let (master,slave)=unsafe {(File::from_raw_fd(master),File::from_raw_fd(slave))};
    for f in [&master,&slave] {
        if unsafe { libc::fcntl(f.as_raw_fd(),libc::F_SETFD,libc::FD_CLOEXEC) }<0 {
            return Err(io::Error::last_os_error());
        }
    }
    if unsafe { libc::fcntl(master.as_raw_fd(),libc::F_SETFL,libc::O_NONBLOCK) }<0 {
        return Err(io::Error::last_os_error());
    }
    Ok((master,slave))
}
fn spawn(root:&Path,area:&Path,slave:File) -> io::Result<Running> {
    let engine=root.join("nethack");
    let landlock=sandbox::landlock_abi()>=3;
    let mut cmd;
    let rules;
    let policy;
    let filter=sandbox::filter();
    if landlock {
        rules=Some(sandbox::rules(root,area)?);
        policy=None;
        cmd=Command::new(&engine);
        let fd=rules.as_ref().unwrap().as_raw_fd();
        let parent=unsafe {libc::getpid()};
        unsafe { cmd.pre_exec(move || {
            sandbox::limit_child()?;
            if libc::prctl(libc::PR_SET_PDEATHSIG,libc::SIGKILL,0,0,0)<0 || libc::getppid()!=parent {
                return Err(io::Error::other("parent disappeared"));
            }
            if libc::setsid()<0 {return Err(io::Error::last_os_error());}
            libc::ioctl(0,libc::TIOCSCTTY,0);
            sandbox::restrict(fd,&filter)
        }); }
    } else {
        // Bubblewrap is an equivalent fail-closed local/container fallback.
        // Its mount/PID namespaces plus the same seccomp policy prevent
        // cross-session filesystem, process and network access.
        rules=None;
        policy=Some(sandbox::policy_file()?);
        let fd=policy.as_ref().unwrap().as_raw_fd();
        cmd=Command::new("/usr/bin/bwrap");
        cmd.args(["--unshare-user","--unshare-pid","--unshare-ipc","--unshare-uts",
                  "--die-with-parent","--as-pid-1","--new-session","--cap-drop","ALL","--dev","/dev",
                  "--ro-bind"]).arg(root).arg(root)
            .arg("--bind").arg(area).arg(area)
            .args(["--remount-ro","/"]).arg("--chdir").arg(area)
            .args(["--seccomp",&fd.to_string(),"--"]).arg(&engine);
        unsafe { cmd.pre_exec(move || {
            sandbox::limit_child()?;
            if libc::fcntl(fd,libc::F_SETFD,0)<0 {return Err(io::Error::last_os_error());}
            Ok(())
        }); }
    }
    // "player" is listed in the private sysconf GENERICUSERS setting.
    // NetHack asks for a name, role, race, gender and alignment itself.
    cmd.env_clear().env("TERM","xterm").env("TERMINFO",root.join("terminfo"))
        .env("HOME",area).env("USER","player").env("LOGNAME","player")
        .env("NETHACKDIR",area)
        .env("NETHACKOPTIONS","!autopickup,!legacy,windowtype:tty,number_pad:0,time")
        .current_dir(area)
        .stdin(Stdio::from(slave.try_clone()?)).stdout(Stdio::from(slave.try_clone()?))
        .stderr(Stdio::from(slave));
    let child=cmd.spawn()?;
    drop(rules); drop(policy);
    Ok(Running(child))
}

fn completed_record(area:&Path)->Option<(u64,u16,Outcome)> {
    let file=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK)
        .open(area.join("xlogfile")).ok()?;
    let meta=file.metadata().ok()?;
    if !meta.is_file() || meta.len()>16384 { return None; }
    let mut data=String::new();
    file.take(16385).read_to_string(&mut data).ok()?;
    parse_record(&data)
}
fn parse_record(data:&str)->Option<(u64,u16,Outcome)> {
    let line=data.strip_suffix('\n')?;
    if line.contains('\n') {return None;}
    let mut points=None; let mut depth=None; let mut death=None; let mut version=None;
    for field in line.split('\t') {
        let Some((key,value))=field.split_once('=') else {continue};
        match key {
            "version" if version.is_none()=>version=Some(value),
            "points" if points.is_none()=>points=Some(value.parse::<u64>().ok()?),
            "maxlvl" if depth.is_none()=>depth=Some(value.parse::<u16>().ok()?),
            "death" if death.is_none()=>death=Some(value),
            "version"|"points"|"maxlvl"|"death"=>return None,
            _=>{}
        }
    }
    if version? != "3.6.7" || points?>i64::MAX as u64 || depth?>1000 {return None;}
    let reason=death?;
    let outcome=if reason.starts_with("ascended") {Outcome::Cleared}
        else if reason.starts_with("quit") || reason.starts_with("escaped") {Outcome::Quit}
        else {Outcome::Dead};
    Some((points?,depth?,outcome))
}

pub fn launch()->io::Result<()> {
    let configured=PathBuf::from("/opt/fail2play/nethack");
    let local=PathBuf::from(".nethack");
    let root=if std::env::args().nth(1).as_deref()==Some("--game") && local.is_dir() {local}
             else {configured}.canonicalize()
        .map_err(|_|io::Error::new(io::ErrorKind::NotFound,"NetHack engine not installed; run scripts/build-nethack.sh"))?;
    if fs::read_to_string(root.join("keypad-version")).ok().as_deref()!=Some("fail2play-keypad-v1\n") {
        return Err(io::Error::new(io::ErrorKind::InvalidData,
            "NetHack keypad update not installed; run scripts/build-nethack.sh"));
    }
    let area=Area::new(&root)?;
    let recorder=Recorder::from_session(GameId::NetHack);
    terminal::run_with_io(|out,input,_| {
        // The native tty switches to an alternate screen as soon as it
        // starts. Show the challenge first so it is actually readable.
        out.write_all(b"Kill the Wizard of Yendor to gain access\nPress Space to begin (Q or Ctrl-C to quit).\n")?;
        out.flush()?;
        let deadline=Instant::now()+Duration::from_secs(30*60);
        loop {
            if Instant::now()>=deadline {
                out.write_all(b"ACCESS DENIED\n")?;
                return out.flush();
            }
            match input.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(b' ') => break,
                Ok(b'q'|b'Q'|3) | Err(_) => {
                    out.write_all(b"ACCESS DENIED\n")?;
                    return out.flush();
                }
                Ok(_) => std::thread::sleep(Duration::from_millis(25)),
            }
        }
        // The acknowledgement is deliberately not passed to the name prompt.
        let start=Instant::now();
        let (mut master,slave)=pty()?;
        let mut child=spawn(&root,&area.0,slave)?;
        let mut pending=None;
        let mut keys=Keys::default();
        let mut buf=[0;4096];
        let mut outcome=Outcome::Disconnect;
        let mut finished=false;
        let mut input_at=Instant::now();
        let mut output_at=Instant::now();
        // The native engine owns its private PTY. Input/output buffers stay
        // bounded, and the external process is killed and reaped on any exit.
        'session: loop {
            if child.0.try_wait()?.is_some() {finished=true;}
            let mut received=false;
            match master.read(&mut buf) {
                Ok(0)=>{if finished {break;}},
                Ok(n)=>{out.write_all(&buf[..n])?; out.flush()?; received=true; output_at=Instant::now();},
                Err(e) if e.kind()==io::ErrorKind::WouldBlock=>{if finished {break;}},
                Err(e) if e.raw_os_error()==Some(libc::EIO)=>{finished=true;break;},
                Err(e)=>return Err(e),
            }
            if !finished && input_at.elapsed()>=Duration::from_millis(25) {
                if pending.is_none() {
                    keys.expire(Instant::now());
                    // Consume a bounded number of raw bytes per iteration.
                    // Never send parts of an arrow to the native engine.
                    for _ in 0..16 {
                        if let Some(key)=keys.pop() {pending=Some(key);break;}
                        match input.try_recv() {
                            Ok(3)=>{outcome=Outcome::Quit;break 'session;},
                            Ok(byte)=>keys.feed(byte,Instant::now()),
                            Err(TryRecvError::Disconnected)=>break 'session,
                            Err(TryRecvError::Empty)=>break,
                        }
                    }
                    if pending.is_none() {pending=keys.pop();}
                }
                if let Some(b)=pending {
                    match master.write(&[b]) {
                        Ok(1)=>{pending=None;input_at=Instant::now();},
                        Ok(_)=>{},
                        Err(e) if e.kind()==io::ErrorKind::WouldBlock=>{},
                        Err(e) if e.raw_os_error()==Some(libc::EIO)=>break,
                        Err(e)=>return Err(e),
                    }
                }
            }
            if start.elapsed()>Duration::from_secs(4*60*60) ||
                output_at.elapsed()>Duration::from_secs(30*60) {break;}
            if !received {std::thread::sleep(Duration::from_millis(10));}
        }
        let mut status=child.0.try_wait()?;
        // PTY hangup can precede wait status by a few milliseconds.
        if status.is_none() && finished {
            for _ in 0..10 {
                std::thread::sleep(Duration::from_millis(10));
                status=child.0.try_wait()?;
                if status.is_some(){break;}
            }
        }
        drop(child);
        if status.is_none() || status.is_some_and(|s|s.success()) {
            if let Some(r)=recorder {
                let (points,depth,result)=completed_record(&area.0).unwrap_or((0,0,outcome));
                let _=r.save(points,depth,start.elapsed().as_secs(),result);
            }
        }
        out.write_all(b"\x1b[0m\x1b[?1049l\x1b[?25h\r\nACCESS DENIED\r\n")?;
        out.flush()?;
        if let Some(s)=status {if !s.success(){return Err(io::Error::other("NetHack sandbox or engine exited unsuccessfully"));}}
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn native_score() {
        let (p,d,o)=parse_record("version=3.6.7\tpoints=1234\tmaxlvl=7\tdeath=killed by a goblin\n").unwrap();
        assert_eq!((p,d,o.label()),(1234,7,"dead"));
        assert_eq!(parse_record("version=3.6.7\tpoints=50\tmaxlvl=1\tdeath=quit\n").unwrap().2.label(),"quit");
        assert_eq!(parse_record("version=3.6.7\tpoints=50\tmaxlvl=1\tdeath=ascended\n").unwrap().2.label(),"cleared");
    }
    #[test] fn malformed_records_fail() {
        for s in ["","version=3.6.7\tpoints=1\tmaxlvl=1\tdeath=quit",
            "version=3.6.7\tpoints=-1\tmaxlvl=1\tdeath=quit\n",
            "version=3.6.7\tpoints=1\tpoints=2\tmaxlvl=1\tdeath=quit\n",
            "version=3.6.7\tpoints=1\tmaxlvl=9999\tdeath=quit\n"] {assert!(parse_record(s).is_none());}
    }
}
