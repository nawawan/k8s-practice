//! Runs verify.sh, validates its JSON result and aggregates the score.
//! The grader knows nothing about Kubernetes resources; checks come from the package.

use crate::exercise::{Exercise, VERIFY};
use crate::runner;
use crate::Ctx;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::io::IsTerminal;
use std::time::Duration;

pub const VERIFY_TIMEOUT: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pass,
    Fail,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Check {
    pub name: String,
    pub status: Status,
    pub points: u32,
    pub max_points: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawReport {
    checks: Vec<Check>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub checks: Vec<Check>,
    pub score: u32,
    pub max_score: u32,
}

impl Report {
    pub fn has_error(&self) -> bool {
        self.checks.iter().any(|c| c.status == Status::Error)
    }
}

/// Result of running verify.sh.
pub enum Outcome {
    /// verify.sh worked and produced a valid result (which may contain `error` checks).
    Graded(Report),
    /// verify.sh itself failed: non-zero exit, timeout or invalid output.
    Broken(String),
}

/// Parse and validate verify.sh stdout.
pub fn parse_report(stdout: &str) -> std::result::Result<Report, String> {
    let raw: RawReport = serde_json::from_str(stdout.trim())
        .map_err(|e| format!("verify.sh printed invalid JSON: {e}"))?;
    if raw.checks.is_empty() {
        return Err("verify.sh reported no checks".into());
    }
    for (i, c) in raw.checks.iter().enumerate() {
        let what = format!("check #{} ('{}')", i + 1, c.name);
        if c.name.trim().is_empty() {
            return Err(format!("check #{} has an empty name", i + 1));
        }
        if c.max_points == 0 {
            return Err(format!("{what}: max_points must be at least 1"));
        }
        if c.points > c.max_points {
            return Err(format!(
                "{what}: points {} exceed max_points {}",
                c.points, c.max_points
            ));
        }
        match c.status {
            Status::Pass if c.points != c.max_points => {
                return Err(format!("{what}: a passing check must award max_points"))
            }
            Status::Fail if c.points == c.max_points => {
                return Err(format!("{what}: a failing check cannot award max_points"))
            }
            Status::Error if c.points != 0 => {
                return Err(format!("{what}: an error check must award 0 points"))
            }
            _ => {}
        }
    }
    let score = raw.checks.iter().map(|c| c.points).sum();
    let max_score = raw.checks.iter().map(|c| c.max_points).sum();
    Ok(Report {
        checks: raw.checks,
        score,
        max_score,
    })
}

/// Run verify.sh. The returned string is verify.sh's stderr (log output).
pub fn run(ctx: &Ctx, ex: &Exercise, ns: &str) -> Result<(Outcome, String)> {
    let out = runner::run_script(ctx, ex, ns, VERIFY, VERIFY_TIMEOUT)?;
    if !out.success() {
        return Ok((
            Outcome::Broken(format!("verify.sh failed ({})", out.failure_summary())),
            out.stderr,
        ));
    }
    let outcome = match parse_report(&out.stdout) {
        Ok(r) => Outcome::Graded(r),
        Err(e) => Outcome::Broken(e),
    };
    Ok((outcome, out.stderr))
}

pub fn format_elapsed(secs: i64) -> String {
    let secs = secs.max(0);
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn print_report(exercise_id: &str, report: &Report, elapsed_secs: i64) {
    let color = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    let paint = |code: &str, s: &str| {
        if color {
            format!("\x1b[{code}m{s}\x1b[0m")
        } else {
            s.to_string()
        }
    };
    let width = report
        .checks
        .iter()
        .map(|c| c.name.chars().count())
        .max()
        .unwrap_or(0)
        .max(20);
    println!("Exercise: {exercise_id}\n");
    for c in &report.checks {
        let tag = match c.status {
            Status::Pass => paint("32", "[PASS] "),
            Status::Fail => paint("31", "[FAIL] "),
            Status::Error => paint("33", "[ERROR]"),
        };
        println!("{tag} {:<width$}  {}/{}", c.name, c.points, c.max_points);
        if let Some(m) = c.message.as_deref().filter(|m| !m.is_empty()) {
            println!("        {m}");
        }
    }
    let pct = if report.max_score > 0 {
        report.score * 100 / report.max_score
    } else {
        0
    };
    println!("\nScore: {}/{} ({pct}%)", report.score, report.max_score);
    println!("Elapsed: {}", format_elapsed(elapsed_secs));
    if report.has_error() {
        println!("{}", paint("33", "\nSome checks ended in ERROR (grading problem, not necessarily your answer). This result is not final."));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(name: &str, status: &str, p: u32, m: u32) -> String {
        format!(r#"{{"name":"{name}","status":"{status}","points":{p},"max_points":{m}}}"#)
    }

    #[test]
    fn aggregates_partial_scores() {
        let json = format!(
            r#"{{"checks":[{},{},{}]}}"#,
            check("a", "pass", 2, 2),
            check("b", "fail", 0, 3),
            check("c", "fail", 1, 5)
        );
        let r = parse_report(&json).unwrap();
        assert_eq!((r.score, r.max_score), (3, 10));
        assert!(!r.has_error());
    }

    #[test]
    fn error_checks_are_flagged() {
        let json = format!(
            r#"{{"checks":[{},{}]}}"#,
            check("a", "pass", 2, 2),
            check("b", "error", 0, 3)
        );
        let r = parse_report(&json).unwrap();
        assert!(r.has_error());
        assert_eq!((r.score, r.max_score), (2, 5));
    }

    #[test]
    fn message_is_optional_and_extra_fields_ignored() {
        let r = parse_report(r#"{"checks":[{"name":"a","status":"fail","points":0,"max_points":1,"message":"hint","x":1}]}"#).unwrap();
        assert_eq!(r.checks[0].message.as_deref(), Some("hint"));
    }

    #[test]
    fn rejects_invalid_results() {
        let bad = [
            "".to_string(),
            "not json".to_string(),
            r#"{"checks":[]}"#.to_string(),
            r#"{"nochecks":1}"#.to_string(),
            format!(r#"{{"checks":[{}]}}"#, check("a", "maybe", 0, 1)),
            format!(r#"{{"checks":[{}]}}"#, check("a", "fail", 5, 3)),
            format!(r#"{{"checks":[{}]}}"#, check("a", "pass", 1, 3)),
            format!(r#"{{"checks":[{}]}}"#, check("a", "fail", 3, 3)),
            format!(r#"{{"checks":[{}]}}"#, check("a", "error", 1, 3)),
            format!(r#"{{"checks":[{}]}}"#, check("", "pass", 1, 1)),
            format!(r#"{{"checks":[{}]}}"#, check("a", "pass", 0, 0)),
            r#"{"checks":[{"name":"a","status":"pass","points":-1,"max_points":1}]}"#.to_string(),
        ];
        for b in bad {
            assert!(parse_report(&b).is_err(), "should reject: {b}");
        }
    }

    #[test]
    fn formats_elapsed() {
        assert_eq!(format_elapsed(272), "04:32");
        assert_eq!(format_elapsed(3725), "1:02:05");
        assert_eq!(format_elapsed(-5), "00:00");
    }
}
