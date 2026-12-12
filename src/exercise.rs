//! Discovery and loading of exercise packages.
//!
//! A package is any directory that contains `question.md` and `verify.sh`.
//! Its ID is the directory name. Nothing here knows what an exercise is about.

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const QUESTION: &str = "question.md";
pub const VERIFY: &str = "verify.sh";
pub const SETUP_YAML: &str = "setup.yaml";
pub const SETUP_SH: &str = "setup.sh";
pub const SOLUTION: &str = "solution.md";

/// "practice-" + id must be a valid namespace name (DNS-1123 label, max 63).
const MAX_ID_LEN: usize = 63 - "practice-".len();
const MAX_DEPTH: usize = 6;

/// Optional YAML front matter of question.md. Unknown keys are ignored.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub struct Meta {
    pub title: Option<String>,
    pub category: Option<String>,
    pub difficulty: Option<String>,
    pub estimated_minutes: Option<u32>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Exercise {
    pub id: String,
    /// Absolute path of the package directory.
    pub dir: PathBuf,
    pub meta: Meta,
    /// question.md without front matter.
    pub question: String,
}

impl Exercise {
    /// Load a single package directory.
    pub fn load(dir: &Path) -> Result<Exercise> {
        let dir = dir
            .canonicalize()
            .with_context(|| format!("exercise directory {} not found", dir.display()))?;
        let id = dir
            .file_name()
            .and_then(|n| n.to_str())
            .context("exercise directory has no valid UTF-8 name")?
            .to_string();
        validate_id(&id).with_context(|| format!("invalid exercise package {}", dir.display()))?;
        for f in [QUESTION, VERIFY] {
            if !dir.join(f).is_file() {
                bail!("invalid exercise package {}: missing {f}", dir.display());
            }
        }
        let text = fs::read_to_string(dir.join(QUESTION))
            .with_context(|| format!("reading {}", dir.join(QUESTION).display()))?;
        let (front, body) = split_front_matter(&text)
            .with_context(|| format!("invalid front matter in {}", dir.join(QUESTION).display()))?;
        let meta = match front {
            Some(y) if !y.trim().is_empty() => serde_yaml_ng::from_str(y).with_context(|| {
                format!("invalid front matter in {}", dir.join(QUESTION).display())
            })?,
            _ => Meta::default(),
        };
        Ok(Exercise {
            id,
            dir,
            meta,
            question: body.to_string(),
        })
    }

    pub fn title(&self) -> &str {
        self.meta.title.as_deref().unwrap_or(&self.id)
    }

    pub fn file(&self, name: &str) -> Option<PathBuf> {
        let p = self.dir.join(name);
        p.is_file().then_some(p)
    }
}

pub fn validate_id(id: &str) -> Result<()> {
    let ok = !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-')
        && !id.ends_with('-');
    if !ok {
        bail!(
            "exercise ID '{id}' (the directory name) must be lowercase letters, digits and '-', \
             start and end alphanumeric, and be at most {MAX_ID_LEN} characters"
        );
    }
    Ok(())
}

/// Split "---\n<yaml>\n---\n<body>" into (yaml, body). No front matter -> (None, text).
pub fn split_front_matter(text: &str) -> Result<(Option<&str>, &str)> {
    let rest = match text
        .strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
    {
        Some(r) => r,
        None => return Ok((None, text)),
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end() == "---" {
            let yaml = &rest[..offset];
            let body = &rest[offset + line.len()..];
            return Ok((Some(yaml), body.trim_start_matches(['\n', '\r'])));
        }
        offset += line.len();
    }
    bail!("front matter starts with '---' but is never closed")
}

