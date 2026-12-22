use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use sha1::{Digest, Sha1};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectType {
    Blob,
    Tree,
    Commit,
    Tag,
}

impl ObjectType {
    /// Returns the exact lowercase header word Git expects.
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

/// Converts a 40-char hex SHA-1 hash into `<objects_dir>/<2>/<38>`.
pub fn object_path(objects_dir: &Path, hash_hex: &str) -> Result<PathBuf, String> {
    if hash_hex.len() != 40 {
        return Err(format!("Invalid SHA-1 hash length: '{}'", hash_hex));
    }
    let (dir_name, file_name) = hash_hex.split_at(2);
    Ok(objects_dir.join(dir_name).join(file_name))
}

/// Computes the 20-byte Git SHA-1 hash of an object strictly in memory (does not write to disk).
pub fn hash_object(obj_type: ObjectType, content: &[u8]) -> [u8; 20] {
    let mut hasher = Sha1::new();
    hasher.update(format!("{} {}\0", obj_type.as_str(), content.len()).as_bytes());
    hasher.update(content);
    hasher.finalize().into()
}

/// Prepends `<type> <len>\0`, hashes with SHA-1, zlib-compresses, and writes to `.pit/objects/`.
/// Returns the raw 20-byte SHA-1 hash.
pub fn write_object(
    objects_dir: &Path,
    obj_type: ObjectType,
    content: &[u8],
) -> Result<[u8; 20], String> {
    let hash_bytes: [u8; 20] = hash_object(obj_type, content);
    let hash_hex = hex::encode(hash_bytes);
    let obj_path = object_path(objects_dir, &hash_hex)?;

    // Content-addressed: skip writing if this exact object already exists
    if !obj_path.exists() {
        if let Some(parent) = obj_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed to create object dir: {e}"))?;
        }

        let header = format!("{} {}\0", obj_type.as_str(), content.len());
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(header.as_bytes())
            .map_err(|e| format!("Failed to compress object: {e}"))?;
        encoder
            .write_all(content)
            .map_err(|e| format!("Failed to compress object: {e}"))?;
        let compressed = encoder
            .finish()
            .map_err(|e| format!("Failed to finish compression: {e}"))?;

        fs::write(&obj_path, compressed).map_err(|e| format!("Failed to write object: {e}"))?;
    }

    Ok(hash_bytes)
}

/// Reads and decompresses an object from `.pit/objects/`, returning `(ObjectType, raw_body)`.
pub fn read_object(objects_dir: &Path, hash_hex: &str) -> Result<(ObjectType, Vec<u8>), String> {
    let obj_path = object_path(objects_dir, hash_hex)?;
    let compressed =
        fs::read(&obj_path).map_err(|e| format!("Failed to read object '{hash_hex}': {e}"))?;

    let mut decoder = ZlibDecoder::new(&compressed[..]);
    let mut data = Vec::new();
    decoder
        .read_to_end(&mut data)
        .map_err(|e| format!("Failed to decompress object '{hash_hex}': {e}"))?;

    // Split at the first null byte: "<type> <len>" | "<raw_body>"
    let null_pos = data
        .iter()
        .position(|&b| b == 0)
        .ok_or_else(|| format!("Corrupted object '{hash_hex}': missing null byte"))?;

    let header = std::str::from_utf8(&data[..null_pos])
        .map_err(|_| format!("Corrupted object '{hash_hex}': invalid UTF-8 header"))?;

    let (type_str, len_str) = header
        .split_once(' ')
        .ok_or_else(|| format!("Corrupted object '{hash_hex}': malformed header"))?;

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
/// Reads and validates a blob object, returning its raw content.
pub fn read_blob(objects_dir: &Path, sha1: [u8; 20]) -> Result<Vec<u8>, String> {
    let hash = hex::encode(sha1);
    let (object_type, content) = read_object(objects_dir, &hash)?;
    if object_type != ObjectType::Blob {
        return Err(format!("Expected blob object for '{hash}'"));
    }
    Ok(content)
}

/// Writes a text object with a blank header separator and a final newline.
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
