use std::fs;
use std::path::Path;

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
    pub fn is_ignored(&self, path: &str, is_dir: bool) -> bool {
        let file_name = path.rsplit('/').next().unwrap_or(path);
        let mut ignored = false;

        for rule in &self.rules {
            if rule.dir_only && !is_dir {
                continue;
            }

            let target = if rule.anchored || rule.pattern.contains('/') {
                path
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
