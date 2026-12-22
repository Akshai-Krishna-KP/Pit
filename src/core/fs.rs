use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Normalizes a path to repo-relative with `/` separators and no leading `./`.
pub fn normalize_path(path: &Path) -> String {
    path.strip_prefix(".")
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

struct IgnoreRule {
    negated: bool,
    dir_only: bool,
    anchored: bool,
    pattern: String,
}

pub struct PitIgnore {
    rules: Vec<IgnoreRule>,
}

impl PitIgnore {
    /// Loads rules from `.pitignore` at the repo root (empty if missing).
    pub fn load(root: &Path) -> Self {
        let content = fs::read_to_string(root.join(".pitignore")).unwrap_or_default();
        let mut rules = Vec::new();

        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            let (negated, line) = match line.strip_prefix('!') {
                Some(rest) => (true, rest),
                None => (false, line),
            };

            let (dir_only, line) = match line.strip_suffix('/') {
                Some(rest) => (true, rest),
                None => (false, line),
            };

            let (anchored, line) = match line.strip_prefix('/') {
                Some(rest) => (true, rest),
                None => (false, line),
            };

            if !line.is_empty() {
                rules.push(IgnoreRule {
                    negated,
                    dir_only,
                    anchored,
                    pattern: line.to_string(),
                });
            }
        }

        Self { rules }
    }

    /// Returns `true` if `path` (normalized repo-relative) should be ignored.
    pub fn is_ignored(&self, path: &Path, is_dir: bool) -> bool {
        let norm = normalize_path(path);
        let file_name = norm.rsplit('/').next().unwrap_or(&norm);
        let mut ignored = false;

        for rule in &self.rules {
            if rule.dir_only && !is_dir {
                continue;
            }

            let target = if rule.anchored || rule.pattern.contains('/') {
                norm.as_str()
            } else {
                file_name
            };

            if wildcard_match(&rule.pattern, target) {
                ignored = !rule.negated;
            }
        }

        ignored
    }
}

/// Simple glob matcher supporting `*` (any chars) and `?` (single char).
fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0, 0);
    let (mut star, mut match_pos) = (None, 0);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            match_pos = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            match_pos += 1;
            ti = match_pos;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }

    pi == p.len()
}

fn collect_files_inner(
    path: &Path,
    ignore: &PitIgnore,
    explicit: bool,
    out: &mut BTreeSet<PathBuf>,
) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("Path '{}' does not exist", path.display()));
    }

    let is_dir = path.is_dir();

    // Skip repo internals always
    if is_dir {
        if let Some(name) = path.file_name() {
            if name == ".pit" {
                return Ok(());
            }
        }
    }

    // Apply `.Pitignore` during directory traversal (never block an explicitly named file)
    if !explicit && ignore.is_ignored(path, is_dir) {
        return Ok(());
    }

    if path.is_file() {
        out.insert(path.to_path_buf());
        return Ok(());
    }

    if is_dir {
        let entries = fs::read_dir(path)
            .map_err(|e| format!("Failed to read dir '{}': {e}", path.display()))?;

        for entry in entries {
            let entry = entry.map_err(|e| format!("Failed to read dir entry: {e}"))?;
            collect_files_inner(&entry.path(), ignore, false, out)?;
        }
    }

    Ok(())
}

/// Recursively collects all non-ignored file paths under `path`, skipping `.pit` 
pub fn collect_files(path: &Path, out: &mut BTreeSet<PathBuf>) -> Result<(), String> {
    let ignore = PitIgnore::load(Path::new("."));
    collect_files_inner(path, &ignore, true, out)
}
