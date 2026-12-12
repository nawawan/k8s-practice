//! Namespace lifecycle and exercise initialisation (setup.yaml / setup.sh).

use crate::cluster::Kube;
use crate::exercise::{Exercise, SETUP_SH, SETUP_YAML};
use crate::process;
use crate::Ctx;
use anyhow::{bail, Context, Result};
use std::ffi::OsString;
use std::fs;
use std::process::Command;
use std::time::{Duration, Instant};

pub const NAMESPACE_PREFIX: &str = "practice-";
pub const MANAGED_BY_KEY: &str = "app.kubernetes.io/managed-by";
pub const MANAGED_BY_VALUE: &str = "k8s-practice";
pub const EXERCISE_KEY: &str = "practice.k8s.io/exercise";

const KUBECTL_TIMEOUT: Duration = Duration::from_secs(60);
const APPLY_TIMEOUT: Duration = Duration::from_secs(120);
const SETUP_TIMEOUT: Duration = Duration::from_secs(300);
const DELETE_TIMEOUT: Duration = Duration::from_secs(300);

pub fn namespace_for(id: &str) -> String {
    format!("{NAMESPACE_PREFIX}{id}")
}

/// Name-based part of the deletion guard (the label is checked against the cluster).
pub fn check_namespace_name(ns: &str) -> Result<()> {
    let id = ns.strip_prefix(NAMESPACE_PREFIX).unwrap_or("");
    if id.is_empty() || crate::exercise::validate_id(id).is_err() {
        bail!("refusing to touch namespace '{ns}': not a practice namespace");
    }
    Ok(())
}

/// Environment passed to setup.sh and verify.sh (the runtime contract).
pub fn script_env(ctx: &Ctx, ex: &Exercise, ns: &str) -> Vec<(&'static str, OsString)> {
    vec![
        ("KUBECONFIG", ctx.kubeconfig().into_os_string()),
        ("PRACTICE_NAMESPACE", ns.into()),
        ("PRACTICE_EXERCISE_ID", ex.id.clone().into()),
        ("PRACTICE_EXERCISE_DIR", ex.dir.clone().into_os_string()),
        ("PRACTICE_STATE_DIR", ctx.state_dir(&ex.id).into_os_string()),
        ("PRACTICE_GRADING_LIB", ctx.grading_lib().into_os_string()),
    ]
}

/// Run a script of the package as `bash <script>` in the package directory.
pub fn run_script(
    ctx: &Ctx,
    ex: &Exercise,
    ns: &str,
    script: &str,
    timeout: Duration,
) -> Result<process::Output> {
    let mut cmd = Command::new("bash");
    cmd.arg(script).current_dir(&ex.dir);
    for (k, v) in script_env(ctx, ex, ns) {
        cmd.env(k, v);
    }
    process::run(&mut cmd, None, timeout)
}

fn namespace_exists(kube: &Kube, ns: &str) -> Result<bool> {
    let out = kube.run(
        &["get", "namespace", ns, "--ignore-not-found", "-o", "name"],
        KUBECTL_TIMEOUT,
    )?;
    if !out.success() {
        bail!("checking namespace {ns} failed: {}", out.stderr.trim());
    }
    Ok(!out.stdout.trim().is_empty())
}

