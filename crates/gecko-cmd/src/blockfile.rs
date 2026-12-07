//! A block structure saved to a file, `.gblock`, and read back — over the
//! same geometry or another one.
//!
//! JSON, one line per node, edge, block and patch, so that a diff of two
//! saves reads. What it holds:
//!
//! - `nodes`: where each node is, and `frozen`: which of them are;
//! - `edges`: every edge by its two nodes, with its `segments` when
//!   somebody said, and its grading — `graded_from` the node it starts at,
//!   `first` the length of the first cell there, none to carry on from the
//!   edges before it;
//! - `blocks`: each block's eight nodes, in the order a block reads them;
//! - `patches`: the faces that bound no block;
//! - `groups`: each group's name, whether it reaches the mesh, its blocks;
//! - `degree`: what the blocks are built at.
//!
//! What it does not hold is anything about a geometry — what each cell is
//! classified on, the composites, the curved cells' shapes. A blocking is
//! saved over one model to be read back over another, where those mean
//! nothing; it comes back on nothing, to be classified again. Nor the mesh,
//! made again from the blocks, nor the history.
//!
//! Every cell is named by its place in its list, from 0: a blocking read
//! back has ids of its own.

use gecko_core::blocking::{Blocking, Grading, Stored, StoredEdge};
use gecko_core::cells::BlockingError;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::value::RawValue;

use crate::groups::Groups;

/// What `gecko_blocking` says: the version of this layout. A file of a
/// later one is refused rather than half read.
pub const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct File {
    gecko_blocking: u32,
    #[serde(default = "one")]
    degree: u32,
    nodes: Vec<[Exact; 3]>,
    #[serde(default)]
    frozen: Vec<usize>,
    #[serde(default)]
    edges: Vec<FileEdge>,
    #[serde(default)]
    blocks: Vec<[usize; 8]>,
    #[serde(default)]
    patches: Vec<[usize; 4]>,
    #[serde(default)]
    groups: Vec<FileGroup>,
}

/// A number read to the last digit it was written with.
///
/// serde_json reads a number to within the last bit or so, and a node
/// saved and read back would come back a hair from where it was — which
/// is a different blocking to a test, and a diff of two saves that reads
/// as noise. Asking for exact reading across serde_json changes how every
/// geometry is read too, so it is done here: the number's own text, read
/// by Rust, which rounds correctly.
#[derive(Clone, Copy)]
struct Exact(f64);

impl Serialize for Exact {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_f64(self.0)
    }
}

impl<'de> Deserialize<'de> for Exact {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw: Box<RawValue> = Deserialize::deserialize(d)?;
        raw.get()
            .trim()
            .parse::<f64>()
            .map(Exact)
            .map_err(|_| serde::de::Error::custom(format!("{} is not a number", raw.get())))
    }
}

