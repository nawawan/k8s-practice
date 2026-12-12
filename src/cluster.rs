//! Lifecycle of the practice kind cluster and guarded kubectl access.

use crate::process::{self, Output};
use crate::Ctx;
use anyhow::{bail, Context, Result};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub const CLUSTER_NAME: &str = "k8s-practice";
pub const CONTEXT_NAME: &str = "kind-k8s-practice";
/// Pinned node image for kind v0.33.0 (digest from the kind release notes).
pub const NODE_IMAGE: &str =
    "kindest/node:v1.36.4@sha256:099e049362a1526b2db71494e1947aae99bd16290d7c895f2b7ea312e3cbfaed";
pub const CALICO_VERSION: &str = "v3.33.1";
const CALICO_URL: &str =
    "https://raw.githubusercontent.com/projectcalico/calico/v3.33.1/manifests/calico.yaml";
const CALICO_SHA256: &str = "3368e62807b949438842e31f46c9b6df741731b4c755d0a622dd062b2cb20495";
const KIND_CONFIG: &str = include_str!("../cluster/kind.yaml");

const SHORT: Duration = Duration::from_secs(30);
const LONG: Duration = Duration::from_secs(330);

/// kubectl bound to the practice kubeconfig. Never uses the user's default config.
pub struct Kube {
    pub kubeconfig: PathBuf,
}

impl Kube {
    pub fn command(&self) -> Command {
        let mut c = Command::new("kubectl");
        c.env("KUBECONFIG", &self.kubeconfig)
            .arg("--kubeconfig")
            .arg(&self.kubeconfig);
        c
    }

    pub fn run(&self, args: &[&str], timeout: Duration) -> Result<Output> {
        process::run(self.command().args(args), None, timeout)
    }

    pub fn run_stdin(&self, args: &[&str], stdin: &[u8], timeout: Duration) -> Result<Output> {
        process::run(self.command().args(args), Some(stdin), timeout)
    }

    /// Run and fail with kubectl's stderr if it did not succeed.
    pub fn run_ok(&self, args: &[&str], timeout: Duration) -> Result<String> {
        let out = self.run(args, timeout)?;
        if !out.success() {
            bail!(
                "kubectl {} failed ({}): {}",
                args.join(" "),
                out.failure_summary(),
                out.stderr.trim()
            );
        }
        Ok(out.stdout)
    }

    pub fn set_namespace(&self, ns: &str) -> Result<()> {
        let arg = format!("--namespace={ns}");
        self.run_ok(&["config", "set-context", CONTEXT_NAME, &arg], SHORT)?;
        Ok(())
    }
}

/// Validate that a kubeconfig points at the local practice cluster only.
pub fn check_kubeconfig_target(context: &str, server: &str) -> Result<()> {
    if context != CONTEXT_NAME {
        bail!("refusing to operate: kubeconfig context is '{context}', expected '{CONTEXT_NAME}'");
    }
    let host = server
        .strip_prefix("https://")
        .and_then(|s| s.split(':').next())
        .unwrap_or("");
    if host != "127.0.0.1" && host != "localhost" {
        bail!("refusing to operate: API server '{server}' is not a local kind cluster");
    }
    Ok(())
}

/// Return a `Kube` after verifying the dedicated kubeconfig targets the practice cluster.
pub fn guard(ctx: &Ctx) -> Result<Kube> {
    let kubeconfig = ctx.kubeconfig();
    if !kubeconfig.is_file() {
        bail!(
            "practice kubeconfig not found at {}; run `practice cluster create` first",
            kubeconfig.display()
        );
    }
    let kube = Kube { kubeconfig };
    let context = kube.run_ok(&["config", "current-context"], SHORT)?;
    let server = kube.run_ok(
        &[
            "config",
            "view",
            "--minify",
            "-o",
            "jsonpath={.clusters[0].cluster.server}",
        ],
        SHORT,
    )?;
    check_kubeconfig_target(context.trim(), server.trim())?;
    Ok(kube)
}

/// `guard` plus a check that the API server answers.
pub fn guard_reachable(ctx: &Ctx) -> Result<Kube> {
    let kube = guard(ctx)?;
    let out = kube.run(&["get", "--raw=/readyz", "--request-timeout=10s"], SHORT)?;
    if !out.success() {
        bail!(
            "practice cluster is not reachable ({}). Is Docker running? Try `practice cluster status`.\n{}",
            out.failure_summary(),
            out.stderr.trim()
        );
    }
    Ok(kube)
}

