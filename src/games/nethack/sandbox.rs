//! Linux-only confinement: filesystem allowlist plus a syscall allowlist.
//! No sandbox fallback to an unrestricted executable.
use std::{fs::File, io, os::fd::{AsRawFd, FromRawFd, RawFd}, path::Path};

const EXEC: u64 = 1;
const WRITE: u64 = 1 << 1;
const READ: u64 = 1 << 2;
const READ_DIR: u64 = 1 << 3;
const ALL_FS: u64 = (1 << 15) - 1; // Landlock ABI 3 (including truncate).
#[repr(C)]
struct PathRule { access: u64, fd: i32, pad: i32 }

fn cv(ret: libc::c_long) -> io::Result<()> {
    if ret < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
pub fn landlock_abi() -> i64 {
    unsafe { libc::syscall(libc::SYS_landlock_create_ruleset, 0usize, 0usize, 1u32) as i64 }
}
pub fn rules(root: &Path, area: &Path) -> io::Result<File> {
    rules_for(root, area, "nethack")
}
pub fn rules_for(root: &Path, area: &Path, engine:&str) -> io::Result<File> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let rights = ALL_FS;
    let fd = unsafe { libc::syscall(libc::SYS_landlock_create_ruleset, &rights, 8usize, 0u32) };
    cv(fd)?;
    let rules = unsafe { File::from_raw_fd(fd as RawFd) };
    let add = |path: &Path, access: u64| -> io::Result<()> {
        let name = CString::new(path.as_os_str().as_bytes())?;
        let fd = unsafe { libc::open(name.as_ptr(), libc::O_PATH | libc::O_CLOEXEC) };
        if fd < 0 { return Err(io::Error::last_os_error()); }
        let file = unsafe { File::from_raw_fd(fd) };
        let rule = PathRule { access, fd: file.as_raw_fd(), pad: 0 };
        cv(unsafe { libc::syscall(libc::SYS_landlock_add_rule, rules.as_raw_fd(), 1u32, &rule, 0u32) })
    };
    add(root, READ | READ_DIR)?;
    add(&root.join(engine), EXEC | READ)?;
    add(area, ALL_FS & !EXEC & !(1 << 6) & !(1 << 9) & !(1 << 10) & !(1 << 11))?;
    add(Path::new("/dev/urandom"), READ)?;
    add(Path::new("/dev/null"), READ | WRITE)?;
    Ok(rules)
}

