// SPDX-License-Identifier: AGPL-3.0-or-later

//! The signals that ask the program to stop (ADR 0314): Ctrl+C, a `kill` or the time limit of an
//! agent (SIGTERM), a closed terminal (SIGHUP). On Windows Ctrl+C, Ctrl+Break and the closed
//! console window stand for them.
//!
//! A command that holds a folder lock waits for them on a thread of its own
//! ([`exit_on_stop_signal`]), frees every lock of the process and ends. The area page and the
//! MCP server wait for them beside their work, because they stop a run first.

use std::time::Duration;

use crate::jobs::JobHub;

/// How long a run that was asked to stop may take to end. A run looks for the request between
/// its steps; one that is in the middle of a long step is left behind when the time is over.
pub const STOP_WAIT: Duration = Duration::from_secs(5);

/// What asked the program to stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// Ctrl+C.
    Interrupt,
    /// SIGTERM; Ctrl+Break on Windows.
    Terminate,
    /// SIGHUP; the closed console window on Windows.
    Hangup,
}

impl Signal {
    /// The exit code a shell expects of a program its signal ended: 128 plus the number of the
    /// signal.
    pub fn exit_code(self) -> i32 {
        match self {
            Signal::Interrupt => 130,
            Signal::Terminate => 143,
            Signal::Hangup => 129,
        }
    }
}

/// The stop signals, listened for from [`StopSignals::new`] on: a signal that comes after it
/// no longer ends the process by itself.
pub struct StopSignals {
    #[cfg(unix)]
    interrupt: tokio::signal::unix::Signal,
    #[cfg(unix)]
    terminate: tokio::signal::unix::Signal,
    #[cfg(unix)]
    hangup: tokio::signal::unix::Signal,
    #[cfg(windows)]
    interrupt: tokio::signal::windows::CtrlC,
    #[cfg(windows)]
    terminate: tokio::signal::windows::CtrlBreak,
    #[cfg(windows)]
    hangup: tokio::signal::windows::CtrlClose,
}

impl StopSignals {
    /// Starts to listen; needs a tokio runtime around it.
    #[cfg(unix)]
    pub fn new() -> std::io::Result<Self> {
        use tokio::signal::unix::{SignalKind, signal};
        Ok(Self {
            interrupt: signal(SignalKind::interrupt())?,
            terminate: signal(SignalKind::terminate())?,
            hangup: signal(SignalKind::hangup())?,
        })
    }

    /// Starts to listen; needs a tokio runtime around it.
    #[cfg(windows)]
    pub fn new() -> std::io::Result<Self> {
        use tokio::signal::windows::{ctrl_break, ctrl_c, ctrl_close};
        Ok(Self {
            interrupt: ctrl_c()?,
            terminate: ctrl_break()?,
            hangup: ctrl_close()?,
        })
    }

    /// The next stop signal.
    pub async fn recv(&mut self) -> Signal {
        tokio::select! {
            _ = self.interrupt.recv() => Signal::Interrupt,
            _ = self.terminate.recv() => Signal::Terminate,
            _ = self.hangup.recv() => Signal::Hangup,
        }
    }
}

/// From now on a stop signal frees every folder lock of this process and ends it with the code
/// of the signal. Returns once the process listens, so a lock taken afterwards is never left
/// behind by a signal. Only the first call does something.
pub fn exit_on_stop_signal() {
    static STARTED: std::sync::Once = std::sync::Once::new();
    STARTED.call_once(|| {
        let (ready, listening) = std::sync::mpsc::channel::<()>();
        let spawned = std::thread::Builder::new()
            .name("stop-signal".into())
            .spawn(move || {
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    return;
                };
                runtime.block_on(async {
                    let Ok(mut signals) = StopSignals::new() else {
                        return;
                    };
                    let _ = ready.send(());
                    let signal = signals.recv().await;
                    crate::lock::release_all();
                    std::process::exit(signal.exit_code());
                });
            });
        // An error on the thread drops `ready`, which ends the wait as well.
        if spawned.is_ok() {
            let _ = listening.recv();
        }
    });
}

/// Asks every run of `hub` to stop and waits up to [`STOP_WAIT`] for them to end. Whether a run
/// was going on.
pub async fn stop_runs(hub: &JobHub) -> bool {
    if !hub.cancel_running() {
        return false;
    }
    let deadline = tokio::time::Instant::now() + STOP_WAIT;
    while !hub.idle() && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_exit_code_is_128_plus_the_number_of_the_signal() {
        assert_eq!(Signal::Interrupt.exit_code(), 128 + 2);
        assert_eq!(Signal::Terminate.exit_code(), 128 + 15);
        assert_eq!(Signal::Hangup.exit_code(), 128 + 1);
    }

    #[tokio::test]
    async fn stopping_waits_for_a_run_that_ends_and_says_that_one_ran() {
        let hub = std::sync::Arc::new(JobHub::default());
        assert!(!stop_runs(&hub).await);
        let id = hub.register(std::path::Path::new("/p")).unwrap();
        let worker = std::sync::Arc::clone(&hub);
        let run = std::thread::spawn(move || {
            worker.run_registered(
                &id,
                Box::new(|control, _| {
                    while !control.is_cancelled() {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err("cancelled".into())
                }),
            );
        });
        let started = std::time::Instant::now();
        assert!(stop_runs(&hub).await);
        assert!(hub.idle());
        assert!(started.elapsed() < STOP_WAIT);
        run.join().unwrap();
    }

    /// On a clock that only moves when everything sleeps, the wait ends at its limit and not
    /// one step later.
    #[tokio::test(start_paused = true)]
    async fn a_run_that_does_not_end_is_left_behind_at_the_limit() {
        let hub = JobHub::default();
        hub.register(std::path::Path::new("/p")).unwrap();
        let started = tokio::time::Instant::now();
        assert!(stop_runs(&hub).await);
        assert!(!hub.idle());
        assert_eq!(started.elapsed(), STOP_WAIT);
    }
}
