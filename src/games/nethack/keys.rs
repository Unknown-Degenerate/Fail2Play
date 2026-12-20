//! Translate terminal cursor-key sequences into native NetHack movement digits.
//! The Unix tty port reads bytes, not curses KEY_UP/KEY_DOWN values.
use std::{collections::VecDeque, time::{Duration, Instant}};

const ESC: u8 = 0x1b;
const ESC_TIMEOUT: Duration = Duration::from_millis(150);
const MAX_SEQUENCE: usize = 16;

#[derive(Default)]
pub(super) struct Keys {
    sequence: Vec<u8>,
    last: Option<Instant>,
    ready: VecDeque<u8>,
}

impl Keys {
    // The caller drains decoded bytes before feeding more input, so the
    // queue holds at most two bytes (a literal Escape plus the next key).
    pub(super) fn pop(&mut self) -> Option<u8> { self.ready.pop_front() }

    pub(super) fn expire(&mut self, now: Instant) {
        if self.last.is_some_and(|last| now.saturating_duration_since(last) >= ESC_TIMEOUT) {
            // Escape by itself must still cancel native menus.
            if self.sequence.as_slice() == [ESC] { self.ready.push_back(ESC); }
            // Never forward an incomplete terminal control sequence.
            self.sequence.clear();
            self.last = None;
        }
    }

    pub(super) fn feed(&mut self, byte: u8, now: Instant) {
        self.expire(now);
        match self.sequence.as_slice() {
            [] => self.literal(byte, now),
            [ESC] if byte == b'[' || byte == b'O' => {
                self.sequence.push(byte);
                self.last = Some(now);
            }
            [ESC] => {
                self.ready.push_back(ESC);
                self.sequence.clear();
                self.last = None;
                self.literal(byte, now);
            }
            _ if byte == ESC => {
                // Recover from a truncated escape sequence.
                self.sequence.clear();
                self.literal(byte, now);
            }
            _ => {
                if (0x40..=0x7e).contains(&byte) {
                    let prefix = self.sequence[1];
                    let params = &self.sequence[2..];
                    // CSI cursor keys (including common modifier parameters)
                    // and SS3/application cursor keys both use A/B/C/D.
                    if (prefix == b'[' && params.iter().all(|b| b.is_ascii_digit() || *b == b';'))
                        || (prefix == b'O' && params.is_empty()) {
                        if let Some(key) = match byte {
                            b'A' => Some(b'8'), b'B' => Some(b'2'),
                            b'C' => Some(b'6'), b'D' => Some(b'4'), _ => None
                        } { self.ready.push_back(key); }
                    }
                    // xterm application keypad mode sends SS3 p..y for
                    // keypad digits 0..9. Preserve the digits so the engine
                    // can distinguish gameplay movement from menu/text input.
                    if prefix == b'O' && params.is_empty() {
                        match byte {
                            b'p'..=b'y' => self.ready.push_back(b'0' + byte - b'p'),
                            b'M' => self.ready.push_back(b'\r'),
                            b'n' => self.ready.push_back(b'.'),
                            _ => {}
                        }
                    }
                    // Other terminal escape sequences are not NetHack commands.
                    self.sequence.clear();
                    self.last = None;
                } else if self.sequence.len() < MAX_SEQUENCE && (0x20..=0x3f).contains(&byte) {
                    self.sequence.push(byte);
                    self.last = Some(now);
                } else {
                    self.sequence.clear();
                    self.last = None;
                }
            }
        }
    }

    fn literal(&mut self, byte: u8, now: Instant) {
        if byte == ESC {
            self.sequence.push(byte);
            self.last = Some(now);
        } else { self.ready.push_back(byte); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn decode(input: &[u8]) -> Vec<u8> {
        let mut d = Keys::default();
        let now = Instant::now();
        let mut result = Vec::new();
        for byte in input {
            d.feed(*byte, now);
            while let Some(b) = d.pop() { result.push(b); }
        }
        d.expire(now + ESC_TIMEOUT);
        while let Some(b) = d.pop() { result.push(b); }
        result
    }

    #[test] fn all_arrow_forms_are_native_moves() {
        assert_eq!(decode(b"\x1b[A\x1b[B\x1b[C\x1b[D"), b"8264");
        assert_eq!(decode(b"\x1bOA\x1bOB\x1bOC\x1bOD"), b"8264");
        assert_eq!(decode(b"\x1b[1;2A\x1b[1;5D"), b"84");
    }

    #[test] fn application_keypad_preserves_digits() {
        assert_eq!(decode(b"\x1bOp\x1bOq\x1bOr\x1bOs\x1bOt\x1bOu\x1bOv\x1bOw\x1bOx\x1bOy"), b"0123456789");
        assert_eq!(decode(b"\x1bOM\x1bOn"), b"\r.");
    }

    #[test] fn preserves_native_commands_without_enter() {
        assert_eq!(decode(b"hjklyubn.wasd,ie#quit\r"), b"hjklyubn.wasd,ie#quit\r");
        assert_eq!(decode(b"\x1b"), b"\x1b");
        assert_eq!(decode(b"\x1bi"), b"\x1bi");
    }

    #[test] fn ignores_nonmovement_sequences_and_incomplete_prefixes() {
        assert_eq!(decode(b"\x1b[5~\x1bOP\x1b[Hh"), b"h");
        assert!(decode(b"\x1b[").is_empty());
    }

    #[test] fn split_arrow_and_escape_timeout() {
        let mut d = Keys::default();
        let now = Instant::now();
        d.feed(ESC, now);
        assert_eq!(d.pop(), None);
        d.feed(b'[', now + Duration::from_millis(50));
        assert_eq!(d.pop(), None);
        d.feed(b'C', now + Duration::from_millis(100));
        assert_eq!(d.pop(), Some(b'6'));
        d.feed(ESC, now + Duration::from_millis(150));
        d.expire(now + Duration::from_millis(299));
        assert_eq!(d.pop(), None);
        d.expire(now + Duration::from_millis(300));
        assert_eq!(d.pop(), Some(ESC));
    }
}