/// Delete a practice namespace and wait until it is gone. Refuses anything
/// that does not match both the naming rule and the management label.
pub fn delete_namespace(kube: &Kube, ns: &str) -> Result<()> {
    check_namespace_name(ns)?;
    if !namespace_exists(kube, ns)? {
        return Ok(());
    }
    let label = kube.run_ok(
        &[
            "get",
            "namespace",
            ns,
            "-o",
            "jsonpath={.metadata.labels.app\\.kubernetes\\.io/managed-by}",
        ],
        KUBECTL_TIMEOUT,
    )?;
    if label.trim() != MANAGED_BY_VALUE {
        bail!("refusing to delete namespace '{ns}': it lacks the label {MANAGED_BY_KEY}={MANAGED_BY_VALUE}");
    }
    println!("Deleting namespace {ns}...");
    kube.run_ok(
        &["delete", "namespace", ns, "--wait=true", "--timeout=280s"],
        DELETE_TIMEOUT,
    )?;
    let deadline = Instant::now() + DELETE_TIMEOUT;
    while namespace_exists(kube, ns)? {
        if Instant::now() > deadline {
            bail!("namespace {ns} was not deleted in time");
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Ok(())
}

fn create_namespace(kube: &Kube, ns: &str, id: &str) -> Result<()> {
    let manifest = format!(
        "apiVersion: v1\nkind: Namespace\nmetadata:\n  name: {ns}\n  labels:\n    {MANAGED_BY_KEY}: {MANAGED_BY_VALUE}\n    {EXERCISE_KEY}: {id}\n"
    );
    let out = kube.run_stdin(&["create", "-f", "-"], manifest.as_bytes(), KUBECTL_TIMEOUT)?;
    if !out.success() {
        bail!("creating namespace {ns} failed: {}", out.stderr.trim());
    }
    Ok(())
}

/// Build the initial state: fresh namespace, setup.yaml, setup.sh.
/// On failure the namespace is removed again and an error is returned.
pub fn prepare(ctx: &Ctx, kube: &Kube, ex: &Exercise) -> Result<()> {
    let ns = namespace_for(&ex.id);
    check_namespace_name(&ns)?;
    if namespace_exists(kube, &ns)? {
        // Left over from an interrupted run; delete_namespace checks the label.
        delete_namespace(kube, &ns).context("a namespace with the same name already exists")?;
    }
    let state = ctx.state_dir(&ex.id);
    if state.exists() {
        fs::remove_dir_all(&state)?;
    }
    fs::create_dir_all(&state)?;

    create_namespace(kube, &ns, &ex.id)?;
    // Scripts (and the user) get a kubeconfig whose default namespace is the exercise's.
    kube.set_namespace(&ns)?;
    if let Err(e) = run_setup(ctx, kube, ex, &ns) {
        eprintln!("Setup failed; cleaning up.");
        if let Err(cleanup) =
            delete_namespace(kube, &ns).and_then(|_| kube.set_namespace("default"))
        {
            eprintln!("warning: cleanup failed: {cleanup:#}");
        }
        return Err(e.context(format!("initialising exercise {} failed", ex.id)));
    }
    Ok(())
}

fn run_setup(ctx: &Ctx, kube: &Kube, ex: &Exercise, ns: &str) -> Result<()> {
    if let Some(yaml) = ex.file(SETUP_YAML) {
        println!("Applying {SETUP_YAML}...");
        let path = yaml.to_string_lossy().into_owned();
        kube.run_ok(&["apply", "-n", ns, "-f", &path], APPLY_TIMEOUT)?;
    }
    if ex.file(SETUP_SH).is_some() {
        println!("Running {SETUP_SH}...");
        let out = run_script(ctx, ex, ns, SETUP_SH, SETUP_TIMEOUT)?;
        if !out.success() {
            bail!(
                "{SETUP_SH} failed ({})\n--- stdout ---\n{}\n--- stderr ---\n{}",
                out.failure_summary(),
                tail(&out.stdout, 40),
                tail(&out.stderr, 40)
            );
        }
    }
    Ok(())
}

pub fn tail(s: &str, lines: usize) -> String {
    let v: Vec<&str> = s.lines().collect();
    v[v.len().saturating_sub(lines)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namespace_guard_accepts_only_practice_namespaces() {
        assert!(check_namespace_name("practice-ckad-001").is_ok());
        for bad in [
            "default",
            "kube-system",
            "practice-",
            "practice",
            "prod-practice-x",
            "practice-Bad",
            "practice--x",
        ] {
            assert!(
                check_namespace_name(bad).is_err(),
                "{bad} should be rejected"
            );
        }
    }

    #[test]
    fn tail_keeps_last_lines() {
        assert_eq!(tail("a\nb\nc\n", 2), "b\nc");
        assert_eq!(tail("a", 5), "a");
    }
}
