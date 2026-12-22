use std::collections::{BTreeMap, BTreeSet};

use crate::core::tree::{TreeEntry, TreeMap};

pub struct Conflict {
    pub base: Option<TreeEntry>,
    pub ours: Option<TreeEntry>,
    pub theirs: Option<TreeEntry>,
}

pub struct MergeResult {
    pub merged: TreeMap,
    pub conflicts: BTreeMap<String, Conflict>,
}

/// Compares tree entries without reading or modifying the filesystem.
pub fn merge_maps(base: &TreeMap, ours: &TreeMap, theirs: &TreeMap) -> MergeResult {
    let paths: BTreeSet<&String> = base
        .keys()
        .chain(ours.keys())
        .chain(theirs.keys())
        .collect();
    let mut merged = TreeMap::new();
    let mut conflicts = BTreeMap::new();

    for path in paths {
        let b = base.get(path).copied();
        let o = ours.get(path).copied();
        let t = theirs.get(path).copied();
        let entry = if o == t {
            o
        } else if b == o {
            t
        } else if b == t {
            o
        } else {
            conflicts.insert(
                path.clone(),
                Conflict {
                    base: b,
                    ours: o,
                    theirs: t,
                },
            );
            continue;
        };
        if let Some(entry) = entry {
            merged.insert(path.clone(), entry);
        }
    }
    MergeResult { merged, conflicts }
}
