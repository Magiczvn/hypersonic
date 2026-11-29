//! One bot executable speaking the CodinGame protocol over stdin/stdout.

use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

pub struct BotProcess {
    child: Child,
    stdin: ChildStdin,
    /// Lines the bot printed, read by a helper thread so that waits can time out.
    lines: Receiver<String>,
}

pub enum Reply {
    Line(String, Duration),
    Timeout,
    /// The process ended or closed its output.
    Gone,
}

impl BotProcess {
    /// `stderr`: file for the bot's debug output (discarded when `None`).
    pub fn spawn(exe: &Path, stderr: Option<std::fs::File>) -> io::Result<BotProcess> {
        let err = stderr.map_or_else(Stdio::null, Stdio::from);
        let mut child = Command::new(exe).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(err).spawn()?;
        let stdin = child.stdin.take().ok_or_else(|| io::Error::other("no stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| io::Error::other("no stdout"))?;
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(BotProcess { child, stdin, lines })
    }

    pub fn send(&mut self, text: &str) -> io::Result<()> {
        self.stdin.write_all(text.as_bytes())?;
        self.stdin.flush()
    }

    /// Waits for the next line; the duration is measured from `since` (when the input was sent).
    pub fn receive(&self, since: Instant, timeout: Duration) -> Reply {
        let left = timeout.saturating_sub(since.elapsed());
        match self.lines.recv_timeout(left) {
            Ok(line) => Reply::Line(line, since.elapsed()),
            Err(RecvTimeoutError::Timeout) => Reply::Timeout,
            Err(RecvTimeoutError::Disconnected) => Reply::Gone,
        }
    }
}

impl Drop for BotProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
