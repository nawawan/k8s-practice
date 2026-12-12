use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// Kubernetes hands-on practice on a local kind cluster.
#[derive(Debug, Parser)]
#[command(name = "practice", version)]
pub struct Cli {
    /// Directory that contains exercise packages (searched recursively).
    #[arg(
        long,
        global = true,
        env = "PRACTICE_EXERCISES_DIR",
        value_name = "DIR"
    )]
    pub exercises_dir: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Manage the practice kind cluster.
    Cluster {
        #[command(subcommand)]
        action: ClusterAction,
    },
    /// List available exercises.
    List {
        #[arg(long)]
        category: Option<String>,
        #[arg(long)]
        difficulty: Option<String>,
    },
    /// Initialise an exercise and start the timer.
    Start { id: String },
    /// Show the question of the current (or the given) exercise.
    Show { id: Option<String> },
    /// Show the current exercise, namespace and elapsed time.
    Status,
    /// Grade the current exercise (can be run any number of times).
    Verify {
        /// Print the result as JSON.
        #[arg(long)]
        json: bool,
        /// Also print verify.sh's log output (stderr).
        #[arg(long, short)]
        verbose: bool,
    },
    /// Recreate the exercise namespace from scratch and restart the timer.
    Reset,
    /// Show the model answer and explanation of the current exercise.
    Solution,
    /// Grade, save the result, delete the namespace and end the session.
    Finish {
        /// End the session without grading or saving a result.
        #[arg(long)]
        discard: bool,
    },
    /// Show past results.
    History,
    /// Print the shell command that points kubectl at the practice cluster.
    Env,
}

#[derive(Debug, Subcommand)]
pub enum ClusterAction {
    /// Create the cluster (no-op if it already exists).
    Create,
    /// Show cluster health.
    Status,
    /// Delete the cluster.
    Delete,
    /// Delete and recreate the cluster.
    Reset,
}
