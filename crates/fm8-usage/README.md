# fm8-usage

Where the disk space went, for filem8's Filesystem module. std only, no window code.

| part | what |
|---|---|
| `scan(path, &Progress, &Opts) -> Node` | walks a folder on the caller's thread. Sizes are allocated blocks (what the disk holds), symlinks are counted as themselves and not followed, a file with several hard links counts once, other filesystems are skipped by default. A folder keeps its `keep` (200) largest entries and folds the rest into one "N more" node, so totals stay exact and a whole disk fits in memory. `Progress` has file, byte and error counters and a `cancel` flag; a cancelled scan returns what it had. |
| `treemap::squarify(sizes, area) -> Vec<R>` | squarified treemap (Bruls, Huizing, van Wijk 2000): tile areas proportional to the sizes, rows laid along the shorter side so tiles stay near square. `sizes` largest first. |
| `bubbles::pack(sizes, area) -> Vec<Circle>` | circle packing: area proportional to size, no overlap, scaled to fill the area; each circle goes where it touches two placed ones, nearest the middle, the middle measured so a wide area gets a wide cluster. Own method, no library. |

Tests (`cargo test -p fm8-usage`): the scan against `du -s -B1`, links, folding, cancel, unreadable folders; the layouts for
area, proportion, overlap and bounds over many sizes, aspect ratios, degenerate input. Each was seen to fail when the
line it guards was broken. Not checked: a scan across a mount (`one_fs`), and trees with millions of entries (/usr, 400k files, takes about 1 s warm and 9 s cold).
