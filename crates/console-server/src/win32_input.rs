//! Which application, if any, asked for win32-input-mode through its output.
//!
//! The server keeps the terminal in that mode for itself while clients read
//! console records, so the terminal's state alone cannot say whether a client
//! reading VT wants its keys that way too. OpenConsole parses all output and
//! simply knows; output passes through here unparsed, so this looks for the
//! one private mode it needs.

const WIN32_INPUT_MODE: u32 = 9001;

/// Finds DECSET and DECRST of win32-input-mode in output, in lists and split
/// across writes too.
#[derive(Default)]
struct ModeScanner {
    /// The end of the previous write, which may hold a sequence's `ESC [`.
    tail: [u8; 2],
    /// Inside `CSI ?`: the number being read, and whether one before it
    /// was the mode.
    list: Option<(u32, bool)>,
}

impl ModeScanner {
    /// The last state `bytes` asked for, if any.
    ///
    /// This runs over everything clients print, so a write without the mode's
    /// digits is only searched at its end, where a sequence may be split.
    /// Drawing is full of other `CSI ?` sequences, and following each of them
    /// cost bulk output two fifths of its throughput.
    fn scan(&mut self, bytes: &[u8]) -> Option<bool> {
        const LONGEST_SPLIT: usize = 64;
        if self.list.is_none()
            && let Some(at) = bytes.len().checked_sub(LONGEST_SPLIT)
            && at >= 2
            && !has_mode_digits(bytes)
        {
            self.tail = [bytes[at - 2], bytes[at - 1]];
            return self.follow(&bytes[at..]);
        }
        self.follow(bytes)
    }

    fn follow(&mut self, bytes: &[u8]) -> Option<bool> {
        let mut asked = None;
        let mut at = 0;
        loop {
            while let Some((number, found)) = self.list {
                let Some(&byte) = bytes.get(at) else {
                    self.tail = [0; 2];
                    return asked;
                };
                at += 1;
                self.list = match byte {
                    b'0'..=b'9' => {
                        let digit = u32::from(byte - b'0');
                        Some((number.saturating_mul(10).saturating_add(digit), found))
                    }
                    b';' => Some((0, found || number == WIN32_INPUT_MODE)),
                    b'h' | b'l' if found || number == WIN32_INPUT_MODE => {
                        asked = Some(byte == b'h');
                        None
                    }
                    _ => None,
                };
            }
            let Some(mark) = bytes[at..].iter().position(|&byte| byte == b'?') else {
                break;
            };
            let mark = at + mark;
            if self.before(bytes, mark, 1) == b'[' && self.before(bytes, mark, 2) == 0x1b {
                self.list = Some((0, false));
            }
            at = mark + 1;
        }
        self.tail = [
            self.before(bytes, bytes.len(), 2),
            self.before(bytes, bytes.len(), 1),
        ];
        asked
    }

    /// The byte `back` places before `at`, reaching into the previous write.
    fn before(&self, bytes: &[u8], at: usize, back: usize) -> u8 {
        match at.checked_sub(back) {
            Some(index) => bytes[index],
            None => self.tail[at + 2 - back],
        }
    }
}

/// Whether "9001" is in `bytes`, compared a block at a time without branching
/// so that it vectorizes.
fn has_mode_digits(bytes: &[u8]) -> bool {
    const BLOCK: usize = 1024;
    let Some(starts) = bytes.len().checked_sub(3) else {
        return false;
    };
    (0..starts).step_by(BLOCK).any(|start| {
        let length = BLOCK.min(starts - start);
        let digit = |offset: usize| &bytes[start + offset..][..length];
        let (first, second, third, fourth) = (digit(0), digit(1), digit(2), digit(3));
        let mut found = 0;
        for index in 0..length {
            found |= u8::from(first[index] == b'9')
                & u8::from(second[index] == b'0')
                & u8::from(third[index] == b'0')
                & u8::from(fourth[index] == b'1');
        }
        found != 0
    })
}

/// The standing request, and the client process that made it.
#[derive(Default)]
pub(crate) struct Win32InputRequest {
    scanner: ModeScanner,
    process: Option<usize>,
}

impl Win32InputRequest {
    pub(crate) fn standing(&self) -> bool {
        self.process.is_some()
    }

    /// Notes what a client's output asks for; Some when it asked anything.
    pub(crate) fn observe(&mut self, bytes: &[u8], process: usize) -> Option<bool> {
        let asked = self.scanner.scan(bytes)?;
        self.process = asked.then_some(process);
        Some(asked)
    }

    /// A client that exits without withdrawing its request must not leave it
    /// to the next one. True when the request was its own.
    pub(crate) fn disconnected(&mut self, process: usize) -> bool {
        self.process.take_if(|owner| *owner == process).is_some()
    }
}

#[cfg(test)]
#[path = "tests/win32_input.rs"]
mod tests;
