mod cli;
mod cluster;
mod exercise;
mod grader;
mod process;
mod runner;
mod session;

use anyhow::{bail, Context, Result};
use chrono::Utc;
use clap::Parser;
use cli::{Cli, ClusterAction, Command};
use exercise::{Exercise, SOLUTION};
use grader::Outcome;
use session::Session;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Optional helper library for verify.sh authors, exposed as $PRACTICE_GRADING_LIB.
const GRADING_LIB: &str = include_str!("../lib/grading.sh");

/// Exit code when grading itself is broken (as opposed to a wrong answer).
const EXIT_GRADING_ERROR: u8 = 3;

/// Locations used by the CLI.
pub struct Ctx {
    /// Runtime directory: kubeconfig, session, results, state.
    pub home: PathBuf,
    pub exercises_dir: PathBuf,
}

impl Ctx {
    fn from_cli(cli: &Cli) -> Result<Ctx> {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"));
        let home = match std::env::var_os("PRACTICE_HOME") {
            Some(h) => PathBuf::from(h),
            None => repo.join(".practice"),
        };
        let exercises_dir = cli
            .exercises_dir
            .clone()
            .unwrap_or_else(|| repo.join("exercises"));
        let home = absolute(&home)?;
        let exercises_dir = absolute(&exercises_dir)?;
        Ok(Ctx {
            home,
            exercises_dir,
        })
    }
    pub fn kubeconfig(&self) -> PathBuf {
        self.home.join("kubeconfig")
    }
    pub fn session_file(&self) -> PathBuf {
        self.home.join("session.json")
    }
    pub fn results_dir(&self) -> PathBuf {
        self.home.join("results")
    }
    pub fn state_dir(&self, id: &str) -> PathBuf {
        self.home.join("state").join(id)
    }
    pub fn grading_lib(&self) -> PathBuf {
        self.home.join("lib").join("grading.sh")
    }
}

fn absolute(p: &Path) -> Result<PathBuf> {
    Ok(if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir()?.join(p)
    })
}

