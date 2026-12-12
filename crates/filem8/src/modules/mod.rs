//! Modules: parts of filem8 that can be left out of the build (a cargo feature) or switched off in Settings > Modules
//! (`mod.<id> = false` in the settings file). The core is browsing, tabs, copy/cut/paste, rename, trash, bookmarks and
//! the viewer; everything else plugs in here.
//!
//! A module owns its own state (tools, running jobs) and meets the app in three places only: the groups it adds to
//! the wheel for a selection, what happens when one of their choices is picked, and the poll that reports a finished
//! background job. Modules are compiled in, not loaded at run time.
use std::any::Any;
use std::path::PathBuf;

/// One item of the wheel with its choices. `tag` is the module's own number for the group; it comes back in `run`.
pub struct Group {
    pub tag: usize,
    pub label: String,
    pub kids: Vec<String>,
}

pub trait Module: Any {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
    fn hint(&self) -> &'static str;
    /// On when the settings file does not say.
    fn default_on(&self) -> bool { true }
    /// The wheel groups for this selection (none when the module has nothing to offer).
    fn wheel(&self, sel: &[PathBuf]) -> Vec<Group>;
    /// Choice `kid` of group `tag` was picked; returns the status line. Long work goes to a thread.
    fn run(&mut self, tag: usize, kid: usize, sel: Vec<PathBuf>) -> Option<String>;
    /// The status line of a job that has just finished, once. The app reloads the folders after it.
    fn poll(&mut self) -> Option<String>;
    fn busy(&self) -> bool;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

#[cfg(feature = "conversions")]
pub mod conversions;

/// Every module this build contains, in wheel order.
pub fn all() -> Vec<Box<dyn Module>> {
    #[allow(unused_mut)]
    let mut v: Vec<Box<dyn Module>> = vec![];
    #[cfg(feature = "conversions")]
    v.push(Box::new(conversions::Conversions::new()));
    v
}