/// Find all packages under `root`. Broken packages and duplicate IDs are errors.
pub fn discover(root: &Path) -> Result<Vec<Exercise>> {
    let root = root
        .canonicalize()
        .with_context(|| format!("exercises directory {} not found", root.display()))?;
    if !root.is_dir() {
        bail!("{} is not a directory", root.display());
    }
    let mut found = Vec::new();
    let mut errors = Vec::new();
    walk(&root, 0, &mut found, &mut errors)?;

    let mut by_id: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
    for e in &found {
        by_id.entry(e.id.clone()).or_default().push(e.dir.clone());
    }
    for (id, dirs) in &by_id {
        if dirs.len() > 1 {
            let list: Vec<String> = dirs.iter().map(|d| format!("  {}", d.display())).collect();
            errors.push(format!(
                "duplicate exercise ID '{id}':\n{}",
                list.join("\n")
            ));
        }
    }
    if !errors.is_empty() {
        bail!(
            "invalid exercises in {}:\n{}",
            root.display(),
            errors.join("\n")
        );
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(found)
}

fn walk(
    dir: &Path,
    depth: usize,
    found: &mut Vec<Exercise>,
    errors: &mut Vec<String>,
) -> Result<()> {
    let has_q = dir.join(QUESTION).is_file();
    let has_v = dir.join(VERIFY).is_file();
    if has_q || has_v {
        // A package; its subdirectories (tests, helpers, ...) belong to it.
        match Exercise::load(dir) {
            Ok(e) => found.push(e),
            Err(e) => errors.push(format!("{e:#}")),
        }
        return Ok(());
    }
    if depth >= MAX_DEPTH {
        return Ok(());
    }
    let mut entries: Vec<_> = fs::read_dir(dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            walk(&path, depth + 1, found, errors)?;
        }
    }
    Ok(())
}

pub fn find(root: &Path, id: &str) -> Result<Exercise> {
    validate_id(id)?;
    let all = discover(root)?;
    match all.into_iter().find(|e| e.id == id) {
        Some(e) => Ok(e),
        None => bail!(
            "exercise '{id}' not found in {} (see `practice list`)",
            root.display()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn pkg(root: &Path, rel: &str, question: &str) {
        let d = root.join(rel);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(QUESTION), question).unwrap();
        fs::write(d.join(VERIFY), "#!/bin/bash\n").unwrap();
    }

    #[test]
    fn front_matter_is_optional() {
        assert_eq!(split_front_matter("# Q\n").unwrap(), (None, "# Q\n"));
        let (y, b) = split_front_matter("---\ntitle: X\n---\n\n# Q\n").unwrap();
        assert_eq!(y, Some("title: X\n"));
        assert_eq!(b, "# Q\n");
        assert!(split_front_matter("---\ntitle: X\n# never closed\n").is_err());
    }

    #[test]
    fn discovers_nested_packages_with_and_without_metadata() {
        let t = TempDir::new().unwrap();
        pkg(
            t.path(),
            "ckad/ex-b",
            "---\ntitle: B\ndifficulty: easy\nestimated_minutes: 5\ntags: [x]\nextra: 1\n---\nBody",
        );
        pkg(t.path(), "ex-a", "No metadata here");
        // Subdirectories of a package are not packages.
        pkg(t.path(), "ckad/ex-b/tests/inner", "x");
        let all = discover(t.path()).unwrap();
        let ids: Vec<_> = all.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["ex-a", "ex-b"]);
        assert_eq!(all[0].title(), "ex-a");
        assert_eq!(all[1].meta.difficulty.as_deref(), Some("easy"));
        assert_eq!(all[1].meta.estimated_minutes, Some(5));
        assert_eq!(all[1].question, "Body");
        assert!(all[1].dir.is_absolute());
    }

    #[test]
    fn duplicate_ids_are_rejected() {
        let t = TempDir::new().unwrap();
        pkg(t.path(), "a/same", "x");
        pkg(t.path(), "b/same", "x");
        let err = format!("{:#}", discover(t.path()).unwrap_err());
        assert!(err.contains("duplicate exercise ID 'same'"), "{err}");
    }

    #[test]
    fn incomplete_package_is_rejected() {
        let t = TempDir::new().unwrap();
        let d = t.path().join("only-question");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join(QUESTION), "x").unwrap();
        let err = format!("{:#}", discover(t.path()).unwrap_err());
        assert!(err.contains("missing verify.sh"), "{err}");
    }

    #[test]
    fn invalid_ids_and_front_matter_are_rejected() {
        let t = TempDir::new().unwrap();
        pkg(t.path(), "Bad_ID", "x");
        assert!(discover(t.path()).is_err());

        let t = TempDir::new().unwrap();
        pkg(t.path(), "ok", "---\ntitle: [unclosed\n---\n");
        assert!(discover(t.path()).is_err());

        assert!(validate_id("ckad-001").is_ok());
        assert!(validate_id("-x").is_err());
        assert!(validate_id("../etc").is_err());
        assert!(validate_id(&"a".repeat(55)).is_err());
    }

    #[test]
    fn find_reports_unknown_id() {
        let t = TempDir::new().unwrap();
        pkg(t.path(), "one", "x");
        assert_eq!(find(t.path(), "one").unwrap().id, "one");
        assert!(find(t.path(), "two").is_err());
    }
}
