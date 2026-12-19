//! Allowlisted static upstream tty engines. Private PTY and state; no shell.
use super::nethack::sandbox;
use crate::{games::GameId,score::{Outcome,Recorder},terminal};
use std::{fs::{self,File,OpenOptions},io::{self,Read,Write},os::{fd::{AsRawFd,FromRawFd},unix::{fs::OpenOptionsExt,process::CommandExt}},path::{Path,PathBuf},process::{Child,Command,Stdio},sync::mpsc::TryRecvError,time::{Duration,Instant}};

pub(super) struct Engine {
    pub game:GameId,
    pub file:&'static str,
    pub version:&'static str,
    pub minimum:(u16,u16),
    pub prepare:fn(&Path,&Path)->io::Result<()>,
    pub configure:fn(&mut Command,&Path,&Path),
    pub score:fn(&Path)->Option<(u64,u16,Outcome)>,
}
struct Area(PathBuf);
impl Area {
    fn new()->io::Result<Self>{
        let mut name=b"/tmp/f2p-ext-XXXXXX\0".to_vec();
        if unsafe{libc::mkdtemp(name.as_mut_ptr().cast())}.is_null(){return Err(io::Error::last_os_error());}
        name.pop();Ok(Self(PathBuf::from(String::from_utf8(name).unwrap())))
    }
}
impl Drop for Area{fn drop(&mut self){let _=fs::remove_dir_all(&self.0);}}
struct Running(Child);
impl Drop for Running{fn drop(&mut self){let _=self.0.kill();let _=self.0.wait();}}
fn pty(minimum:(u16,u16))->io::Result<(File,File)>{
    let mut size=libc::winsize{ws_row:40,ws_col:120,ws_xpixel:0,ws_ypixel:0};
    if unsafe{libc::ioctl(0,libc::TIOCGWINSZ,&mut size)}!=0{
        size.ws_row=40;size.ws_col=120;
    }
    if size.ws_col<minimum.0||size.ws_row<minimum.1{
        return Err(io::Error::new(io::ErrorKind::InvalidInput,format!("Terminal must be at least {} columns by {} rows",minimum.0,minimum.1)));
    }
    size.ws_col=size.ws_col.min(200);size.ws_row=size.ws_row.min(100);
    let(mut m,mut s)=(-1,-1);
    if unsafe{libc::openpty(&mut m,&mut s,std::ptr::null_mut(),std::ptr::null_mut(),&size)}!=0{return Err(io::Error::last_os_error());}
    let(m,s)=unsafe{(File::from_raw_fd(m),File::from_raw_fd(s))};
    for f in [&m,&s]{if unsafe{libc::fcntl(f.as_raw_fd(),libc::F_SETFD,libc::FD_CLOEXEC)}<0{return Err(io::Error::last_os_error());}}
    if unsafe{libc::fcntl(m.as_raw_fd(),libc::F_SETFL,libc::O_NONBLOCK)}<0{return Err(io::Error::last_os_error());}
    Ok((m,s))
}
fn spawn(spec:&Engine,root:&Path,area:&Path,slave:File)->io::Result<Running>{
    let executable=root.join(spec.file);
    let filter=sandbox::filter();
    let (mut cmd,rules,policy);
    if sandbox::landlock_abi()>=3{
        rules=Some(sandbox::rules_for(root,area,spec.file)?);policy=None;
        let fd=rules.as_ref().unwrap().as_raw_fd();
        cmd=Command::new(&executable);
        let parent=unsafe{libc::getpid()};
        unsafe{cmd.pre_exec(move||{
            sandbox::limit_child()?;
            if libc::prctl(libc::PR_SET_PDEATHSIG,libc::SIGKILL,0,0,0)<0||libc::getppid()!=parent{return Err(io::Error::other("parent disappeared"));}
            if libc::setsid()<0||libc::ioctl(0,libc::TIOCSCTTY,0)<0{return Err(io::Error::last_os_error());}
            sandbox::restrict(fd,&filter)
        });}
    }else{
        rules=None;policy=Some(sandbox::policy_file()?);
        let fd=policy.as_ref().unwrap().as_raw_fd();
        cmd=Command::new("/usr/bin/bwrap");
        cmd.args(["--unshare-user","--unshare-pid","--unshare-ipc","--unshare-uts","--die-with-parent","--as-pid-1","--new-session","--cap-drop","ALL","--dev","/dev","--ro-bind"])
            .arg(root).arg(root).arg("--bind").arg(area).arg(area).args(["--remount-ro","/","--chdir"]).arg(area)
            .args(["--seccomp",&fd.to_string(),"--"]).arg(&executable);
        unsafe{cmd.pre_exec(move||{
            sandbox::limit_child()?;
            if libc::fcntl(fd,libc::F_SETFD,0)<0{return Err(io::Error::last_os_error());}Ok(())
        });}
    }
    cmd.env_clear().env("TERM","xterm").env("TERMINFO",root.join("terminfo")).env("HOME",area)
        .env("USER","player").env("LOGNAME","player").env("LC_ALL","C").env("TZ","UTC0")
        .current_dir(area).stdin(Stdio::from(slave.try_clone()?)).stdout(Stdio::from(slave.try_clone()?)).stderr(Stdio::from(slave));
    (spec.configure)(&mut cmd,root,area);
    let child=cmd.spawn()?;drop(rules);drop(policy);Ok(Running(child))
}
pub(super) fn bounded_read(path:&Path,max:u64)->Option<Vec<u8>>{
    let f=OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW|libc::O_NONBLOCK).open(path).ok()?;
    let m=f.metadata().ok()?;if !m.is_file()||m.len()>max{return None;}
    let mut data=Vec::new();f.take(max+1).read_to_end(&mut data).ok()?;
    (data.len() as u64<=max).then_some(data)
}
pub(super) fn launch(spec:Engine)->io::Result<()>{
    let local=PathBuf::from(format!(".{}",spec.game.id()));
    let root=if std::env::var_os("SSH_CONNECTION").is_none()&&std::env::args().nth(1).as_deref()==Some("--game")&&local.is_dir(){local}
        else{PathBuf::from("/opt/fail2play").join(spec.game.id())};
    let root=root.canonicalize().map_err(|_|io::Error::new(io::ErrorKind::NotFound,format!("Install {} with scripts/build-{}.sh",spec.game.id(),spec.game.id())))?;
    if fs::read_to_string(root.join("engine-version")).ok().as_deref()!=Some(spec.version){
        return Err(io::Error::new(io::ErrorKind::InvalidData,"Engine build version mismatch"));
    }
    let area=Area::new()?;(spec.prepare)(&root,&area.0)?;
    let (mut master,slave)=pty(spec.minimum)?;
    let recorder=Recorder::from_session(spec.game);
    terminal::run_with_io(|out,input,_|{
        let start=Instant::now();let mut child=spawn(&spec,&root,&area.0,slave)?;
        let mut outcome=Outcome::Disconnect;let mut buf=[0u8;4096];
        let mut pending=Vec::with_capacity(16);let mut last_input=Instant::now();let mut next_write=Instant::now();
        let mut eof=false;let mut normal=false;
        'session:loop{
            let exited=child.0.try_wait()?;
            match master.read(&mut buf){
                Ok(n) if n>0=>{out.write_all(&buf[..n])?;out.flush()?;}
                Ok(_)=>{eof=true;}
                Err(e) if e.kind()==io::ErrorKind::WouldBlock=>{}
                Err(e) if e.raw_os_error()==Some(libc::EIO)=>{eof=true;}
                Err(e)=>return Err(e),
            }
            if let Some(s)=exited{if eof{normal=s.success();if !normal{
                let local=std::env::var_os("SSH_CONNECTION").is_none()&&std::env::var_os("SSH_TTY").is_none();
                return Err(io::Error::other(if local{format!("Native engine exited unsuccessfully ({s})")}else{"Native engine exited unsuccessfully".into()}));
            }break;}}
            if !eof{
                if pending.is_empty(){
                    for _ in 0..16{match input.try_recv(){
                        Ok(3)=>{outcome=Outcome::Quit;break 'session;}
                        Ok(b)=>{pending.push(b);last_input=Instant::now();}
                        Err(TryRecvError::Empty)=>break,
                        Err(TryRecvError::Disconnected)=>break 'session,
                    }}
                }
                if !pending.is_empty()&&Instant::now()>=next_write{
                    match master.write(&pending){
                        Ok(n)=>{pending.drain(..n);next_write=Instant::now()+Duration::from_millis(25);}
                        Err(e) if e.kind()==io::ErrorKind::WouldBlock=>{}
                        Err(e) if e.raw_os_error()==Some(libc::EIO)=>{eof=true;}
                        Err(e)=>return Err(e),
                    }
                }
            }
            if start.elapsed()>=Duration::from_secs(4*3600)||last_input.elapsed()>=Duration::from_secs(1800){break;}
            std::thread::sleep(Duration::from_millis(10));
        }
        drop(child);
        if let Some(r)=recorder{
            let (points,depth,result)=(spec.score)(&area.0).unwrap_or((0,0,if normal{Outcome::Quit}else{outcome}));
            r.save(points,depth,start.elapsed().as_secs(),result).map_err(io::Error::other)?;
        }
        out.write_all(b"\x1b[0m\x1b[?1049l\x1b[?25h\r\nACCESS DENIED\r\n")?;out.flush()
    })
}
