//! Classic Win32 console I/O; no ConPTY or virtual-terminal processing required.
//! The only supported escape sequences are those emitted by the built-in games.
use std::{io, mem::MaybeUninit, sync::mpsc::SyncSender};

type Handle = isize;
type Bool = i32;
const STD_INPUT_HANDLE: u32 = -10i32 as u32;
const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
const KEY_EVENT: u16 = 1;
const PROCESSED: u32 = 1;
const LINE_INPUT: u32 = 2;
const ECHO_INPUT: u32 = 4;
const QUICK_EDIT: u32 = 0x40;
const EXTENDED_FLAGS: u32 = 0x80;

#[repr(C)]
#[derive(Clone, Copy)]
struct Coord { x: i16, y: i16 }
#[repr(C)]
#[derive(Clone, Copy)]
struct Rect { left: i16, top: i16, right: i16, bottom: i16 }
#[repr(C)]
struct BufferInfo { size: Coord, cursor: Coord, attrs: u16, window: Rect, max: Coord }
#[repr(C)]
#[derive(Clone, Copy)]
struct CursorInfo { size: u32, visible: Bool }
#[repr(C)]
#[derive(Clone, Copy)]
struct KeyEvent { down: Bool, repeat: u16, vk: u16, scan: u16, ch: u16, state: u32 }
#[repr(C)]
union Event { key: KeyEvent, alignment: [u32; 4] }
#[repr(C)]
struct InputRecord { kind: u16, event: Event }

