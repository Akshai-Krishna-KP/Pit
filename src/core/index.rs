//! Manage the staging area: the file versions that the next commit should contain.
//! The index stores paths, blob IDs, and cached file metadata, not file contents.

use sha1::{Digest, Sha1};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use crate::core::fs::file_mode;
use crate::core::objects::{ObjectType, hash_object};
use crate::core::tree::TreeMap;

#[derive(Debug, Clone)]
/// One staged version of a file. A conflicted path can have an entry at each conflict stage.
pub struct IndexEntry {
    // Keep Unix stat fields in the order expected by the on-disk index format.
    pub ctime_sec: u32,
    pub ctime_nsec: u32,
    pub mtime_sec: u32,
    pub mtime_nsec: u32,
    pub dev: u32,
    pub ino: u32,
    // The mode records regular files, executable files, and symlinks.
    pub mode: u32,
    pub uid: u32,
    pub gid: u32,
    pub file_size: u32,

    // This ID points to the staged blob in .pit/objects.
    pub sha1: [u8; 20],

    // Bits 12-13 hold the stage; the lower 12 bits hold the capped path length.
    pub flags: u16,
    // Store the repository-relative name used to find this entry again.
    pub path: String,
}

#[derive(Debug, Default)]
/// All staged entries. A vector is simple to read and write, but path updates require a scan.
pub struct Index {
    pub entries: Vec<IndexEntry>,
}

impl IndexEntry {
    /// Build an entry from a known blob ID, leaving its filesystem cache empty.
    pub fn from_object(path: &str, mode: u32, sha1: [u8; 20], stage: u16) -> Self {
        Self {
            ctime_sec: 0,
            ctime_nsec: 0,
            mtime_sec: 0,
            mtime_nsec: 0,
            dev: 0,
            ino: 0,
            mode,
            uid: 0,
            gid: 0,
            file_size: 0,
            sha1,
            // Stages 1, 2, and 3 hold base, ours, and theirs during a conflict; stage 0 is normal.
            flags: ((stage & 0b11) << 12) | path.len().min(0x0FFF) as u16,
            path: path.to_string(),
        }
    }

    /// Attach the working file's metadata to a supplied blob ID. The caller stores the content.
    pub fn from_file(file_path: &Path, sha1: [u8; 20]) -> Result<Self, String> {
        // Read the file entry itself so its mode can distinguish a symlink from a regular file.
        let meta = fs::symlink_metadata(file_path)
            .map_err(|e| format!("Failed to stat '{}': {e}", file_path.display()))?;

        let path = crate::core::fs::normalize_path(file_path);

        let mode = file_mode(&meta);

        let flags = path.len().min(0x0FFF) as u16;

        Ok(Self {
            ctime_sec: meta.ctime() as u32,
            ctime_nsec: meta.ctime_nsec() as u32,
            mtime_sec: meta.mtime() as u32,
            mtime_nsec: meta.mtime_nsec() as u32,
            dev: meta.dev() as u32,
            ino: meta.ino() as u32,
            mode,
            uid: meta.uid(),
            gid: meta.gid(),
            file_size: meta.size() as u32,
            sha1,
            flags,
            path,
        })
    }

    /// Read the two flag bits that distinguish a normal entry from conflict versions.
    pub fn stage(&self) -> u16 {
        (self.flags >> 12) & 0b11
    }

    /// Check whether the working file still matches this staged entry.
    /// Matching size, mode, and modification time lets us skip reading content.
    /// Otherwise compare the file's blob ID and mode; missing or unreadable files return an error.
    pub fn matches_disk(&self, path: &Path) -> Result<bool, String> {
        let meta = fs::symlink_metadata(path)
            .map_err(|e| format!("Failed to stat '{}': {e}", path.display()))?;
        let disk_mode = file_mode(&meta);

        // Trust the cached metadata when these fields match; this fast path does not read content.
        if meta.size() as u32 == self.file_size
            && disk_mode == self.mode
            && meta.mtime() as u32 == self.mtime_sec
            && meta.mtime_nsec() as u32 == self.mtime_nsec
        {
            return Ok(true);
        }

        // Changed metadata may be harmless, so compare the actual content before reporting a change.
        let content =
            fs::read(path).map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
        let disk_sha1 = hash_object(ObjectType::Blob, &content);
        Ok(disk_sha1 == self.sha1 && disk_mode == self.mode)
    }
}

