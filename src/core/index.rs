// Data-Structure
// IndexEntry = represents one staged file
//      File metadata, Content pointer, Flags, Path
// Index = list of IndexEntry item

// Core Operation
// Build an entry from disk
// Load (deserialize)
// Modify in memory
// Save (serialize)

// Rules
// Big-endian byte order
// 8-byte alignment padding at the end of every entry
// Always sorted by raw path bytes
// Never duplicate the same (path, stage) pair

// Most important Part. Handle with care.

use sha1::{Digest, Sha1};
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use crate::core::fs::file_mode;
use crate::core::objects::{ObjectType, hash_object};
use crate::core::tree::TreeMap;

#[derive(Debug, Clone)]
pub struct IndexEntry {
    // Filesystem metadata
    // This much value is stored as cache for speed
    // And 1-1 interoperability between Git and Pit
    pub ctime_sec: u32,
    pub ctime_nsec: u32,
    pub mtime_sec: u32,
    pub mtime_nsec: u32,
    pub dev: u32,
    pub ino: u32,
    pub mode: u32, // 0o100644 (file), 0o100755 (exec), 0o120000 (symlink)
    pub uid: u32,
    pub gid: u32,
    pub file_size: u32,

    // Object Identity
    pub sha1: [u8; 20],

    // Flags & Path
    pub flags: u16,
    pub path: String,
}

#[derive(Debug, Default)]
pub struct Index {
    pub entries: Vec<IndexEntry>,
}

// Build an Entry from Disk
// Read files metadata, normalize the path to repo-relative with / separators
// and packs mode and flags
impl IndexEntry {
    /// Builds an entry from object metadata without a filesystem stat cache.
    /// Stage 0 is normal; stages 1/2/3 represent base/ours/theirs conflicts.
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
            flags: ((stage & 0b11) << 12) | path.len().min(0x0FFF) as u16,
            path: path.to_string(),
        }
    }

    pub fn from_file(file_path: &Path, sha1: [u8; 20]) -> Result<Self, String> {
        // Queries the metadata about a file without following symlinks.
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

    pub fn stage(&self) -> u16 {
        (self.flags >> 12) & 0b11
    }

    pub fn matches_disk(&self, path: &Path) -> Result<bool, String> {
        let meta = fs::symlink_metadata(path)
            .map_err(|e| format!("Failed to stat '{}': {e}", path.display()))?;
        let disk_mode = file_mode(&meta);

        // Fast path: if size, mode and mtime match skip hashing
        if meta.size() as u32 == self.file_size
            && disk_mode == self.mode
            && meta.mtime() as u32 == self.mtime_sec
            && meta.mtime_nsec() as u32 == self.mtime_nsec
        {
            return Ok(true);
        }

        // Slow path: stat changed, verify actual blob hash and mode
        let content =
            fs::read(path).map_err(|e| format!("Failed to read '{}': {e}", path.display()))?;
        let disk_sha1 = hash_object(ObjectType::Blob, &content);
        Ok(disk_sha1 == self.sha1 && disk_mode == self.mode)
    }
}

impl Index {
    /// Builds an index without reading or modifying working files.
    pub fn from_tree(tree: &TreeMap) -> Self {
        Self {
            entries: tree
                .iter()
                .map(|(path, &(mode, sha1))| IndexEntry::from_object(path, mode, sha1, 0))
                .collect(),
        }
    }

    /// Builds an index using the current working files' stat information.
    pub fn from_worktree(tree: &TreeMap) -> Result<Self, String> {
        let entries = tree
            .iter()
            .map(|(path, &(_, sha1))| IndexEntry::from_file(Path::new(path), sha1))
            .collect::<Result<_, _>>()?;
        Ok(Self { entries })
    }

    pub fn stage_zero(&self) -> BTreeMap<&str, &IndexEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.stage() == 0)
            .map(|entry| (entry.path.as_str(), entry))
            .collect()
    }

    /// Returns the staged tree, rejecting unresolved conflicts.
    pub fn to_tree_map(&self) -> Result<TreeMap, String> {
        self.entries
            .iter()
            .map(|entry| {
                if entry.stage() != 0 {
                    return Err(format!("Unmerged entry in index: '{}'", entry.path));
                }
                Ok((entry.path.clone(), (entry.mode, entry.sha1)))
            })
            .collect()
    }

    // Load (Deserialize)
    // Reads .pit/index, checks "DIRC", version 2,
    // and the trailing SHA-1 checksum, then parses each aligned entry.
    pub fn load(index_path: &Path) -> Result<Self, String> {
        if !index_path.exists() {
            return Ok(Self::default());
        }

        let data = fs::read(index_path).map_err(|e| format!("Failed to read index: {e}"))?;

        if data.len() < 12 + 20 || &data[0..4] != b"DIRC" {
            return Err("Invalid or corrupted index file".to_string());
        }

        // Verify trailing 20-byte SHA-1 checksum
        let content_end = data.len() - 20;
        let expected: [u8; 20] = Sha1::digest(&data[..content_end]).into();
        if data[content_end..] != expected {
            return Err("Index checksum mismatch".to_string());
        }

        let version = u32::from_be_bytes(data[4..8].try_into().unwrap());
        if version != 2 {
            return Err(format!("Unsupported index version: {version}"));
        }

        let count = u32::from_be_bytes(data[8..12].try_into().unwrap()) as usize;
        let mut entries = Vec::with_capacity(count);
        let mut pos = 12;

        for _ in 0..count {
            let start = pos;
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

            let path = String::from_utf8_lossy(&data[pos..path_end]).to_string();

            // Skip 1..=8 null padding bytes to next 8-byte boundary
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

    // Modify in Memory
    // Replaces an existing stage-0 entry
    // with the same path (so no duplicates sneak in), or deletes one.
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

    pub fn remove(&mut self, path: &str) {
        self.entries.retain(|e| e.path != path);
    }

    // Save (Serialize)
    // Sorts by raw path bytes,
    // writes the header + padded entries + SHA-1 checksum,
    // and swaps atomically via index.lock.
    pub fn save(&mut self, index_path: &Path) -> Result<(), String> {
        self.entries.sort_by(|a, b| {
            a.path
                .as_bytes()
                .cmp(b.path.as_bytes())
                .then_with(|| a.stage().cmp(&b.stage()))
        });

        let mut buf = Vec::new();

        // 12-byte header
        buf.extend_from_slice(b"DIRC");
        buf.extend_from_slice(&2u32.to_be_bytes());
        buf.extend_from_slice(&(self.entries.len() as u32).to_be_bytes());

        // Entries (62 bytes + path + 1..=8 null padding bytes)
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

        // 20-byte SHA-1 checksum footer
        let checksum: [u8; 20] = Sha1::digest(&buf).into();
        buf.extend_from_slice(&checksum);

        // Atomic write
        let lock_path = index_path.with_extension("lock");
        fs::write(&lock_path, &buf).map_err(|e| format!("Failed to write index.lock: {e}"))?;
        fs::rename(&lock_path, index_path).map_err(|e| format!("Failed to replace index: {e}"))?;

        Ok(())
    }
}
