//! Push-to-talk capture through PipeWire's `pw-record`.
//! The mic is only opened between hold-start and Super-release; nothing runs while idle.

use std::io;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};

pub struct Recorder {
    child: Child,
    pub path: PathBuf,
}

impl Recorder {
    /// Starts recording 16 kHz mono s16 WAV (what Whisper expects).
    pub fn start() -> io::Result<Self> {
        let path = std::env::temp_dir().join(format!("dankos-copilot-{}.wav", std::process::id()));
        let child = Command::new("pw-record")
            .args(["--rate", "16000", "--channels", "1", "--format", "s16"])
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Self { child, path })
    }

    /// Stops recording (SIGINT lets pw-record finish the WAV header) and returns the WAV bytes.
    pub fn stop(mut self) -> io::Result<Vec<u8>> {
        unsafe { libc::kill(self.child.id() as libc::pid_t, libc::SIGINT) };
        let _ = self.child.wait();
        let wav = std::fs::read(&self.path);
        let _ = std::fs::remove_file(&self.path);
        wav
    }
}
