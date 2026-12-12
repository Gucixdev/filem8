//! The folder scan. Sizes are what the disk holds (allocated blocks), not the length of the contents, so a sparse
//! file or a folder of tiny files shows what it really costs. Symlinks are counted as themselves and never followed,
//! a file with several hard links is counted once, and by default the scan stays on the filesystem it started on.
//!
//! To keep the tree small enough to hold for a whole disk, a folder keeps its `keep` largest entries and folds the
//! rest into one "other" node whose size is their sum, so totals stay exact.
use std::collections::HashSet;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub name: String,
    /// bytes on disk, everything below included
    pub size: u64,
    /// files below (a file itself counts 1)
    pub files: u64,
    pub dir: bool,
    /// the folded-together tail of a folder with more entries than `keep`
    pub other: bool,
    pub children: Vec<Node>,
}

pub struct Opts {
    /// entries kept per folder before the rest are folded
    pub keep: usize,
    /// do not descend into other filesystems (mounts)
    pub one_fs: bool,
}

impl Default for Opts {
    fn default() -> Opts { Opts { keep: 200, one_fs: true } }
}

/// Written by the scan, read by whoever shows it.
#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    /// folders that could not be read
    pub errors: AtomicU64,
    /// set it to stop the scan; what was found so far is still returned
    pub cancel: AtomicBool,
}

struct Walk<'a> {
    prog: &'a Progress,
    opts: &'a Opts,
    dev: u64,
    seen: HashSet<(u64, u64)>,
}

pub fn scan(root: &Path, prog: &Progress, opts: &Opts) -> Node {
    let name = root.to_string_lossy().into_owned();
    let Ok(md) = std::fs::symlink_metadata(root) else {
        prog.errors.fetch_add(1, Relaxed);
        return Node { name, dir: true, ..Node::default() };
    };
    let mut w = Walk { prog, opts, dev: md.dev(), seen: HashSet::new() };
    if !md.is_dir() { return w.leaf(name, &md); }
    w.dir(root, name, &md)
}

fn disk(md: &std::fs::Metadata) -> u64 { md.blocks() * 512 }

impl Walk<'_> {
    fn leaf(&mut self, name: String, md: &std::fs::Metadata) -> Node {
        let counted = md.nlink() < 2 || self.seen.insert((md.dev(), md.ino()));
        let size = if counted { disk(md) } else { 0 };
        self.prog.files.fetch_add(1, Relaxed);
        self.prog.bytes.fetch_add(size, Relaxed);
        Node { name, size, files: 1, ..Node::default() }
    }

    fn dir(&mut self, path: &Path, name: String, md: &std::fs::Metadata) -> Node {
        let own = disk(md);
        self.prog.bytes.fetch_add(own, Relaxed);
        let mut kids: Vec<Node> = vec![];
        match std::fs::read_dir(path) {
            Err(_) => { self.prog.errors.fetch_add(1, Relaxed); }
            Ok(rd) => {
                for e in rd.flatten() {
                    if self.prog.cancel.load(Relaxed) { break; }
                    let Ok(m) = e.path().symlink_metadata() else { continue };
                    let n = e.file_name().to_string_lossy().into_owned();
                    if m.is_dir() {
                        if self.opts.one_fs && m.dev() != self.dev { continue; }
                        kids.push(self.dir(&e.path(), n, &m));
                    } else {
                        kids.push(self.leaf(n, &m));
                    }
                }
            }
        }
        kids.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
        let keep = self.opts.keep.max(1);
        if kids.len() > keep + 1 {
            let tail = kids.split_off(keep);
            let (size, files) = tail.iter().fold((0, 0), |(s, f), k| (s + k.size, f + k.files));
            kids.push(Node { name: format!("{} more", tail.len()), size, files, other: true, ..Node::default() });
        }
        let size = own + kids.iter().map(|k| k.size).sum::<u64>();
        let files = kids.iter().map(|k| k.files).sum();
        Node { name, size, files, dir: true, other: false, children: kids }
    }
}