const LD: u16 = 0x20;
const JEQ: u16 = 0x15;
const RET: u16 = 0x06;
const ALLOW: u32 = 0x7fff0000;
const DENY: u32 = 0x00050000 | libc::EPERM as u32;
fn ins(code: u16, jt: u8, jf: u8, k: u32) -> libc::sock_filter {
    libc::sock_filter { code, jt, jf, k }
}
/// Unknown syscalls are denied. No sockets, process creation, ptrace, signals
/// to other processes, namespace operations, device control or IPC primitives.
pub fn filter() -> Vec<libc::sock_filter> {
    #[cfg(target_arch="x86_64")]
    const ARCH: u32 = 0xc000003e;
    #[cfg(target_arch="aarch64")]
    const ARCH: u32 = 0xc00000b7;
    let mut f = vec![ins(LD,0,0,4), ins(JEQ,1,0,ARCH),
                     ins(RET,0,0,0x80000000), ins(LD,0,0,0)];
    // ioctl only on terminal requests; reject TIOCSTI and TIOCLINUX explicitly
    // by allowing no other command. glibc >= 2.42 uses the Linux termios2
    // requests instead of the legacy termios requests for tcgetattr/tcsetattr.
    // Both families are needed for the private PTY on supported Linux hosts.
    // fcntl excludes F_SETOWN / F_SETSIG.
    for (sys, arg, permitted) in [
        (libc::SYS_ioctl, 24u32, vec![libc::TCGETS as u32,libc::TCSETS as u32,
            libc::TCSETSW as u32,libc::TCSETSF as u32,
            libc::TCGETS2 as u32,libc::TCSETS2 as u32,
            libc::TCSETSW2 as u32,libc::TCSETSF2 as u32,
            libc::TIOCGWINSZ as u32,
            libc::FIONREAD as u32,libc::TIOCGPGRP as u32]),
        (libc::SYS_fcntl, 24u32, vec![libc::F_GETFD as u32,libc::F_SETFD as u32,
            libc::F_GETFL as u32,libc::F_SETFL as u32,libc::F_DUPFD as u32,
            libc::F_DUPFD_CLOEXEC as u32,libc::F_GETLK as u32,libc::F_SETLK as u32,libc::F_SETLKW as u32]),
        (libc::SYS_prlimit64,16u32,vec![0]),
    ] {
        f.push(ins(JEQ,0,(2*permitted.len()+2) as u8,sys as u32));
        f.push(ins(LD,0,0,arg));
        for v in permitted { f.push(ins(JEQ,0,1,v)); f.push(ins(RET,0,0,ALLOW)); }
        f.push(ins(RET,0,0,DENY));
    }
    let common = [
        libc::SYS_read, libc::SYS_write, libc::SYS_openat, libc::SYS_close,
        libc::SYS_fstat, libc::SYS_newfstatat, libc::SYS_faccessat, libc::SYS_faccessat2,
        libc::SYS_lseek, libc::SYS_mmap, libc::SYS_mprotect, libc::SYS_munmap,
        libc::SYS_mremap, libc::SYS_madvise, libc::SYS_brk, libc::SYS_rt_sigaction,
        libc::SYS_rt_sigprocmask, libc::SYS_rt_sigreturn, libc::SYS_pread64,
        libc::SYS_readv, libc::SYS_writev, libc::SYS_ppoll, libc::SYS_pselect6,
        libc::SYS_nanosleep, libc::SYS_clock_nanosleep, libc::SYS_clock_gettime,
        libc::SYS_gettimeofday, libc::SYS_getuid, libc::SYS_geteuid, libc::SYS_getgid,
        libc::SYS_getegid, libc::SYS_getpid, libc::SYS_getppid, libc::SYS_gettid,
        libc::SYS_getrandom, libc::SYS_uname, libc::SYS_getcwd, libc::SYS_chdir,
        libc::SYS_unlinkat, libc::SYS_renameat, libc::SYS_renameat2, libc::SYS_mkdirat,
        libc::SYS_linkat, libc::SYS_readlinkat,
        libc::SYS_fsync, libc::SYS_fdatasync, libc::SYS_ftruncate, libc::SYS_truncate,
        libc::SYS_getdents64, libc::SYS_fstatfs, libc::SYS_statfs, libc::SYS_dup,
        libc::SYS_dup3, libc::SYS_pipe2, libc::SYS_set_tid_address,
        libc::SYS_set_robust_list, libc::SYS_rseq, libc::SYS_getrusage,
        libc::SYS_setuid, libc::SYS_setgid, libc::SYS_umask, libc::SYS_sigaltstack,
        libc::SYS_restart_syscall, libc::SYS_futex, libc::SYS_execve,
        libc::SYS_exit, libc::SYS_exit_group, libc::SYS_statx,
    ];
    #[cfg(target_arch="x86_64")]
    let extra = [libc::SYS_arch_prctl,libc::SYS_creat,libc::SYS_open,libc::SYS_stat,libc::SYS_lstat,
        libc::SYS_access,libc::SYS_poll,libc::SYS_select,libc::SYS_time,libc::SYS_unlink,
        libc::SYS_rename,libc::SYS_mkdir,libc::SYS_rmdir,libc::SYS_link,libc::SYS_readlink,
        libc::SYS_dup2,libc::SYS_pipe,libc::SYS_getrlimit];
    #[cfg(target_arch="aarch64")]
    let extra: [libc::c_long; 0] = [];
    for sys in common.into_iter().chain(extra) {
        f.push(ins(JEQ,0,1,sys as u32)); f.push(ins(RET,0,0,ALLOW));
    }
    f.push(ins(RET,0,0,DENY));
    f
}

pub fn policy_file() -> io::Result<File> {
    use std::io::{Seek, Write};
    let fd = unsafe { libc::memfd_create(c"f2p-seccomp".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 { return Err(io::Error::last_os_error()); }
    let mut file = unsafe { File::from_raw_fd(fd) };
    let f = filter();
    let bytes = unsafe { std::slice::from_raw_parts(f.as_ptr().cast::<u8>(), f.len()*8) };
    file.write_all(bytes)?;
    file.rewind()?;
    Ok(file)
}

pub fn limit_child() -> io::Result<()> {
    // Never inherit arbitrary SSH/parent descriptors into the guest. Keep
    // Rust's exec error pipe usable until exec and let the bwrap caller
    // explicitly re-enable its one seccomp policy descriptor.
    cv(unsafe { libc::syscall(libc::SYS_close_range,3u32,u32::MAX,4u32) })?;
    for (resource, max) in [(libc::RLIMIT_CORE,0), (libc::RLIMIT_FSIZE,2*1024*1024u64),
                            (libc::RLIMIT_NOFILE,64)] {
        let lim = libc::rlimit { rlim_cur: max, rlim_max: max };
        cv(unsafe { libc::setrlimit(resource,&lim) } as libc::c_long)?;
    }
    cv(unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS,1,0,0,0) } as libc::c_long)
}
pub fn restrict(fd: RawFd, f: &[libc::sock_filter]) -> io::Result<()> {
    cv(unsafe { libc::syscall(libc::SYS_landlock_restrict_self,fd,0u32) })?;
    let prog = libc::sock_fprog { len:f.len() as u16, filter:f.as_ptr() as *mut _ };
    cv(unsafe { libc::prctl(libc::PR_SET_SECCOMP,libc::SECCOMP_MODE_FILTER,&prog,0,0) } as libc::c_long)
}
