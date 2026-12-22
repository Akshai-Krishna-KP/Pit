//! Store content as Git-style objects: blobs, trees, commits, and annotated tags.
//! An object ID names the original header and content; the file on disk is zlib-compressed.

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use sha1::{Digest, Sha1};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// The four kinds of stored record Pit understands: content, directories, history, and tags.
pub enum ObjectType {
    Blob,
    Tree,
    Commit,
    Tag,
}

impl ObjectType {
    /// Use the lowercase object type written into a Git object header.
    pub fn as_str(&self) -> &'static str {
        match self {
            ObjectType::Blob => "blob",
            ObjectType::Tree => "tree",
            ObjectType::Commit => "commit",
            ObjectType::Tag => "tag",
        }
    }
}

impl std::str::FromStr for ObjectType {
    type Err = String;

    /// Read a header's type word, returning an error for types Pit does not know.
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "blob" => Ok(ObjectType::Blob),
            "tree" => Ok(ObjectType::Tree),
            "commit" => Ok(ObjectType::Commit),
            "tag" => Ok(ObjectType::Tag),
            _ => Err(format!("Unknown Git object type: '{s}'")),
        }
    }
}

/// Split a 40-character object ID into its two-character folder and remaining filename.
pub fn object_path(objects_dir: &Path, hash_hex: &str) -> Result<PathBuf, String> {
    if hash_hex.len() != 40 {
        return Err(format!("Invalid SHA-1 hash length: '{}'", hash_hex));
    }
    let (dir_name, file_name) = hash_hex.split_at(2);
    Ok(objects_dir.join(dir_name).join(file_name))
}

/// Calculate the ID of an object's type/length header and content, without writing a file.
pub fn hash_object(obj_type: ObjectType, content: &[u8]) -> [u8; 20] {
    let mut hasher = Sha1::new();
    hasher.update(format!("{} {}\0", obj_type.as_str(), content.len()).as_bytes());
    hasher.update(content);
    hasher.finalize().into()
}

/// Store a loose object and return its raw ID.
/// Calculate the ID first and skip the write if that object already exists.
/// For new content, compress the header and body together and save them under that ID.
pub fn write_object(
    objects_dir: &Path,
    obj_type: ObjectType,
    content: &[u8],
) -> Result<[u8; 20], String> {
    // The filename comes from uncompressed content, so compression settings do not change its ID.
    let hash_bytes: [u8; 20] = hash_object(obj_type, content);
    let hash_hex = hex::encode(hash_bytes);
    let obj_path = object_path(objects_dir, &hash_hex)?;

    // The same object can be shared by many commits; do not store another copy.
    if !obj_path.exists() {
        if let Some(parent) = obj_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create object dir: {e}"))?;
        }

        // Git includes the object type and byte length before the content, followed by a zero byte.
        let header = format!("{} {}\0", obj_type.as_str(), content.len());
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(header.as_bytes())
            .map_err(|e| format!("Failed to compress object: {e}"))?;
        encoder
            .write_all(content)
            .map_err(|e| format!("Failed to compress object: {e}"))?;
        // Finish the compressed stream before attempting to save its bytes.
        let compressed = encoder
            .finish()
            .map_err(|e| format!("Failed to finish compression: {e}"))?;

        fs::write(&obj_path, compressed).map_err(|e| format!("Failed to write object: {e}"))?;
    }

    Ok(hash_bytes)
}

/// Read one loose object and return its type and original content.
/// Decompress the file, separate the header at its zero byte, and check that
/// the stored length agrees with the decoded body.
pub fn read_object(objects_dir: &Path, hash_hex: &str) -> Result<(ObjectType, Vec<u8>), String> {
    let obj_path = object_path(objects_dir, hash_hex)?;
    let compressed =
        fs::read(&obj_path).map_err(|e| format!("Failed to read object '{hash_hex}': {e}"))?;

    // Restore the original bytes before trying to interpret their header.
    let mut decoder = ZlibDecoder::new(&compressed[..]);
    let mut data = Vec::new();
    decoder
        .read_to_end(&mut data)
        .map_err(|e| format!("Failed to decompress object '{hash_hex}': {e}"))?;

    // The first zero byte ends the header; the rest belongs to the object body.
    let null_pos = data
        .iter()
        .position(|&b| b == 0)
        .ok_or_else(|| format!("Corrupted object '{hash_hex}': missing null byte"))?;

    let header = std::str::from_utf8(&data[..null_pos])
        .map_err(|_| format!("Corrupted object '{hash_hex}': invalid UTF-8 header"))?;

    let (type_str, len_str) = header
        .split_once(' ')
        .ok_or_else(|| format!("Corrupted object '{hash_hex}': malformed header"))?;

    // Use the header length to catch a body that was cut short or has extra bytes.
    let expected_len: usize = len_str
        .parse()
        .map_err(|_| format!("Corrupted object '{hash_hex}': invalid length"))?;

    let body = data[null_pos + 1..].to_vec();
    if body.len() != expected_len {
        return Err(format!(
            "Corrupted object '{hash_hex}': length mismatch (expected {expected_len}, got {})",
            body.len()
        ));
    }

    Ok((type_str.parse()?, body))
}

/// Read an object as file content, rejecting a tree, commit, or tag in its place.
pub fn read_blob(objects_dir: &Path, sha1: [u8; 20]) -> Result<Vec<u8>, String> {
    let hash = hex::encode(sha1);
    let (object_type, content) = read_object(objects_dir, &hash)?;
    if object_type != ObjectType::Blob {
        return Err(format!("Expected blob object for '{hash}'"));
    }
    Ok(content)
}

/// Write a commit or tag-style text body: headers, a blank line, then a message.
/// Keep one separator between headers and message and add a final newline if needed.
pub fn write_message_object(
    objects_dir: &Path,
    object_type: ObjectType,
    headers: &str,
    message: &str,
) -> Result<String, String> {
    let mut body = format!("{}\n\n{message}", headers.trim_end_matches('\n'));
    if !body.ends_with('\n') {
        body.push('\n');
    }
    Ok(hex::encode(write_object(
        objects_dir,
        object_type,
        body.as_bytes(),
    )?))
}
