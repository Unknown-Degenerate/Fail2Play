//! Bounded input and output shared by every built-in terminal game.
use std::io::{self, Read, Write};
#[cfg(not(windows))]
use std::io::IsTerminal;
use std::sync::mpsc::{self, SyncSender, Receiver};
use std::thread;
use std::time::Duration;

#[cfg(windows)]
mod nt;
#[cfg(windows)]
use nt::KeypressMode;

// Configure the *actual* input terminal, not only the SSH shell wrapper.
// This covers direct cargo runs and Docker exec too. A real TTY must never
// silently fall back to canonical (Enter-buffered) input.
#[cfg(unix)]
struct KeypressMode { original: libc::termios }

#[cfg(unix)]
impl KeypressMode {
    fn enter() -> io::Result<Option<Self>> {
        if !io::stdin().is_terminal() { return Ok(None); } // pipes are already streams
        let mut original=std::mem::MaybeUninit::<libc::termios>::uninit();
        // SAFETY: tcgetattr initializes the object on success; fd 0 is a TTY.
        if unsafe { libc::tcgetattr(libc::STDIN_FILENO,original.as_mut_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let original=unsafe { original.assume_init() };
        let mut mode=original;
        // Leave terminal output processing intact. Control-C is a game quit
        // byte, not an abrupt signal, so normal cleanup/score saving runs.
        mode.c_lflag &= !(libc::ICANON | libc::ECHO | libc::ISIG | libc::IEXTEN);
        mode.c_iflag &= !(libc::IXON | libc::IXOFF | libc::ICRNL | libc::INLCR | libc::IGNCR);
        mode.c_cc[libc::VMIN as usize]=1;
        mode.c_cc[libc::VTIME as usize]=0;
        // SAFETY: mode is a fully initialized termios for this file descriptor.
        if unsafe { libc::tcsetattr(libc::STDIN_FILENO,libc::TCSANOW,&mode) } != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Some(Self{original}))
    }
}
#[cfg(unix)]
impl Drop for KeypressMode {
    fn drop(&mut self) {
        // Best effort if the client has already disconnected.
        unsafe { libc::tcsetattr(libc::STDIN_FILENO,libc::TCSANOW,&self.original); }
    }
}

#[cfg(not(any(unix, windows)))]
struct KeypressMode;
#[cfg(not(any(unix, windows)))]
impl KeypressMode {
    fn enter() -> io::Result<Option<Self>> {
        if io::stdin().is_terminal() {
            return Err(io::Error::new(io::ErrorKind::Unsupported,
                "Interactive local keypress mode requires a Unix PTY; use SSH to a Linux instance"));
        }
        Ok(None)
    }
}

// A bounded asynchronous writer prevents an unresponsive SSH client from blocking
// the game or accumulating unbounded output; a full queue ends the session.
pub(crate) struct FrameWriter {
    pub(crate) tx: SyncSender<Vec<u8>>,
    pub(crate) buf: Vec<u8>,
}
impl Write for FrameWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.buf.len().saturating_add(bytes.len()) > 8192 {
            return Err(io::Error::other("frame exceeds limit"));
        }
        self.buf.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        if self.buf.is_empty() { return Ok(()); }
        self.tx.try_send(std::mem::take(&mut self.buf))
            .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "client output unavailable"))
    }
}


pub(crate) fn run_with_io<F>(game: F) -> io::Result<()>
where F: FnOnce(&mut FrameWriter, Receiver<u8>, bool) -> io::Result<()> {
    let _keypress_mode=KeypressMode::enter()
        .map_err(|e|io::Error::new(e.kind(),format!("cannot enable immediate terminal input: {e}")))?;
    #[cfg(windows)]
    let console_input = _keypress_mode.as_ref().map(|mode| mode.handle);
    #[cfg(windows)]
    let mut console_output = nt::Output::new()?;
    let (tx, rx) = mpsc::sync_channel::<u8>(64);
    thread::spawn(move || {
        #[cfg(windows)]
        if let Some(handle) = console_input {
            nt::read_keys(handle, tx);
            return;
        }
        let stdin = io::stdin();
        let mut input = stdin.lock();
        let mut byte=[0u8;1];
        loop {
            match input.read(&mut byte) {
                Ok(0)=>break,
                Ok(_)=>if tx.send(byte[0]).is_err(){break;},
                Err(e) if e.kind()==io::ErrorKind::Interrupted=>continue,
                Err(_)=>break,
            }
        }
    });
    #[cfg(windows)]
    let interactive = console_output.is_some();
    #[cfg(not(windows))]
    let interactive = io::stdout().is_terminal();
    let (frame_tx, frame_rx) = mpsc::sync_channel::<Vec<u8>>(4);
    let (done_tx, done_rx) = mpsc::channel();
    thread::spawn(move || {
        let stdout = io::stdout();
        let mut out = stdout.lock();
        for frame in frame_rx {
            #[cfg(windows)]
            if let Some(console) = console_output.as_mut() {
                if console.write_frame(&frame).is_err() { break; }
                continue;
            }
            if out.write_all(&frame).and_then(|_| out.flush()).is_err() { break; }
        }
        #[cfg(windows)]
        drop(console_output);
        let _ = done_tx.send(());
    });
    let mut writer = FrameWriter { tx: frame_tx, buf: Vec::new() };
    let result = game(&mut writer, rx, interactive);
    drop(writer);
    // A blocked output thread cannot prolong the session indefinitely.
    let _ = done_rx.recv_timeout(Duration::from_secs(2));
    result
}