fn install_grading_lib(ctx: &Ctx) -> Result<()> {
    let path = ctx.grading_lib();
    if fs::read_to_string(&path).ok().as_deref() != Some(GRADING_LIB) {
        session::write_atomic(&path, GRADING_LIB.as_bytes())?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode> {
    let ctx = Ctx::from_cli(&cli)?;
    match cli.command {
        Command::Cluster { action } => match action {
            ClusterAction::Create => cluster::create(&ctx)?,
            ClusterAction::Status => cluster::status(&ctx)?,
            ClusterAction::Delete => cluster::delete(&ctx)?,
            ClusterAction::Reset => {
                cluster::delete(&ctx)?;
                cluster::create(&ctx)?;
            }
        },
        Command::List {
            category,
            difficulty,
        } => list(&ctx, category, difficulty)?,
        Command::Start { id } => start(&ctx, &id)?,
        Command::Show { id } => show(&ctx, id)?,
        Command::Status => status(&ctx)?,
        Command::Verify { json, verbose } => return verify(&ctx, json, verbose),
        Command::Reset => reset(&ctx)?,
        Command::Solution => solution(&ctx)?,
        Command::Finish { discard } => return finish(&ctx, discard),
        Command::History => history(&ctx)?,
        Command::Env => println!("export KUBECONFIG={}", ctx.kubeconfig().display()),
    }
    Ok(ExitCode::SUCCESS)
}

fn session_exercise(s: &Session) -> Result<Exercise> {
    Exercise::load(&s.exercise_dir).with_context(|| {
        format!(
            "cannot load the exercise of the current session ({})",
            s.exercise_dir.display()
        )
    })
}

fn list(ctx: &Ctx, category: Option<String>, difficulty: Option<String>) -> Result<()> {
    let all = exercise::discover(&ctx.exercises_dir)?;
    let rows: Vec<_> = all
        .iter()
        .filter(|e| {
            category
                .as_ref()
                .is_none_or(|c| e.meta.category.as_ref() == Some(c))
        })
        .filter(|e| {
            difficulty
                .as_ref()
                .is_none_or(|d| e.meta.difficulty.as_ref() == Some(d))
        })
        .collect();
    let idw = rows.iter().map(|e| e.id.len()).max().unwrap_or(2).max(2);
    println!("{:<idw$}  {:<10}  {:>4}  TITLE", "ID", "DIFFICULTY", "TIME");
    for e in rows {
        let time = e
            .meta
            .estimated_minutes
            .map(|m| format!("{m}m"))
            .unwrap_or_else(|| "-".into());
        println!(
            "{:<idw$}  {:<10}  {:>4}  {}",
            e.id,
            e.meta.difficulty.as_deref().unwrap_or("-"),
            time,
            e.title()
        );
    }
    Ok(())
}

fn print_question(ex: &Exercise, ns: &str) {
    println!("==================================================================");
    println!("{}  {}", ex.id, ex.title());
    let mut info = vec![format!("Namespace: {ns}")];
    if let Some(d) = &ex.meta.difficulty {
        info.push(format!("Difficulty: {d}"));
    }
    if let Some(m) = ex.meta.estimated_minutes {
        info.push(format!("Time: {m}m"));
    }
    println!("{}", info.join("   "));
    println!("==================================================================\n");
    println!("{}", ex.question.trim_end());
}

fn start(ctx: &Ctx, id: &str) -> Result<()> {
    if let Some(s) = session::load(ctx)? {
        bail!(
            "exercise '{}' is in progress; run `practice finish` (or `practice finish --discard`) first",
            s.exercise_id
        );
    }
    let ex = exercise::find(&ctx.exercises_dir, id)?;
    let kube = cluster::guard_reachable(ctx)?;
    install_grading_lib(ctx)?;
    let ns = runner::namespace_for(&ex.id);
    println!("Preparing {} in namespace {ns}...", ex.id);
    runner::prepare(ctx, &kube, &ex)?;
    // The timer starts only after initialisation has finished.
    let s = Session {
        exercise_id: ex.id.clone(),
        namespace: ns.clone(),
        exercise_dir: ex.dir.clone(),
        started_at: Utc::now(),
        status: "active".into(),
    };
    session::save(ctx, &s)?;
    println!();
    print_question(&ex, &ns);
    println!("\n------------------------------------------------------------------");
    println!(
        "Timer started. Use: export KUBECONFIG={}",
        ctx.kubeconfig().display()
    );
    println!("Commands: practice verify | show | status | reset | solution | finish");
    Ok(())
}

fn show(ctx: &Ctx, id: Option<String>) -> Result<()> {
    let ex = match id {
        Some(id) => exercise::find(&ctx.exercises_dir, &id)?,
        None => session_exercise(&session::require(ctx)?)?,
    };
    print_question(&ex, &runner::namespace_for(&ex.id));
    Ok(())
}

fn status(ctx: &Ctx) -> Result<()> {
    match session::load(ctx)? {
        None => println!("No active exercise."),
        Some(s) => {
            let title = session_exercise(&s)
                .map(|e| e.title().to_string())
                .unwrap_or_default();
            println!("Exercise:   {} {title}", s.exercise_id);
            println!("Namespace:  {}", s.namespace);
            println!("Started:    {}", s.started_at.to_rfc3339());
            println!("Elapsed:    {}", grader::format_elapsed(s.elapsed_secs()));
            println!("Kubeconfig: {}", ctx.kubeconfig().display());
        }
    }
    Ok(())
}

/// Grade the current session; prints the outcome. Returns the report if usable.
fn grade(ctx: &Ctx, s: &Session, json: bool, verbose: bool) -> Result<Option<grader::Report>> {
    let ex = session_exercise(s)?;
    cluster::guard_reachable(ctx)?;
    install_grading_lib(ctx)?;
    if !json {
        println!("Grading {}...\n", s.exercise_id);
    }
    let (outcome, stderr) = grader::run(ctx, &ex, &s.namespace)?;
    if verbose && !stderr.trim().is_empty() {
        eprintln!(
            "--- verify.sh log ---\n{}\n---------------------",
            stderr.trim_end()
        );
    }
    match outcome {
        Outcome::Broken(reason) => {
            if json {
                let v =
                    serde_json::json!({ "exercise_id": s.exercise_id, "grading_error": reason });
                println!("{v}");
            } else {
                println!("GRADING ERROR: {reason}");
                println!("This is a problem with the grader, not a judgement of your answer.");
                if !verbose && !stderr.trim().is_empty() {
                    println!(
                        "--- verify.sh log (last lines) ---\n{}",
                        runner::tail(&stderr, 20)
                    );
                }
            }
            Ok(None)
        }
        Outcome::Graded(report) => {
            if json {
                let v = serde_json::json!({
                    "exercise_id": s.exercise_id,
                    "score": report.score,
                    "max_score": report.max_score,
                    "has_error": report.has_error(),
                    "elapsed_seconds": s.elapsed_secs(),
                    "checks": report.checks,
                });
                println!("{v}");
            } else {
                grader::print_report(&s.exercise_id, &report, s.elapsed_secs());
            }
            Ok(Some(report))
        }
    }
}

fn verify(ctx: &Ctx, json: bool, verbose: bool) -> Result<ExitCode> {
    let s = session::require(ctx)?;
    match grade(ctx, &s, json, verbose)? {
        Some(r) if !r.has_error() => Ok(ExitCode::SUCCESS),
        _ => Ok(ExitCode::from(EXIT_GRADING_ERROR)),
    }
}

fn reset(ctx: &Ctx) -> Result<()> {
    let mut s = session::require(ctx)?;
    let ex = session_exercise(&s)?;
    let kube = cluster::guard_reachable(ctx)?;
    install_grading_lib(ctx)?;
    runner::delete_namespace(&kube, &s.namespace)?;
    if let Err(e) = runner::prepare(ctx, &kube, &ex) {
        // The namespace is gone, so the session cannot continue.
        session::clear(ctx)?;
        return Err(e.context("reset failed; the session was ended"));
    }
    s.started_at = Utc::now();
    session::save(ctx, &s)?;
    println!("Exercise {} was reset; the timer restarted.", s.exercise_id);
    Ok(())
}

fn solution(ctx: &Ctx) -> Result<()> {
    let s = session::require(ctx)?;
    let ex = session_exercise(&s)?;
    match ex.file(SOLUTION) {
        Some(p) => print!("{}", fs::read_to_string(p)?),
        None => println!("This exercise has no {SOLUTION}."),
    }
    Ok(())
}

fn finish(ctx: &Ctx, discard: bool) -> Result<ExitCode> {
    let s = session::require(ctx)?;
    let kube = cluster::guard_reachable(ctx)?;
    if !discard {
        let finished_at = Utc::now();
        match grade(ctx, &s, false, false)? {
            Some(r) if !r.has_error() => {
                let path = session::save_result(ctx, &s, &r, finished_at)?;
                println!("\nResult saved to {}", path.display());
            }
            _ => {
                println!("\nThe result was NOT saved because grading did not complete cleanly.");
                println!("Fix the problem and run `practice finish` again, or `practice finish --discard`.");
                return Ok(ExitCode::from(EXIT_GRADING_ERROR));
            }
        }
    }
    runner::delete_namespace(&kube, &s.namespace)?;
    kube.set_namespace("default")?;
    session::clear(ctx)?;
    println!("Session {} ended.", s.exercise_id);
    Ok(ExitCode::SUCCESS)
}

fn history(ctx: &Ctx) -> Result<()> {
    let records = session::history(ctx)?;
    if records.is_empty() {
        println!("No results yet.");
        return Ok(());
    }
    let idw = records
        .iter()
        .map(|r| r.exercise_id.len())
        .max()
        .unwrap_or(2)
        .max(2);
    println!(
        "{:<20}  {:<idw$}  {:>9}  {:>8}",
        "FINISHED (UTC)", "ID", "SCORE", "TIME"
    );
    for r in records {
        let pct = if r.max_score > 0 {
            r.score * 100 / r.max_score
        } else {
            0
        };
        println!(
            "{:<20}  {:<idw$}  {:>9}  {:>8}",
            r.finished_at.format("%Y-%m-%d %H:%M:%S"),
            r.exercise_id,
            format!("{}/{} {pct:>3}%", r.score, r.max_score),
            grader::format_elapsed(r.elapsed_seconds)
        );
    }
    Ok(())
}
