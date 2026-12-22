use std::path::Path;

use crate::core::objects::{ObjectType, read_object, write_message_object};

/// Commit data independent of terminal formatting and graph traversal.
pub struct Commit {
    pub tree: String,
    pub parents: Vec<String>,
    pub author: String,
    pub committer: String,
    pub message: String,
}

impl Commit {
    /// Serializes all parents and preserves author and message text.
    pub fn write(&self, objects_dir: &Path) -> Result<String, String> {
        let mut headers = format!("tree {}\n", self.tree);
        for parent in &self.parents {
            headers.push_str(&format!("parent {parent}\n"));
        }
        headers.push_str(&format!(
            "author {}\ncommitter {}\n",
            self.author, self.committer
        ));
        write_message_object(objects_dir, ObjectType::Commit, &headers, &self.message)
    }
}

pub fn read_commit(objects_dir: &Path, hash: &str) -> Result<Commit, String> {
    let (object_type, body) = read_object(objects_dir, hash)?;
    if object_type != ObjectType::Commit {
        return Err(format!("Expected commit object for '{hash}'"));
    }
    let text =
        String::from_utf8(body).map_err(|_| format!("Commit '{hash}' contains invalid UTF-8"))?;
    let (headers, message) = text.split_once("\n\n").unwrap_or((&text, ""));
    let mut tree = None;
    let mut parents = Vec::new();
    let mut author = String::new();
    let mut committer = String::new();
    for line in headers.lines() {
        if let Some(value) = line.strip_prefix("tree ") {
            tree = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("parent ") {
            parents.push(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("author ") {
            author = value.to_string();
        } else if let Some(value) = line.strip_prefix("committer ") {
            committer = value.to_string();
        }
    }
    Ok(Commit {
        tree: tree.ok_or_else(|| format!("Commit '{hash}' is missing a tree header"))?,
        parents,
        author,
        committer,
        message: message.to_string(),
    })
}
