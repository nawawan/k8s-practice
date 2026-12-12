//! Current session and result history, stored as JSON files.

use crate::grader::{Check, Report};
use crate::Ctx;
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub exercise_id: String,
    pub namespace: String,
    pub exercise_dir: PathBuf,
    pub started_at: DateTime<Utc>,
    pub status: String,
}

impl Session {
    pub fn elapsed_secs(&self) -> i64 {
        (Utc::now() - self.started_at).num_seconds()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResultRecord {
    pub exercise_id: String,
    pub started_at: DateTime<Utc>,
    pub finished_at: DateTime<Utc>,
    pub elapsed_seconds: i64,
    pub score: u32,
    pub max_score: u32,
    pub checks: Vec<Check>,
}

/// Write via a temporary file + rename so readers never see a partial file.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let dir = path.parent().context("path has no parent")?;
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        std::process::id()
    ));
    fs::write(&tmp, data).with_context(|| format!("writing {}", tmp.display()))?;
    fs::rename(&tmp, path).with_context(|| format!("replacing {}", path.display()))?;
    Ok(())
}

pub fn load(ctx: &Ctx) -> Result<Option<Session>> {
    let path = ctx.session_file();
    if !path.exists() {
        return Ok(None);
    }
    let text = fs::read_to_string(&path)?;
    let s = serde_json::from_str(&text).with_context(|| {
        format!(
            "corrupt session file {} (delete it to start over)",
            path.display()
        )
    })?;
    Ok(Some(s))
}

pub fn require(ctx: &Ctx) -> Result<Session> {
    load(ctx)?.context("no active exercise; start one with `practice start <id>`")
}

pub fn save(ctx: &Ctx, s: &Session) -> Result<()> {
    write_atomic(
        &ctx.session_file(),
        serde_json::to_string_pretty(s)?.as_bytes(),
    )
}

/// Remove the session file and the session's state directory.
pub fn clear(ctx: &Ctx) -> Result<()> {
    if let Some(s) = load(ctx).ok().flatten() {
        let state = ctx.state_dir(&s.exercise_id);
        if state.exists() {
            fs::remove_dir_all(state)?;
        }
    }
    let path = ctx.session_file();
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn save_result(
    ctx: &Ctx,
    s: &Session,
    report: &Report,
    finished_at: DateTime<Utc>,
) -> Result<PathBuf> {
    let rec = ResultRecord {
        exercise_id: s.exercise_id.clone(),
        started_at: s.started_at,
        finished_at,
        elapsed_seconds: (finished_at - s.started_at).num_seconds(),
        score: report.score,
        max_score: report.max_score,
        checks: report.checks.clone(),
    };
    let dir = ctx.results_dir();
    let stamp = finished_at.format("%Y%m%dT%H%M%SZ");
    // Never overwrite an earlier attempt.
    let mut path = dir.join(format!("{}-{stamp}.json", s.exercise_id));
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("{}-{stamp}-{n}.json", s.exercise_id));
        n += 1;
    }
    write_atomic(&path, serde_json::to_string_pretty(&rec)?.as_bytes())?;
    Ok(path)
}

pub fn history(ctx: &Ctx) -> Result<Vec<ResultRecord>> {
    let dir = ctx.results_dir();
    let mut out = Vec::new();
    if !dir.exists() {
        return Ok(out);
    }
    for entry in fs::read_dir(&dir)? {
        let path = entry?.path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let text = fs::read_to_string(&path)?;
        match serde_json::from_str::<ResultRecord>(&text) {
            Ok(r) => out.push(r),
            Err(e) => eprintln!(
                "warning: skipping unreadable result {}: {e}",
                path.display()
            ),
        }
    }
    out.sort_by_key(|r| r.finished_at);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grader::Status;
    use tempfile::TempDir;

    fn ctx(t: &TempDir) -> Ctx {
        Ctx {
            home: t.path().to_path_buf(),
            exercises_dir: t.path().join("ex"),
        }
    }

    #[test]
    fn session_roundtrip_and_clear() {
        let t = TempDir::new().unwrap();
        let c = ctx(&t);
        assert!(load(&c).unwrap().is_none());
        let s = Session {
            exercise_id: "ex".into(),
            namespace: "practice-ex".into(),
            exercise_dir: "/x".into(),
            started_at: Utc::now(),
            status: "active".into(),
        };
        save(&c, &s).unwrap();
        fs::create_dir_all(c.state_dir("ex")).unwrap();
        assert_eq!(load(&c).unwrap().unwrap().exercise_id, "ex");
        clear(&c).unwrap();
        assert!(load(&c).unwrap().is_none());
        assert!(!c.state_dir("ex").exists());
    }

    #[test]
    fn results_are_never_overwritten() {
        let t = TempDir::new().unwrap();
        let c = ctx(&t);
        let s = Session {
            exercise_id: "ex".into(),
            namespace: "practice-ex".into(),
            exercise_dir: "/x".into(),
            started_at: Utc::now(),
            status: "active".into(),
        };
        let report = Report {
            checks: vec![Check {
                name: "a".into(),
                status: Status::Pass,
                points: 1,
                max_points: 1,
                message: None,
            }],
            score: 1,
            max_score: 1,
        };
        let now = Utc::now();
        let a = save_result(&c, &s, &report, now).unwrap();
        let b = save_result(&c, &s, &report, now).unwrap();
        assert_ne!(a, b);
        assert_eq!(history(&c).unwrap().len(), 2);
    }
}