fn one() -> u32 {
    1
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

#[derive(Serialize, Deserialize)]
struct FileEdge {
    ends: [usize; 2],
    #[serde(default, skip_serializing_if = "is_zero")]
    segments: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    graded_from: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first: Option<Exact>,
}

#[derive(Serialize, Deserialize)]
struct FileGroup {
    name: String,
    #[serde(default = "yes")]
    written: bool,
    blocks: Vec<usize>,
}

fn yes() -> bool {
    true
}

/// The block structure, its groups and its degree, as the text of a file.
pub fn write(blocking: &Blocking, groups: &Groups, degree: u32) -> String {
    let stored = blocking.stored();
    let mut out = String::new();
    out.push_str(&format!(
        "{{\n\"gecko_blocking\": {VERSION},\n\"degree\": {degree},\n"
    ));

    let list = |out: &mut String, key: &str, items: Vec<String>, last: bool| {
        out.push_str(&format!("\"{key}\": ["));
        if items.is_empty() {
            out.push(']');
        } else {
            out.push('\n');
            out.push_str(&items.join(",\n"));
            out.push_str("\n]");
        }
        out.push_str(if last { "\n" } else { ",\n" });
    };

    list(
        &mut out,
        "nodes",
        stored.nodes.iter().map(|(at, _)| line(at)).collect(),
        false,
    );
    let frozen: Vec<usize> = (0..stored.nodes.len())
        .filter(|&k| stored.nodes[k].1)
        .collect();
    out.push_str(&format!("\"frozen\": {},\n", line(&frozen)));
    list(
        &mut out,
        "edges",
        stored
            .edges
            .iter()
            .map(|e| {
                let (graded_from, first) = match e.grading {
                    None => (None, None),
                    Some((from, Grading::First(x))) => (Some(from), Some(Exact(x))),
                    Some((from, Grading::Continue)) => (Some(from), None),
                };
                line(&FileEdge {
                    ends: e.ends,
                    segments: e.segments,
                    graded_from,
                    first,
                })
            })
            .collect(),
        false,
    );
    list(
        &mut out,
        "blocks",
        stored.blocks.iter().map(|(c, _)| line(c)).collect(),
        false,
    );
    list(
        &mut out,
        "patches",
        stored.patches.iter().map(line).collect::<Vec<_>>(),
        false,
    );
    list(
        &mut out,
        "groups",
        groups
            .all()
            .iter()
            .map(|g| {
                line(&FileGroup {
                    name: g.name.clone(),
                    written: g.written,
                    blocks: (0..stored.blocks.len())
                        .filter(|&k| stored.blocks[k].1 & (1u64 << g.bit) != 0)
                        .collect(),
                })
            })
            .collect(),
        true,
    );
    out.push_str("}\n");
    out
}

/// A block structure, its groups and its degree, read from the text of a
/// file — every cell on nothing.
pub fn read(text: &str) -> Result<(Blocking, Groups, u32), String> {
    let file: File = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if file.gecko_blocking == 0 || file.gecko_blocking > VERSION {
        return Err(format!(
            "it is of version {} and this gecko reads version {VERSION}",
            file.gecko_blocking
        ));
    }
    if !(1..=crate::curved::MAX_DEGREE).contains(&file.degree) {
        return Err(format!("{} is not a degree", file.degree));
    }
    let mut nodes: Vec<([f64; 3], bool)> = file
        .nodes
        .iter()
        .map(|at| (at.map(|x| x.0), false))
        .collect();
    for &k in &file.frozen {
        nodes
            .get_mut(k)
            .ok_or_else(|| format!("there is no node {k} to freeze"))?
            .1 = true;
    }

    let mut groups = Groups::new();
    let mut masks = vec![0u64; file.blocks.len()];
    for g in &file.groups {
        if groups.by_name(&g.name).is_some() {
            return Err(format!("two groups are called {:?}", g.name));
        }
        let bit = groups
            .make(&g.name, g.written)
            .ok_or_else(|| format!("more than {} groups", crate::groups::MOST))?
            .bit;
        for &b in &g.blocks {
            *masks
                .get_mut(b)
                .ok_or_else(|| format!("group {:?} has a block {b} there is not", g.name))? |=
                1u64 << bit;
        }
    }

    let stored = Stored {
        nodes,
        edges: file
            .edges
            .iter()
            .map(|e| StoredEdge {
                ends: e.ends,
                segments: e.segments,
                grading: e.graded_from.map(|from| {
                    (
                        from,
                        e.first.map_or(Grading::Continue, |x| Grading::First(x.0)),
                    )
                }),
            })
            .collect(),
        blocks: file.blocks.iter().copied().zip(masks).collect(),
        patches: file.patches.clone(),
    };
    let blocking = Blocking::from_stored(&stored).map_err(|e| match e {
        // The caller says "not a block structure" already.
        BlockingError::BadStored(why) => why,
        other => other.to_string(),
    })?;
    Ok((blocking, groups, file.degree))
}

/// One value as compact JSON — a line of the file.
fn line<T: Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "null".into())
}
