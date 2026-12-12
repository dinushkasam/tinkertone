//! Bakes instruments on a thread of its own, so loading a song or an instrument doesn't
//! stall the window, and keeps the bakes sent to the engine (MVP design §4.2).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Arc, Weak};
use std::thread::JoinHandle;

use synth_core::instrument::{BakedInstrument, Instrument, InstrumentBaker};

/// An instrument to bake, for sample rates up to `max_rate`.
struct Job {
    instrument: Arc<Instrument>,
    max_rate: f32,
    /// Set when the bake is no longer wanted; the thread then passes the job over.
    skip: Arc<AtomicBool>,
}

/// What the thread sends back for each job: its instrument, and the bake, unless the job
/// was skipped.
type Done = (Arc<Instrument>, Option<BakedInstrument>);

/// A bake from the thread, and the instrument it was baked from.
pub struct Bake {
    pub instrument: Arc<Instrument>,
    pub baked: BakedInstrument,
}

/// The bake thread, and the jobs sent to it that have not come back yet. The thread
/// runs until this is dropped.
pub struct BakeWorker {
    /// Dropped first when the worker is, which ends the thread.
    jobs: Option<Sender<Job>>,
    done: Receiver<Done>,
    thread: Option<JoinHandle<()>>,
    /// Each job's instrument and skip flag, in the order they were sent.
    pending: VecDeque<(Arc<Instrument>, Arc<AtomicBool>)>,
}

impl BakeWorker {
    /// Starts the thread, which bakes with `baker`.
    pub fn start(mut baker: InstrumentBaker) -> Self {
        let (jobs, inbox) = mpsc::channel::<Job>();
        let (outbox, done) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            for job in inbox {
                let baked = (!job.skip.load(Ordering::Relaxed)).then(|| {
                    baker.set_max_rate(job.max_rate);
                    baker.bake(&job.instrument)
                });
                // Fails only once the worker is dropped.
                if outbox.send((job.instrument, baked)).is_err() {
                    break;
                }
            }
        });
        Self {
            jobs: Some(jobs),
            done,
            thread: Some(thread),
            pending: VecDeque::new(),
        }
    }

    /// Sends `instrument` to be baked for sample rates up to `max_rate`.
    pub fn bake(&mut self, instrument: Arc<Instrument>, max_rate: f32) {
        let skip = Arc::new(AtomicBool::new(false));
        self.pending
            .push_back((Arc::clone(&instrument), Arc::clone(&skip)));
        let job = Job {
            instrument,
            max_rate,
            skip,
        };
        self.jobs
            .as_ref()
            .and_then(|jobs| jobs.send(job).ok())
            .expect("the bake thread runs until the worker is dropped");
    }

    /// Whether any job has not come back yet.
    pub fn busy(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Whether a bake of `instrument` (the same `Arc`) is still wanted and on its way.
    pub fn waiting_for(&self, instrument: &Arc<Instrument>) -> bool {
        self.pending
            .iter()
            .any(|(i, skip)| Arc::ptr_eq(i, instrument) && !skip.load(Ordering::Relaxed))
    }

    /// Drops the jobs whose instruments are `unwanted`: the thread passes over those it
    /// hasn't started, and the bakes of the others are thrown away when they come back.
    pub fn skip(&self, unwanted: impl Fn(&Arc<Instrument>) -> bool) {
        for (instrument, skip) in &self.pending {
            if unwanted(instrument) {
                skip.store(true, Ordering::Relaxed);
            }
        }
    }

    /// The next bake still wanted, if one has come back.
    pub fn try_next(&mut self) -> Option<Bake> {
        loop {
            let done = match self.done.try_recv() {
                Ok(done) => done,
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => panic!("the bake thread stopped"),
            };
            if let Some(bake) = self.wanted(done) {
                return Some(bake);
            }
        }
    }

    /// Waits for the next bake still wanted; none once every job has come back.
    #[cfg(test)]
    pub fn wait_next(&mut self) -> Option<Bake> {
        while self.busy() {
            let done = self.done.recv().expect("the bake thread stopped");
            if let Some(bake) = self.wanted(done) {
                return Some(bake);
            }
        }
        None
    }

    /// The bake in `done`, the oldest job's, unless that job was skipped.
    fn wanted(&mut self, (instrument, baked): Done) -> Option<Bake> {
        let (_, skip) = self.pending.pop_front().expect("a job for each bake");
        let baked = baked.filter(|_| !skip.load(Ordering::Relaxed))?;
        Some(Bake { instrument, baked })
    }
}

impl Drop for BakeWorker {
    /// Ends the thread once it has finished the bake in progress; the jobs after it are
    /// skipped.
    fn drop(&mut self) {
        self.skip(|_| true);
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            // A panic on the thread has already been reported.
            let _ = thread.join();
        }
    }
}

/// The last bake sent to the engine for each instrument a track holds. Keeping them keeps
/// their keyframes in the shared cache, and lets a new output play every track at once
/// (MVP design §2.14). Instruments are known by address, through a `Weak`, so that the
/// Sound tab's `Arc::make_mut` doesn't copy them for being kept here.
#[derive(Default)]
pub struct SentBakes(Vec<(Weak<Instrument>, Arc<BakedInstrument>)>);

impl SentBakes {
    /// The bake last sent for `instrument` (the same `Arc`).
    pub fn get(&self, instrument: &Arc<Instrument>) -> Option<&Arc<BakedInstrument>> {
        let address = Arc::as_ptr(instrument);
        (self.0.iter())
            .find(|(kept, _)| Weak::as_ptr(kept) == address)
            .map(|(_, baked)| baked)
    }

    /// Keeps `baked` as the bake sent for `instrument`.
    pub fn insert(&mut self, instrument: &Arc<Instrument>, baked: &Arc<BakedInstrument>) {
        let address = Arc::as_ptr(instrument);
        match self
            .0
            .iter_mut()
            .find(|(kept, _)| Weak::as_ptr(kept) == address)
        {
            Some((_, sent)) => sent.clone_from(baked),
            None => self.0.push((Arc::downgrade(instrument), Arc::clone(baked))),
        }
    }

    /// The instrument that was at `from` is now `to`, unchanged, as after `Arc::make_mut`
    /// copied or moved it. A kept `Weak` keeps `from`'s memory, so no other instrument
    /// can have its address meanwhile.
    pub fn moved(&mut self, from: *const Instrument, to: &Arc<Instrument>) {
        if let Some((kept, _)) = self
            .0
            .iter_mut()
            .find(|(kept, _)| Weak::as_ptr(kept) == from)
        {
            *kept = Arc::downgrade(to);
        }
    }

    /// Drops the bakes of the instruments whose addresses `held` says no track holds.
    pub fn retain(&mut self, held: impl Fn(*const Instrument) -> bool) {
        self.0.retain(|(kept, _)| held(Weak::as_ptr(kept)));
    }
}