impl Index {
    /// Build normal staged entries from a snapshot without reading working files.
    pub fn from_tree(tree: &TreeMap) -> Self {
        Self {
            entries: tree
                .iter()
                .map(|(path, &(mode, sha1))| IndexEntry::from_object(path, mode, sha1, 0))
                .collect(),
        }
    }

    /// Build entries for a snapshot using metadata from the current working files.
    /// The caller must already have put the intended content on disk: this function
    /// reads metadata but does not check that the supplied blob IDs match that content.
    pub fn from_worktree(tree: &TreeMap) -> Result<Self, String> {
        // Paths are relative to the current directory. Keep the supplied blob ID and stat the file.
        let entries = tree
            .iter()
            .map(|(path, &(_, sha1))| IndexEntry::from_file(Path::new(path), sha1))
            .collect::<Result<_, _>>()?;
        Ok(Self { entries })
    }

    /// Borrow a sorted view of normal entries. Conflict stages are left out, not resolved.
    pub fn stage_zero(&self) -> BTreeMap<&str, &IndexEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.stage() == 0)
            .map(|entry| (entry.path.as_str(), entry))
            .collect()
    }

    /// Turn staged entries into the path-to-object map used to create a commit tree.
    /// Reject any unresolved conflict stage rather than choosing a version for the user.
    pub fn to_tree_map(&self) -> Result<TreeMap, String> {
        self.entries
            .iter()
            .map(|entry| {
                // A commit needs one chosen version per path, not unresolved merge stages.
                if entry.stage() != 0 {
                    return Err(format!("Unmerged entry in index: '{}'", entry.path));
                }
                Ok((entry.path.clone(), (entry.mode, entry.sha1)))
            })
            .collect()
    }

    /// Read the version-2 staging index, or return an empty one if it does not exist.
    /// Check the header and checksum, then decode each entry and its padding.
    /// Some entry reads use unchecked slices, so these checks do not cover every malformed file.
    pub fn load(index_path: &Path) -> Result<Self, String> {
        // A new repository may not have an index until its first add.
        if !index_path.exists() {
            return Ok(Self::default());
        }

        let data = fs::read(index_path).map_err(|e| format!("Failed to read index: {e}"))?;

        // Require the 12-byte header, the 20-byte footer, and the index signature.
        if data.len() < 12 + 20 || &data[0..4] != b"DIRC" {
            return Err("Invalid or corrupted index file".to_string());
        }

        // The footer covers all preceding bytes, including any extension data.
        let content_end = data.len() - 20;
        let expected: [u8; 20] = Sha1::digest(&data[..content_end]).into();
        if data[content_end..] != expected {
            return Err("Index checksum mismatch".to_string());
        }

        let version = u32::from_be_bytes(data[4..8].try_into().unwrap());
        if version != 2 {
            return Err(format!("Unsupported index version: {version}"));
        }

        // The header tells us how many file entries follow.
        let count = u32::from_be_bytes(data[8..12].try_into().unwrap()) as usize;
        let mut entries = Vec::with_capacity(count);
        let mut pos = 12;

        // Each entry starts with 62 fixed bytes, followed by a path and null padding.
        for _ in 0..count {
            let start = pos;
            // Decode a four-byte number in the byte order used by the file format.
            let read_u32 = |i: usize| u32::from_be_bytes(data[i..i + 4].try_into().unwrap());

            let ctime_sec = read_u32(pos);
            let ctime_nsec = read_u32(pos + 4);
            let mtime_sec = read_u32(pos + 8);
            let mtime_nsec = read_u32(pos + 12);
            let dev = read_u32(pos + 16);
            let ino = read_u32(pos + 20);
            let mode = read_u32(pos + 24);
            let uid = read_u32(pos + 28);
            let gid = read_u32(pos + 32);
            let file_size = read_u32(pos + 36);
            let sha1: [u8; 20] = data[pos + 40..pos + 60].try_into().unwrap();
            let flags = u16::from_be_bytes(data[pos + 60..pos + 62].try_into().unwrap());

            pos += 62;
            let path_end = data[pos..]
                .iter()
                .position(|&b| b == 0)
                .ok_or("Corrupted index entry: missing null terminator")?
                + pos;

            // Read the path up to its first zero byte; invalid UTF-8 is replaced when decoded.
            let path = String::from_utf8_lossy(&data[pos..path_end]).to_string();

            // Skip the path terminator and enough zeros to align the next entry on eight bytes.
            let entry_len = path_end - start;
            pos = start + entry_len + (8 - (entry_len % 8));

            entries.push(IndexEntry {
                ctime_sec,
                ctime_nsec,
                mtime_sec,
                mtime_nsec,
                dev,
                ino,
                mode,
                uid,
                gid,
                file_size,
                sha1,
                flags,
                path,
            });
        }

        Ok(Self { entries })
    }

    /// Replace the first normal entry for this path, or append the supplied entry.
    /// This searches linearly and does not clear existing conflict stages.
    pub fn upsert(&mut self, entry: IndexEntry) {
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.path == entry.path && e.stage() == 0)
        {
            *existing = entry;
        } else {
            self.entries.push(entry);
        }
    }

    /// Remove every staged version of a path without touching the working file.
    pub fn remove(&mut self, path: &str) {
        self.entries.retain(|e| e.path != path);
    }

    /// Sort and serialize the staging area in Git's version-2 index layout.
    /// Write the completed bytes to index.lock and rename it over the destination.
    /// The temporary write is not an exclusive writer lock, and no fsync is performed.
    pub fn save(&mut self, index_path: &Path) -> Result<(), String> {
        // Saving gives paths a stable byte order, with conflict stages ordered within a path.
        self.entries.sort_by(|a, b| {
            a.path
                .as_bytes()
                .cmp(b.path.as_bytes())
                .then_with(|| a.stage().cmp(&b.stage()))
        });

        let mut buf = Vec::new();

        // Write the signature, version, and number of entries before the entry records.
        buf.extend_from_slice(b"DIRC");
        buf.extend_from_slice(&2u32.to_be_bytes());
        buf.extend_from_slice(&(self.entries.len() as u32).to_be_bytes());

        // Write cached metadata, the blob ID, flags, then the path and alignment padding.
        for e in &self.entries {
            buf.extend_from_slice(&e.ctime_sec.to_be_bytes());
            buf.extend_from_slice(&e.ctime_nsec.to_be_bytes());
            buf.extend_from_slice(&e.mtime_sec.to_be_bytes());
            buf.extend_from_slice(&e.mtime_nsec.to_be_bytes());
            buf.extend_from_slice(&e.dev.to_be_bytes());
            buf.extend_from_slice(&e.ino.to_be_bytes());
            buf.extend_from_slice(&e.mode.to_be_bytes());
            buf.extend_from_slice(&e.uid.to_be_bytes());
            buf.extend_from_slice(&e.gid.to_be_bytes());
            buf.extend_from_slice(&e.file_size.to_be_bytes());
            buf.extend_from_slice(&e.sha1);
            buf.extend_from_slice(&e.flags.to_be_bytes());

            let path_bytes = e.path.as_bytes();
            buf.extend_from_slice(path_bytes);

            let pad_len = 8 - ((62 + path_bytes.len()) % 8);
            buf.extend(std::iter::repeat_n(0u8, pad_len));
        }

        // Append a checksum so readers can detect a damaged or incomplete index.
        let checksum: [u8; 20] = Sha1::digest(&buf).into();
        buf.extend_from_slice(&checksum);

        // Replace the destination only after the full buffer has been written to the temporary path.
        let lock_path = index_path.with_extension("lock");
        fs::write(&lock_path, &buf).map_err(|e| format!("Failed to write index.lock: {e}"))?;
        fs::rename(&lock_path, index_path).map_err(|e| format!("Failed to replace index: {e}"))?;

        Ok(())
    }
}
