//! Only the child spawned for a local quota check can be stopped.
use std::{
    io::{self, Read},
    process::{Command, Output, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};
pub type Cancel = Arc<AtomicBool>;
pub trait LimitedCommand {
    fn limited(&mut self, timeout: Duration, cancel: &AtomicBool) -> io::Result<Output>;
}
fn drain(mut pipe: impl Read + Send + 'static) -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut data = vec![];
        let mut buf = [0; 8192];
        while let Ok(n) = pipe.read(&mut buf) {
            if n == 0 {
                break;
            }
            if data.len() < 4 * 1024 * 1024 {
                data.extend_from_slice(&buf[..n]);
            }
        }
        let _ = tx.send(data);
    });
    rx
}
impl LimitedCommand for Command {
    fn limited(&mut self, timeout: Duration, cancel: &AtomicBool) -> io::Result<Output> {
        if cancel.load(Ordering::SeqCst) {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let mut child = self
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let stdout = drain(child.stdout.take().unwrap());
        let stderr = drain(child.stderr.take().unwrap());
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait()? {
                let receive = |rx: mpsc::Receiver<Vec<u8>>| {
                    rx.recv_timeout(Duration::from_secs(1)).unwrap_or_default()
                };
                return Ok(Output {
                    status,
                    stdout: receive(stdout),
                    stderr: receive(stderr),
                });
            }
            let cancelled = cancel.load(Ordering::SeqCst);
            if cancelled || started.elapsed() > timeout {
                let _ = child.kill();
                let _ = child.wait();
                return Err(if cancelled {
                    io::ErrorKind::Interrupted
                } else {
                    io::ErrorKind::TimedOut
                }
                .into());
            }
            thread::sleep(Duration::from_millis(80));
        }
    }
}
#[test]
fn cancelled_command_never_starts() {
    let e = Command::new("unused")
        .limited(Duration::from_secs(1), &AtomicBool::new(true))
        .unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::Interrupted);
}
