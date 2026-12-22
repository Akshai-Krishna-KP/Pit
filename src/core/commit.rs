//! Read and write commits: records that connect a file snapshot to its history and author.

use std::path::Path;

use crate::core::objects::{ObjectType, read_object, write_message_object};

/// A snapshot ID, links to earlier commits, and the people and message attached to it.
pub struct Commit {
    pub tree: String,
    pub parents: Vec<String>,
    pub author: String,
    pub committer: String,
    pub message: String,
}

impl Commit {
    /// Store this commit and return its object ID.
    /// The headers name its tree, parents, author, and committer; a blank line separates
    /// them from the message. More than one parent represents a merge.
    pub fn write(&self, objects_dir: &Path) -> Result<String, String> {
        let mut headers = format!("tree {}\n", self.tree);
        // A first commit has no parents; a normal commit has one; a merge can have several.
        for parent in &self.parents {
            headers.push_str(&format!("parent {parent}\n"));
        }
        // Author describes who wrote the change; committer describes who recorded this version.
        headers.push_str(&format!(
            "author {}\ncommitter {}\n",
            self.author, self.committer
        ));
        write_message_object(objects_dir, ObjectType::Commit, &headers, &self.message)
    }
}

/// Read a stored commit into fields the rest of Pit can use.
/// Check the object type, separate headers from the message, and collect every
/// parent. Keep the original author and message text so rebase can reuse them.
pub fn read_commit(objects_dir: &Path, hash: &str) -> Result<Commit, String> {
    let (object_type, body) = read_object(objects_dir, hash)?;
    if object_type != ObjectType::Commit {
        return Err(format!("Expected commit object for '{hash}'"));
    }
    let text =
        String::from_utf8(body).map_err(|_| format!("Commit '{hash}' contains invalid UTF-8"))?;
    // The first empty line ends the headers. Later empty lines belong to the message.
    let (headers, message) = text.split_once("\n\n").unwrap_or((&text, ""));
    let mut tree = None;
    let mut parents = Vec::new();
    let mut author = String::new();
    let mut committer = String::new();
    // Read the fields Pit understands and leave unrelated headers alone.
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
    // Without a tree we would not know which files this commit contains.
    Ok(Commit {
        tree: tree.ok_or_else(|| format!("Commit '{hash}' is missing a tree header"))?,
        parents,
        author,
        committer,
        message: message.to_string(),
    })
}
