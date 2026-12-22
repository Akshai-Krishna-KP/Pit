//! Decide which file versions two branches can combine, without changing files on disk.

use std::collections::{BTreeMap, BTreeSet};

use crate::core::tree::{TreeEntry, TreeMap};

/// The versions of one conflicted path. None means that side has no file at this path.
pub struct Conflict {
    pub base: Option<TreeEntry>,
    pub ours: Option<TreeEntry>,
    pub theirs: Option<TreeEntry>,
}

/// Files that combined cleanly, plus the paths that still need a decision.
pub struct MergeResult {
    pub merged: TreeMap,
    pub conflicts: BTreeMap<String, Conflict>,
}

/// Compare each path in the base, ours, and theirs snapshots.
/// Keep matching versions or a change made on only one side. If both sides changed
/// differently, return all available versions as a conflict for the caller to handle.
pub fn merge_maps(base: &TreeMap, ours: &TreeMap, theirs: &TreeMap) -> MergeResult {
    // Include every path, so additions and deletions are considered as well as edits.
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
        // If both agree, keep that result. None on both sides means the file stays deleted.
        let entry = if o == t {
            o
        // Ours stayed at the base version, so take whatever theirs did.
        } else if b == o {
            t
        // Theirs stayed at the base version, so keep whatever ours did.
        } else if b == t {
            o
        } else {
            // Neither side can be chosen automatically; keep the evidence for conflict handling.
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
        // A missing chosen entry represents a deletion and needs no entry in the result.
        if let Some(entry) = entry {
            merged.insert(path.clone(), entry);
        }
    }
    MergeResult { merged, conflicts }
}
