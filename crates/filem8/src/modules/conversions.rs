//! Conversions module: Convert (formats), Picture (resize, rotate, strip, compress) and Pack (zip, 7z, tar, rar...)
//! for the selection, via `fm8-convert`. A missing program hides its routes.
mod jobs;
use super::{Group, Module};
use fm8_convert::Tools;
use jobs::{summary, Job, Work};
use std::any::Any;
use std::path::PathBuf;

const CONVERT: usize = 0;
const PICTURE: usize = 1;
const PACK: usize = 2;

pub struct Conversions {
    tools: Tools,
    jobs: Vec<Job>,
}

impl Conversions {
    pub fn new() -> Conversions { Conversions { tools: Tools::detect(), jobs: vec![] } }
    /// Test hook: pretend these programs are (not) installed.
    pub fn set_tools(&mut self, t: Tools) { self.tools = t; }

    fn start(&mut self, work: Work, paths: Vec<PathBuf>) -> Option<String> {
        if paths.is_empty() { return None; }
        let j = Job::start(paths, work, self.tools.clone());
        let status = format!("Working: {} file(s) {}...", j.n, j.what);
        self.jobs.push(j);
        Some(status)
    }
}

impl Module for Conversions {
    fn id(&self) -> &'static str { "conversions" }
    fn name(&self) -> &'static str { "Conversions" }
    fn hint(&self) -> &'static str { "Convert, Picture and Pack in the wheel; needs ImageMagick, ffmpeg, 7z, tar... for most routes" }

    fn wheel(&self, sel: &[PathBuf]) -> Vec<Group> {
        let mut v = vec![];
        let opts = fm8_convert::options(sel, &self.tools);
        if !opts.is_empty() { v.push(Group { tag: CONVERT, label: "Convert".into(), kids: opts.iter().map(|o| o.target.label.to_string()).collect() }); }
        let acts = fm8_convert::actions(sel, &self.tools);
        if !acts.is_empty() { v.push(Group { tag: PICTURE, label: "Picture".into(), kids: acts.iter().map(|a| a.label().to_string()).collect() }); }
        let packs = fm8_convert::pack_options(sel, &self.tools);
        if !packs.is_empty() { v.push(Group { tag: PACK, label: "Pack".into(), kids: packs.iter().map(|f| f.label.to_string()).collect() }); }
        v
    }

    fn run(&mut self, tag: usize, kid: usize, sel: Vec<PathBuf>) -> Option<String> {
        let work = match tag {
            CONVERT => Work::Convert(fm8_convert::options(&sel, &self.tools).get(kid)?.target),
            PICTURE => Work::Action(*fm8_convert::actions(&sel, &self.tools).get(kid)?),
            PACK => Work::Pack(fm8_convert::pack_options(&sel, &self.tools).get(kid)?),
            _ => return None,
        };
        self.start(work, sel)
    }

    fn poll(&mut self) -> Option<String> {
        let mut status = None;
        let mut i = 0;
        while i < self.jobs.len() {
            if let Some(d) = self.jobs[i].poll() {
                let j = self.jobs.remove(i);
                status = Some(summary(&j, &d));
            } else {
                i += 1;
            }
        }
        status
    }

    fn busy(&self) -> bool { !self.jobs.is_empty() }
    fn as_any_mut(&mut self) -> &mut dyn Any { self }
}
