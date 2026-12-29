//! The order of the playback test: which codec is measured next, one run at
//! a time, and how a run is stopped.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::format_policy::Codec;

/// The codecs tried, in order.
pub const CODECS: [Codec; 3] = [Codec::H264, Codec::Vp9, Codec::Av1];

struct Run {
    id: u64,
    next: usize,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    started: u64,
    run: Option<Run>,
}

/// The playback test's runs.
#[derive(Default)]
pub struct Tests(Mutex<State>);

impl Tests {
    pub const fn new() -> Self {
        Self(Mutex::new(State {
            started: 0,
            run: None,
        }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().expect("lock poisoned by a panic")
    }

    /// Begins a run and gives its id, or `None` while one is running.
    pub fn start(&self) -> Option<u64> {
        let mut state = self.state();
        if state.run.is_some() {
            return None;
        }
        state.started += 1;
        state.run = Some(Run {
            id: state.started,
            next: 0,
            cancelled: Arc::new(AtomicBool::new(false)),
        });
        Some(state.started)
    }

    /// The codec [id] measures now, with the flag that tells it to stop;
    /// `None` when the run is over or was cancelled.
    pub fn current(&self, id: u64) -> Option<(Codec, Arc<AtomicBool>)> {
        let state = self.state();
        let run = state.run.as_ref().filter(|run| run.id == id)?;
        Some((*CODECS.get(run.next)?, Arc::clone(&run.cancelled)))
    }

    /// Moves [id] on and gives its next codec; the run ends after the last.
    pub fn advance(&self, id: u64) -> Option<Codec> {
        let mut state = self.state();
        let run = state.run.as_mut().filter(|run| run.id == id)?;
        run.next += 1;
        let next = CODECS.get(run.next).copied();
        if next.is_none() {
            state.run = None;
        }
        next
    }

    /// Stops [id], so that another run may start.
    pub fn cancel(&self, id: u64) {
        let mut state = self.state();
        if let Some(run) = state.run.take_if(|run| run.id == id) {
            run.cancelled.store(true, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_codecs_come_in_order_and_the_run_ends() {
        let tests = Tests::new();
        let id = tests.start().expect("nothing runs");
        assert_eq!(tests.current(id).map(|c| c.0), Some(Codec::H264));
        assert_eq!(tests.advance(id), Some(Codec::Vp9));
        assert_eq!(tests.advance(id), Some(Codec::Av1));
        assert_eq!(tests.advance(id), None);
        assert!(tests.current(id).is_none());
        assert!(tests.start().is_some());
    }

    #[test]
    fn a_second_start_is_refused_while_one_runs() {
        let tests = Tests::new();
        assert!(tests.start().is_some());
        assert_eq!(tests.start(), None);
    }

    #[test]
    fn cancel_stops_the_run() {
        let tests = Tests::new();
        let id = tests.start().expect("nothing runs");
        let (_, cancelled) = tests.current(id).expect("running");
        tests.cancel(id);
        assert!(cancelled.load(Ordering::Relaxed));
        assert!(tests.current(id).is_none());
        assert_eq!(tests.advance(id), None);
        let second = tests.start().expect("cancelled runs no longer count");
        tests.cancel(id);
        assert!(tests.current(second).is_some());
    }
}