#[link(name = "kernel32")]
extern "system" {
    fn GetStdHandle(which: u32) -> Handle;
    fn GetConsoleMode(handle: Handle, mode: *mut u32) -> Bool;
    fn SetConsoleMode(handle: Handle, mode: u32) -> Bool;
    fn ReadConsoleInputW(handle: Handle, record: *mut InputRecord, count: u32, read: *mut u32) -> Bool;
    fn WriteConsoleW(handle: Handle, text: *const u16, count: u32, written: *mut u32, reserved: *mut core::ffi::c_void) -> Bool;
    fn GetConsoleScreenBufferInfo(handle: Handle, info: *mut BufferInfo) -> Bool;
    fn SetConsoleCursorPosition(handle: Handle, position: Coord) -> Bool;
    fn FillConsoleOutputCharacterW(handle: Handle, ch: u16, count: u32, pos: Coord, written: *mut u32) -> Bool;
    fn FillConsoleOutputAttribute(handle: Handle, attrs: u16, count: u32, pos: Coord, written: *mut u32) -> Bool;
    fn SetConsoleTextAttribute(handle: Handle, attrs: u16) -> Bool;
    fn GetConsoleCursorInfo(handle: Handle, info: *mut CursorInfo) -> Bool;
    fn SetConsoleCursorInfo(handle: Handle, info: *const CursorInfo) -> Bool;
}
fn ok(result: Bool) -> io::Result<()> {
    if result == 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
fn console(which: u32) -> Option<(Handle, u32)> {
    let handle = unsafe { GetStdHandle(which) };
    let mut mode = 0;
    if handle == 0 || handle == -1 || unsafe { GetConsoleMode(handle, &mut mode) } == 0 {
        None
    } else { Some((handle, mode)) }
}

pub(super) struct KeypressMode { pub(super) handle: Handle, original: u32 }
impl KeypressMode {
    pub(super) fn enter() -> io::Result<Option<Self>> {
        let Some((handle, original)) = console(STD_INPUT_HANDLE) else { return Ok(None); };
        let mode = (original | EXTENDED_FLAGS) & !(PROCESSED | LINE_INPUT | ECHO_INPUT | QUICK_EDIT);
        ok(unsafe { SetConsoleMode(handle, mode) })?;
        Ok(Some(Self { handle, original }))
    }
}
impl Drop for KeypressMode {
    fn drop(&mut self) { unsafe { SetConsoleMode(self.handle, self.original); } }
}

fn key_bytes(key: KeyEvent) -> Vec<u8> {
    if key.down == 0 { return Vec::new(); }
    match key.vk {
        0x25 => b"\x1b[D".to_vec(),
        0x26 => b"\x1b[A".to_vec(),
        0x27 => b"\x1b[C".to_vec(),
        0x28 => b"\x1b[B".to_vec(),
        // Ctrl-C is a game quit byte, even on an older console.
        0x43 if key.state & 0x0c != 0 => vec![3],
        _ if (1..=127).contains(&key.ch) => vec![key.ch as u8],
        _ => Vec::new(),
    }
}

pub(super) fn read_keys(handle: Handle, tx: SyncSender<u8>) {
    loop {
        let mut record = MaybeUninit::<InputRecord>::uninit();
        let mut count = 0;
        if unsafe { ReadConsoleInputW(handle, record.as_mut_ptr(), 1, &mut count) } == 0 || count != 1 { break; }
        // Windows initializes the record when it reports one event.
        let record = unsafe { record.assume_init() };
        if record.kind != KEY_EVENT { continue; }
        let key = unsafe { record.event.key };
        let bytes = key_bytes(key);
        for _ in 0..key.repeat.min(64) {
            for &b in &bytes {
                if tx.send(b).is_err() { return; }
            }
        }
    }
}

fn info(handle: Handle) -> io::Result<BufferInfo> {
    let mut value = MaybeUninit::<BufferInfo>::uninit();
    ok(unsafe { GetConsoleScreenBufferInfo(handle, value.as_mut_ptr()) })?;
    Ok(unsafe { value.assume_init() })
}
pub(super) struct Output { handle: Handle, initial: u16, attrs: u16, cursor: CursorInfo, mode: u32 }
impl Output {
    pub(super) fn new() -> io::Result<Option<Self>> {
        let Some((handle, mode)) = console(STD_OUTPUT_HANDLE) else { return Ok(None); };
        let attrs = info(handle)?.attrs;
        let mut cursor = MaybeUninit::<CursorInfo>::uninit();
        ok(unsafe { GetConsoleCursorInfo(handle, cursor.as_mut_ptr()) })?;
        // The classic path explicitly handles colors, screen clearing and cursor
        // placement, whether or not this OS implements ANSI/VT console modes.
        ok(unsafe { SetConsoleMode(handle, (mode | PROCESSED | 2) & !4) })?;
        Ok(Some(Self { handle, initial: attrs, attrs, cursor: unsafe { cursor.assume_init() }, mode }))
    }
    fn text(&self, bytes: &[u8]) -> io::Result<()> {
        let text = std::str::from_utf8(bytes).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid frame UTF-8"))?;
        let wide: Vec<u16> = text.replace("\r\n", "\n").replace('\n', "\r\n").encode_utf16().collect();
        let mut offset = 0;
        while offset < wide.len() {
            let mut written = 0;
            ok(unsafe { WriteConsoleW(self.handle, wide[offset..].as_ptr(), (wide.len()-offset) as u32, &mut written, std::ptr::null_mut()) })?;
            if written == 0 || written as usize > wide.len()-offset { return Err(io::ErrorKind::WriteZero.into()); }
            offset += written as usize;
        }
        Ok(())
    }
    fn home(&self) -> io::Result<()> {
        let w = info(self.handle)?.window;
        ok(unsafe { SetConsoleCursorPosition(self.handle, Coord { x: w.left, y: w.top }) })
    }
    fn clear(&self) -> io::Result<()> {
        let w = info(self.handle)?.window;
        if w.right < w.left || w.bottom < w.top { return Err(io::ErrorKind::InvalidData.into()); }
        let width = (i32::from(w.right)-i32::from(w.left)+1) as u32;
        for y in w.top..=w.bottom {
            let pos = Coord { x: w.left, y };
            let mut written = 0;
            ok(unsafe { FillConsoleOutputCharacterW(self.handle, 32, width, pos, &mut written) })?;
            if written != width { return Err(io::ErrorKind::WriteZero.into()); }
            ok(unsafe { FillConsoleOutputAttribute(self.handle, self.initial, width, pos, &mut written) })?;
            if written != width { return Err(io::ErrorKind::WriteZero.into()); }
        }
        self.home()
    }
    fn control(&mut self, params: &[u8], command: u8) -> io::Result<()> {
        match (params, command) {
            (b"2", b'J') => self.clear(),
            (b"", b'H') => self.home(),
            (b"?25", b'h' | b'l') => {
                let cursor = CursorInfo { visible: i32::from(command == b'h'), ..self.cursor };
                ok(unsafe { SetConsoleCursorInfo(self.handle, &cursor) })
            }
            (_, b'm') => {
                self.attrs = sgr(self.initial, self.attrs, params);
                ok(unsafe { SetConsoleTextAttribute(self.handle, self.attrs) })
            }
            _ => Err(io::Error::new(io::ErrorKind::Unsupported, "unsupported console escape")),
        }
    }
    pub(super) fn write_frame(&mut self, frame: &[u8]) -> io::Result<()> {
        let mut i = 0;
        while i < frame.len() {
            let n = frame[i..].iter().position(|&b| b == 27).unwrap_or(frame.len()-i);
            self.text(&frame[i..i+n])?;
            i += n;
            if i == frame.len() { break; }
            if frame.get(i+1) != Some(&b'[') { return Err(io::ErrorKind::InvalidData.into()); }
            let end = frame[i+2..].iter().position(|&b| (0x40..=0x7e).contains(&b))
                .map(|n| i+2+n).ok_or(io::ErrorKind::InvalidData)?;
            self.control(&frame[i+2..end], frame[end])?;
            i = end+1;
        }
        Ok(())
    }
}
impl Drop for Output {
    fn drop(&mut self) {
        unsafe {
            SetConsoleTextAttribute(self.handle, self.initial);
            SetConsoleCursorInfo(self.handle, &self.cursor);
            SetConsoleMode(self.handle, self.mode);
        }
    }
}

// Convert xterm-256 to the closest of the standard Win32 sixteen colors.
fn color(n: u16) -> u16 {
    const ANSI: [u16; 16] = [0,4,2,6,1,5,3,7,8,12,10,14,9,13,11,15];
    const RGB: [(i32,i32,i32);16] = [(0,0,0),(128,0,0),(0,128,0),(128,128,0),
        (0,0,128),(128,0,128),(0,128,128),(192,192,192),(128,128,128),(255,0,0),
        (0,255,0),(255,255,0),(0,0,255),(255,0,255),(0,255,255),(255,255,255)];
    if n < 16 { return ANSI[n as usize]; }
    let (r,g,b) = if n < 232 {
        let x = (n-16) as usize;
        let levels = [0,95,135,175,215,255];
        (levels[x/36], levels[(x/6)%6], levels[x%6])
    } else {
        let v = 8 + 10*i32::from(n.min(255)-232);
        (v,v,v)
    };
    let index = RGB.iter().enumerate().min_by_key(|(_, p)| (p.0-r).pow(2)+(p.1-g).pow(2)+(p.2-b).pow(2)).unwrap().0;
    ANSI[index]
}
fn sgr(initial: u16, mut attrs: u16, p: &[u8]) -> u16 {
    let values: Vec<u16> = p.split(|&b| b == b';').map(|x| {
        std::str::from_utf8(x).ok().and_then(|v| v.parse().ok()).unwrap_or(0)
    }).collect();
    let mut i = 0;
    while i < values.len() {
        match values[i] {
            0 => attrs = initial,
            1 => attrs |= 8,
            7 => attrs = (attrs & !0xff) | ((attrs & 0xf) << 4) | ((attrs & 0xf0) >> 4),
            n @ 30..=37 => attrs = (attrs & !7) | color(n-30),
            n @ 90..=97 => attrs = (attrs & !15) | color(n-90+8),
            38 if values.get(i+1) == Some(&5) && values.get(i+2).is_some() => {
                attrs = (attrs & !15) | color(values[i+2].min(255));
                i += 2;
            }
            _ => {}
        }
        i += 1;
    }
    attrs
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn structures_match_win32_abi() {
        use std::mem::size_of;
        assert_eq!(size_of::<KeyEvent>(), 16);
        assert_eq!(size_of::<InputRecord>(), 20);
        assert_eq!(size_of::<BufferInfo>(), 22);
        assert_eq!(size_of::<CursorInfo>(), 8);
    }
    #[test]
    fn classic_colors() {
        assert_eq!(sgr(7,7,b"1;91"), 12);
        assert_eq!(sgr(7,7,b"7"), 0x70);
        assert_eq!(sgr(7,0x70,b"0"), 7);
        assert_eq!(sgr(7,7,b"38;5;196"), 12);
    }
    #[test]
    fn immediate_keys() {
        let key = KeyEvent { down:1, repeat:1, vk:0x26, scan:0, ch:0, state:0 };
        assert_eq!(key_bytes(key), b"\x1b[A");
        assert_eq!(key_bytes(KeyEvent{vk:0x43,state:8,..key}), vec![3]);
        assert_eq!(key_bytes(KeyEvent{down:0,..key}), Vec::<u8>::new());
    }
}
