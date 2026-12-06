//! Flicker-free diff-buffered terminal display powered by `crossterm`.

use std::io::{self, BufWriter, Stdout, Write};
use std::time::Duration;

use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyModifiers};
use crossterm::execute;
use crossterm::terminal::{
    self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
    enable_raw_mode,
};

/// High-level user input events polled during interactive/animated sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputAction {
    Quit,
    TogglePause,
    NextCharacter,
    PrevCharacter,
    NextGroup,
    ToggleMode,
    NextPalette,
    SetExpression(usize),
    Tilt(i8, i8), // (dyaw, dpitch)
    ResetView,
    ToggleMorph,
}

/// Alternate-screen, diff-buffered ANSI terminal presenter.
pub struct TerminalDisplay {
    out: BufWriter<Stdout>,
    prev_lines: Vec<String>,
    prev_status: String,
    raw_mode: bool,
    alt_screen: bool,
}

impl TerminalDisplay {
    /// Enter alternate screen, hide the cursor, and optionally enable raw keyboard input.
    pub fn enter(raw_mode: bool) -> io::Result<Self> {
        let mut out = BufWriter::with_capacity(64 * 1024, io::stdout());
        execute!(out, EnterAlternateScreen, Hide, Clear(ClearType::All))?;
        if raw_mode {
            enable_raw_mode()?;
        }
        Ok(Self {
            out,
            prev_lines: Vec::new(),
            prev_status: String::new(),
            raw_mode,
            alt_screen: true,
        })
    }

    /// Current terminal `(cols, rows)` with safe minimum bounds.
    pub fn size() -> (usize, usize) {
        let (c, r) = terminal::size().unwrap_or((100, 34));
        (c.max(24) as usize, r.max(12) as usize)
    }

    /// Render lines using line-level diffing so unchanged rows transmit zero bytes.
    pub fn draw(&mut self, lines: &[String], status_bar: Option<&str>) -> io::Result<()> {
        if self.prev_lines.len() != lines.len() {
            execute!(self.out, Clear(ClearType::All))?;
            self.prev_lines.clear();
            self.prev_status.clear();
        }

        for (y, line) in lines.iter().enumerate() {
            let changed = self.prev_lines.get(y).map(|p| p != line).unwrap_or(true);
            if changed {
                execute!(self.out, MoveTo(0, y as u16))?;
                self.out.write_all(line.as_bytes())?;
                self.out.write_all(b"\x1b[0K")?;
            }
        }

        if let Some(status) = status_bar {
            if self.prev_status != status {
                let y = lines.len() as u16;
                execute!(self.out, MoveTo(0, y))?;
                self.out.write_all(b"\x1b[38;2;140;165;195m")?;
                self.out.write_all(status.as_bytes())?;
                self.out.write_all(b"\x1b[0m\x1b[0K")?;
                self.prev_status.clear();
                self.prev_status.push_str(status);
            }
        }

        self.out.flush()?;
        self.prev_lines = lines.to_vec();
        Ok(())
    }

    /// Non-blocking poll for keyboard input actions.
    pub fn poll_action(timeout: Duration) -> io::Result<Option<InputAction>> {
        if !event::poll(timeout)? {
            return Ok(None);
        }
        let ev = event::read()?;
        Ok(match ev {
            Event::Key(KeyEvent {
                code, modifiers, ..
            }) => {
                if modifiers.contains(KeyModifiers::CONTROL) && code == KeyCode::Char('c') {
                    return Ok(Some(InputAction::Quit));
                }
                match code {
                    KeyCode::Char('q') | KeyCode::Char('Q') | KeyCode::Esc => {
                        Some(InputAction::Quit)
                    }
                    KeyCode::Char(' ') => Some(InputAction::TogglePause),
                    KeyCode::Tab | KeyCode::Char('n') | KeyCode::Char('N') => {
                        Some(InputAction::NextCharacter)
                    }
                    KeyCode::BackTab | KeyCode::Char('p') | KeyCode::Char('P') => {
                        Some(InputAction::PrevCharacter)
                    }
                    KeyCode::Char('m') | KeyCode::Char('M') => Some(InputAction::ToggleMode),
                    KeyCode::Char('c') | KeyCode::Char('C') => Some(InputAction::NextPalette),
                    KeyCode::Char('l') | KeyCode::Char('L') => Some(InputAction::ToggleMorph),
                    KeyCode::Char('g') | KeyCode::Char('G') => Some(InputAction::NextGroup),
                    KeyCode::Char('r') | KeyCode::Char('R') => Some(InputAction::ResetView),
                    KeyCode::Left => Some(InputAction::Tilt(-1, 0)),
                    KeyCode::Right => Some(InputAction::Tilt(1, 0)),
                    KeyCode::Up => Some(InputAction::Tilt(0, 1)),
                    KeyCode::Down => Some(InputAction::Tilt(0, -1)),
                    KeyCode::Char(d @ '1'..='8') => {
                        Some(InputAction::SetExpression((d as u8 - b'1') as usize))
                    }
                    _ => None,
                }
            }
            _ => None,
        })
    }

    pub fn restore(&mut self) {
        if self.raw_mode {
            let _ = disable_raw_mode();
            self.raw_mode = false;
        }
        if self.alt_screen {
            let _ = execute!(self.out, Show, LeaveAlternateScreen);
            let _ = self.out.flush();
            self.alt_screen = false;
        }
    }
}

impl Drop for TerminalDisplay {
    fn drop(&mut self) {
        self.restore();
    }
}