fn kind_cluster_exists() -> Result<bool> {
    let out = process::run(Command::new("kind").args(["get", "clusters"]), None, SHORT)?;
    if !out.success() {
        bail!("`kind get clusters` failed: {}", out.stderr.trim());
    }
    Ok(out.stdout.lines().any(|l| l.trim() == CLUSTER_NAME))
}

fn ensure_docker() -> Result<()> {
    let out = process::run(Command::new("docker").arg("info"), None, SHORT)?;
    if !out.success() {
        bail!(
            "Docker is not available ({}). Start Docker and retry.",
            out.failure_summary()
        );
    }
    Ok(())
}

fn write_private(path: &Path, data: &[u8]) -> Result<()> {
    fs::write(path, data).with_context(|| format!("writing {}", path.display()))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(())
}

fn export_kubeconfig(ctx: &Ctx) -> Result<()> {
    let out = process::run(
        Command::new("kind").args(["get", "kubeconfig", "--name", CLUSTER_NAME]),
        None,
        SHORT,
    )?;
    if !out.success() {
        bail!("`kind get kubeconfig` failed: {}", out.stderr.trim());
    }
    write_private(&ctx.kubeconfig(), out.stdout.as_bytes())
}

fn sha256_of(path: &Path) -> Result<String> {
    // macOS ships shasum, most Linux distributions ship sha256sum.
    let attempts: [(&str, &[&str]); 2] = [("shasum", &["-a", "256"]), ("sha256sum", &[])];
    for (prog, args) in attempts {
        let mut c = Command::new(prog);
        c.args(args).arg(path);
        if let Ok(out) = process::run(&mut c, None, SHORT) {
            if out.success() {
                if let Some(h) = out.stdout.split_whitespace().next() {
                    return Ok(h.to_string());
                }
            }
        }
    }
    bail!("neither shasum nor sha256sum is available")
}

fn calico_manifest(ctx: &Ctx) -> Result<PathBuf> {
    let dir = ctx.home.join("cache");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("calico-{CALICO_VERSION}.yaml"));
    if path.is_file() && sha256_of(&path)? == CALICO_SHA256 {
        return Ok(path);
    }
    println!("Downloading Calico {CALICO_VERSION} manifest...");
    let tmp = dir.join("calico.yaml.download");
    let out = process::run(
        Command::new("curl")
            .args(["-fsSL", "--retry", "3", "-o"])
            .arg(&tmp)
            .arg(CALICO_URL),
        None,
        Duration::from_secs(180),
    )?;
    if !out.success() {
        bail!("downloading Calico manifest failed: {}", out.stderr.trim());
    }
    let got = sha256_of(&tmp)?;
    if got != CALICO_SHA256 {
        let _ = fs::remove_file(&tmp);
        bail!("Calico manifest checksum mismatch: expected {CALICO_SHA256}, got {got}");
    }
    fs::rename(&tmp, &path)?;
    Ok(path)
}

fn wait_step(kube: &Kube, label: &str, args: &[&str]) -> Result<()> {
    println!("Waiting for {label}...");
    kube.run_ok(args, LONG)
        .with_context(|| format!("waiting for {label}"))?;
    Ok(())
}

