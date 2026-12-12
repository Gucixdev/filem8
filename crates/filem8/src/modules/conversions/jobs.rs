//! Conversions and picture jobs started from the wheel. Planning and running happen on a worker thread (a conversion
//! can take minutes and the window must keep drawing); the result lands beside the source, never over it.
use fm8_convert::{Action, Format, PackFormat, Settings, Tools};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, TryRecvError};

#[derive(Clone)]
pub enum Work { Convert(&'static Format), Action(Action), Pack(&'static PackFormat) }

impl Work {
    pub fn label(&self) -> String {
        match self { Work::Convert(f) => format!("to {}", f.label), Work::Action(a) => a.label().to_lowercase(), Work::Pack(f) => format!("into one {}", f.label) }
    }
}

pub struct Done { pub made: Vec<PathBuf>, pub errors: Vec<String> }

pub struct Job { pub n: usize, pub what: String, rx: Receiver<Done> }

impl Job {
    pub fn start(paths: Vec<PathBuf>, work: Work, tools: Tools) -> Job {
        let (tx, rx) = channel();
        let (n, what) = (paths.len(), work.label());
        std::thread::spawn(move || {
            let set = Settings::default();
            let mut done = Done { made: vec![], errors: vec![] };
            if let Work::Pack(f) = &work {
                // one archive of the whole selection
                match fm8_convert::plan_pack(&paths, f, &tools, &set).and_then(|pl| fm8_convert::run(&pl)) {
                    Ok(out) => done.made.push(out),
                    Err(e) => done.errors.push(e),
                }
                let _ = tx.send(done);
                return;
            }
            for p in &paths {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let plan = match &work {
                    Work::Convert(f) => fm8_convert::plan(p, f, &tools, &set),
                    Work::Action(a) => fm8_convert::plan_action(p, *a, &tools, &set),
                    Work::Pack(_) => unreachable!("packing is handled above"),
                };
                match plan.and_then(|pl| fm8_convert::run(&pl)) {
                    Ok(out) => done.made.push(out),
                    Err(e) => done.errors.push(format!("{name}: {e}")),
                }
            }
            let _ = tx.send(done);
        });
        Job { n, what, rx }
    }

    /// The result once the worker is finished. A worker that died counts as a failure.
    pub fn poll(&self) -> Option<Done> {
        match self.rx.try_recv() {
            Ok(d) => Some(d),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Done { made: vec![], errors: vec!["the converter stopped unexpectedly".into()] }),
        }
    }
}

/// What the status line says about a finished job.
pub fn summary(job: &Job, d: &Done) -> String {
    match (d.made.len(), d.errors.first()) {
        (_, Some(e)) if d.made.is_empty() => format!("Failed {}: {e}", job.what),
        (n, Some(e)) => format!("{n} of {} done {}, failed: {e}", job.n, job.what),
        (1, None) => format!("Made {}", d.made[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()),
        (n, None) => format!("Made {n} files {}", job.what),
    }
}
