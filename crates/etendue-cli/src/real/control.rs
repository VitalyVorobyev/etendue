//! calibration-rs's run control ([`RunControl`]) driven by etendue's ([`Control`]): its detection
//! progress reported as etendue's, and a cancelled etendue run cancelling it.
//!
//! calibration-rs's observer must be `'static`, and etendue's reporter borrows, so the call runs on
//! a scoped thread and its progress crosses a channel to this one, which forwards it and polls the
//! cancellation.

use std::sync::mpsc;
use std::time::Duration;

use vision_calibration_core::{CancelToken, Progress as Upstream, RunControl};

use crate::progress::{Control, Stage};

/// How often a cancellation is looked for while calibration-rs reports nothing.
const POLL: Duration = Duration::from_millis(50);

/// `f` run with a [`RunControl`] that reports to `ctl` and is cancelled once `ctl` is: each image
/// detected (or read from the cache) and each laser image extracted is a [`Stage::Detect`] step,
/// each calibration step a log line. Solver iterations are not reported.
///
/// # Panics
///
/// If `f` panics (the panic is passed on).
pub(crate) fn with_upstream<T: Send>(ctl: &Control, f: impl FnOnce(&RunControl) -> T + Send) -> T {
    let (tx, rx) = mpsc::channel::<Upstream>();
    let token = CancelToken::new();
    let upstream = RunControl::new()
        .with_cancel(token.clone())
        .with_observer(move |p| {
            // The receiver outlives the run; a send that fails has nobody to tell.
            let _ = tx.send(p);
        });
    std::thread::scope(|s| {
        let worker = s.spawn(move || f(&upstream));
        loop {
            if ctl.cancelled() {
                token.cancel();
            }
            match rx.recv_timeout(POLL) {
                Ok(p) => forward(ctl, p),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                // The run is over: its control, and the observer's sender with it, is dropped.
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        worker
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

fn forward(ctl: &Control, p: Upstream) {
    match p {
        Upstream::Detection { done, total, .. } | Upstream::LaserExtraction { done, total, .. } => {
            ctl.step(Stage::Detect, done, total);
        }
        Upstream::Step { name, .. } => ctl.log(format!("calibration-rs: {name}")),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::progress::Progress;

    #[test]
    fn progress_is_forwarded_and_a_cancel_reaches_the_run() {
        let seen = Mutex::new(Vec::new());
        let report = |p: Progress| seen.lock().unwrap().push(p);
        let cancel = AtomicBool::new(false);
        let ctl = Control::new(&report, Some(&cancel));
        let out = with_upstream(&ctl, |rc| {
            rc.report(Upstream::detection(1, 2));
            rc.report(Upstream::step("intrinsics_init"));
            rc.report(Upstream::iteration(1, 10, 1.0));
            assert!(!rc.is_cancelled());
            cancel.store(true, Ordering::Relaxed);
            // The forwarding thread sees the flag within its poll and cancels the token.
            let start = std::time::Instant::now();
            while !rc.is_cancelled() {
                assert!(start.elapsed() < Duration::from_secs(10), "never cancelled");
                std::thread::sleep(Duration::from_millis(5));
            }
            7
        });
        assert_eq!(out, 7);
        let seen = seen.into_inner().unwrap();
        assert_eq!(
            seen,
            vec![
                Progress::Step {
                    stage: Stage::Detect,
                    done: 1,
                    total: 2
                },
                Progress::Log {
                    line: "calibration-rs: intrinsics_init".into()
                },
            ]
        );
    }
}
