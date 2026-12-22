//! Read .pitignore and decide which discovered paths should be skipped during a directory walk.

use std::fs;
use std::path::Path;

/// One pattern and its include-again, directory-only, and root-based switches.
struct IgnoreRule {
    negated: bool,
    dir_only: bool,
    anchored: bool,
    pattern: String,
}

/// Rules in file order, so a later rule can override an earlier match.
pub struct PitIgnore {
    rules: Vec<IgnoreRule>,
}

impl PitIgnore {
    /// Turn nonempty .pitignore lines into rules, keeping their order.
    /// A leading ! includes a match again; a trailing / limits a rule to directories;
    /// a leading / makes it match from the repository root.
    pub fn load(root: &Path) -> Self {
        let content = fs::read_to_string(root.join(".pitignore")).unwrap_or_default();
        let mut rules = Vec::new();

        for raw in content.lines() {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            // Separate the rule markers from the filename pattern that will be matched.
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

    /// Check a normalized relative path against the rules in order.
    /// Use the full path for root-based or slash-containing patterns, otherwise use
    /// just the final name. A later matching rule can change an earlier decision.
    pub fn is_ignored(&self, path: &str, is_dir: bool) -> bool {
        let file_name = path.rsplit('/').next().unwrap_or(path);
        let mut ignored = false;

        // Keep scanning after a match: the last matching rule decides whether to ignore the path.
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

/// Match text using ? for one character and * for any number of characters.
/// Remember the most recent star so a failed match can retry with the star
/// covering one more character instead of starting the whole search again.
fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0, 0);
    let (mut star, mut match_pos) = (None, 0);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        // A star can first match nothing; remember it in case we need to expand it later.
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            match_pos = ti;
            pi += 1;
        // The direct match failed. Let the remembered star consume one more character and retry.
        } else if let Some(s) = star {
            pi = s + 1;
            match_pos += 1;
            ti = match_pos;
        } else {
            return false;
        }
    }

    // Once all text is consumed, only trailing stars may remain in the pattern.
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }

    pi == p.len()
}