pub fn create(ctx: &Ctx) -> Result<()> {
    ensure_docker()?;
    fs::create_dir_all(&ctx.home)?;
    if kind_cluster_exists()? {
        println!("Cluster '{CLUSTER_NAME}' already exists; not recreating it.");
        if !ctx.kubeconfig().is_file() {
            export_kubeconfig(ctx)?;
            println!("Regenerated {}", ctx.kubeconfig().display());
        }
        guard_reachable(ctx)?;
        print_env_hint(ctx);
        return Ok(());
    }

    // Download first so a network problem does not leave a half-built cluster.
    let calico = calico_manifest(ctx)?;

    let config = ctx.home.join("kind.yaml");
    fs::write(&config, KIND_CONFIG)?;
    // An empty file gives kind a dedicated kubeconfig; ~/.kube/config is never touched.
    if !ctx.kubeconfig().is_file() {
        write_private(&ctx.kubeconfig(), b"")?;
    }
    println!("Creating kind cluster '{CLUSTER_NAME}' ({NODE_IMAGE})...");
    process::run_streaming(
        Command::new("kind")
            .args([
                "create",
                "cluster",
                "--name",
                CLUSTER_NAME,
                "--image",
                NODE_IMAGE,
                "--config",
            ])
            .arg(&config)
            .arg("--kubeconfig")
            .arg(ctx.kubeconfig()),
    )?;
    fs::set_permissions(ctx.kubeconfig(), fs::Permissions::from_mode(0o600))?;

    let kube = guard_reachable(ctx)?;
    println!("Installing Calico {CALICO_VERSION}...");
    let path = calico.to_string_lossy().into_owned();
    // Server-side apply: the Calico CRDs are too large for client-side apply annotations.
    kube.run_ok(
        &["apply", "--server-side", "--force-conflicts", "-f", &path],
        LONG,
    )?;

    wait_step(
        &kube,
        "calico-node",
        &[
            "-n",
            "kube-system",
            "rollout",
            "status",
            "daemonset/calico-node",
            "--timeout=300s",
        ],
    )?;
    wait_step(
        &kube,
        "calico-kube-controllers",
        &[
            "-n",
            "kube-system",
            "rollout",
            "status",
            "deployment/calico-kube-controllers",
            "--timeout=300s",
        ],
    )?;
    wait_step(
        &kube,
        "nodes",
        &[
            "wait",
            "--for=condition=Ready",
            "nodes",
            "--all",
            "--timeout=300s",
        ],
    )?;
    wait_step(
        &kube,
        "CoreDNS",
        &[
            "-n",
            "kube-system",
            "rollout",
            "status",
            "deployment/coredns",
            "--timeout=300s",
        ],
    )?;
    println!("Cluster '{CLUSTER_NAME}' is ready.");
    print_env_hint(ctx);
    Ok(())
}

pub fn status(ctx: &Ctx) -> Result<()> {
    let exists = kind_cluster_exists()?;
    println!(
        "Cluster:    {CLUSTER_NAME} ({})",
        if exists { "exists" } else { "not found" }
    );
    println!("Kubeconfig: {}", ctx.kubeconfig().display());
    if !exists {
        println!("Run `practice cluster create` to create it.");
        return Ok(());
    }
    let kube = guard_reachable(ctx)?;
    print!("{}", kube.run_ok(&["get", "nodes", "-o", "wide"], SHORT)?);
    println!();
    print!(
        "{}",
        kube.run_ok(
            &[
                "-n",
                "kube-system",
                "get",
                "pods",
                "-l",
                "k8s-app in (calico-node,calico-kube-controllers,kube-dns)"
            ],
            SHORT
        )?
    );
    println!();
    print_env_hint(ctx);
    Ok(())
}

pub fn delete(ctx: &Ctx) -> Result<()> {
    ensure_docker()?;
    if kind_cluster_exists()? {
        println!("Deleting kind cluster '{CLUSTER_NAME}'...");
        let mut cmd = Command::new("kind");
        cmd.args(["delete", "cluster", "--name", CLUSTER_NAME]);
        // Make kind edit only the dedicated kubeconfig (it would default to ~/.kube/config).
        cmd.arg("--kubeconfig").arg(ctx.kubeconfig());
        process::run_streaming(&mut cmd)?;
    } else {
        println!("Cluster '{CLUSTER_NAME}' does not exist.");
    }
    if ctx.kubeconfig().exists() {
        fs::remove_file(ctx.kubeconfig())?;
    }
    // Any active session lived in the deleted cluster.
    crate::session::clear(ctx)?;
    Ok(())
}

pub fn print_env_hint(ctx: &Ctx) {
    println!("\nUse the practice cluster from your shell with:");
    println!("  export KUBECONFIG={}", ctx.kubeconfig().display());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_local_kind_cluster() {
        assert!(check_kubeconfig_target(CONTEXT_NAME, "https://127.0.0.1:61234").is_ok());
        assert!(check_kubeconfig_target(CONTEXT_NAME, "https://localhost:6443").is_ok());
    }

    #[test]
    fn rejects_other_contexts_and_remote_servers() {
        assert!(check_kubeconfig_target("prod-cluster", "https://127.0.0.1:6443").is_err());
        assert!(check_kubeconfig_target(CONTEXT_NAME, "https://10.0.0.1:6443").is_err());
        assert!(check_kubeconfig_target(CONTEXT_NAME, "https://example.com:443").is_err());
        assert!(check_kubeconfig_target(CONTEXT_NAME, "").is_err());
    }
}
