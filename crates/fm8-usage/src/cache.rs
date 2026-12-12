//! A finished scan kept on disk, so opening the same folder again does not walk it again. One file per scanned
//! folder, named from a hash of its path and holding the path too (a clash or a renamed file reads as a miss). A scan
//! of a folder also answers for everything below it: `find` looks for the folder itself, then its nearest scanned
//! ancestor, and says where in that tree the folder is.
use crate::Node;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path, PathBuf};

const MAGIC: &[u8; 5] = b"FM8U\x01";
/// deeper than any real tree; a file claiming more is damaged
const MAX_DEPTH: usize = 512;

/// A scan taken from the cache: the folder it was made for, when, and where the folder asked for sits in it.
pub struct Found {
    pub root: PathBuf,
    pub at: u64,
    pub tree: Node,
    /// child indices from `tree` down to the folder asked for (empty when it is the root)
    pub trail: Vec<usize>,
}

pub fn encode(root: &Path, at: u64, n: &Node) -> Vec<u8> {
    let mut o = MAGIC.to_vec();
    o.extend(at.to_le_bytes());
    put_bytes(&mut o, root.as_os_str().as_bytes());
    put_node(&mut o, n);
    o
}

fn put_bytes(o: &mut Vec<u8>, b: &[u8]) {
    o.extend((b.len() as u32).to_le_bytes());
    o.extend(b);
}

fn put_node(o: &mut Vec<u8>, n: &Node) {
    put_bytes(o, n.name.as_bytes());
    o.extend(n.size.to_le_bytes());
    o.extend(n.files.to_le_bytes());
    o.push(n.dir as u8 | (n.other as u8) << 1);
    o.extend((n.children.len() as u32).to_le_bytes());
    for c in &n.children { put_node(o, c); }
}

struct Rd<'a>(&'a [u8]);

impl<'a> Rd<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = (self.0.get(..n)?, self.0.get(n..)?);
        self.0 = b;
        Some(a)
    }
    fn u32(&mut self) -> Option<u32> { Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?)) }
    fn u64(&mut self) -> Option<u64> { Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?)) }
    fn bytes(&mut self) -> Option<&'a [u8]> { let n = self.u32()? as usize; self.take(n) }
    fn node(&mut self, depth: usize) -> Option<Node> {
        if depth > MAX_DEPTH { return None; }
        let name = String::from_utf8(self.bytes()?.to_vec()).ok()?;
        let (size, files) = (self.u64()?, self.u64()?);
        let flags = *self.take(1)?.first()?;
        let n = self.u32()? as usize;
        // a count larger than the bytes left is a damaged file, not a reason to reserve gigabytes
        let mut children = Vec::with_capacity(n.min(self.0.len()));
        for _ in 0..n { children.push(self.node(depth + 1)?); }
        Some(Node { name, size, files, dir: flags & 1 != 0, other: flags & 2 != 0, children })
    }
}

/// `None` for anything that is not a cache file for exactly this folder, damaged or cut short.
pub fn decode(bytes: &[u8], root: &Path) -> Option<(u64, Node)> {
    let mut r = Rd(bytes);
    if r.take(MAGIC.len())? != MAGIC { return None; }
    let at = r.u64()?;
    if r.bytes()? != root.as_os_str().as_bytes() { return None; }
    let n = r.node(0)?;
    r.0.is_empty().then_some((at, n))
}

/// FNV-1a over the path bytes: only to pick a file name, the path inside the file is what is trusted.
fn file_for(dir: &Path, root: &Path) -> PathBuf {
    let h = root.as_os_str().as_bytes().iter().fold(0xcbf29ce484222325u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    dir.join(format!("{h:016x}.fm8u"))
}

/// Written beside the target and renamed into place, so a crash leaves the old file or none, never half of one.
pub fn store(dir: &Path, root: &Path, at: u64, n: &Node) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let to = file_for(dir, root);
    let tmp = to.with_extension("tmp");
    std::fs::write(&tmp, encode(root, at, n))?;
    std::fs::rename(tmp, to)
}

pub fn load(dir: &Path, root: &Path) -> Option<(u64, Node)> { decode(&std::fs::read(file_for(dir, root)).ok()?, root) }

/// Where `rel` (a path below the tree's root) is in the tree, as child indices. Only folders can be entered: a file or the
/// folded "N more" tail ends the search.
pub fn descend(tree: &Node, rel: &Path) -> Option<Vec<usize>> {
    let (mut n, mut trail) = (tree, vec![]);
    for c in rel.components() {
        let Component::Normal(name) = c else { return None };
        let i = n.children.iter().position(|k| k.dir && OsStr::new(&k.name) == name)?;
        trail.push(i);
        n = &n.children[i];
    }
    Some(trail)
}

/// The scan of `path` itself, else of its nearest scanned ancestor.
pub fn find(dir: &Path, path: &Path) -> Option<Found> {
    for root in path.ancestors() {
        let Some((at, tree)) = load(dir, root) else { continue };
        let Some(trail) = path.strip_prefix(root).ok().and_then(|rel| descend(&tree, rel)) else { continue };
        return Some(Found { root: root.to_path_buf(), at, tree, trail });
    }
    None
}

/// "just now", "5 min ago", "3 h ago", "2 d ago": how old a scan is, for the line under the picture.
pub fn age(secs: u64) -> String {
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86399 => format!("{} h ago", secs / 3600),
        _ => format!("{} d ago", secs / 86400),
    }
}
