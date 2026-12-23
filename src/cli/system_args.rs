use clap::{Args, Subcommand, ValueEnum};

#[derive(Args, Debug)]
pub(crate) struct CompletionsArgs {
    #[arg(value_enum)]
    pub(crate) shell: CompletionShell,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum CompletionShell {
    Bash,
    Zsh,
    Fish,
    PowerShell,
    Elvish,
}

impl From<CompletionShell> for clap_complete::Shell {
    fn from(shell: CompletionShell) -> Self {
        match shell {
            CompletionShell::Bash => clap_complete::Shell::Bash,
            CompletionShell::Zsh => clap_complete::Shell::Zsh,
            CompletionShell::Fish => clap_complete::Shell::Fish,
            CompletionShell::PowerShell => clap_complete::Shell::PowerShell,
            CompletionShell::Elvish => clap_complete::Shell::Elvish,
        }
    }
}

#[derive(Args, Debug)]
pub(crate) struct ConfigArgs {
    #[command(subcommand)]
    pub(crate) command: ConfigCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub(crate) enum ConfigCommand {
    /// Save a default SEC identity in the local config file.
    SetIdentity { identity: String },
    /// Print the effective local config as JSON.
    Show,
    /// Print the path to the local config file.
    Path,
}

#[derive(Args, Debug)]
pub(crate) struct DoctorArgs {
    /// Skip live SEC EDGAR network checks.
    #[arg(long)]
    pub(crate) offline: bool,
}

#[derive(Args, Debug)]
pub(crate) struct CacheArgs {
    #[command(subcommand)]
    pub(crate) command: CacheCommand,
}

#[derive(Subcommand, Debug, Clone)]
pub(crate) enum CacheCommand {
    /// Show local cache directory path, file count, total bytes, and permissions.
    Stats,
    /// Delete cached files older than --max-age-days (default 30).
    Prune {
        #[arg(long, default_value_t = 30)]
        max_age_days: u64,
    },
    /// Delete all cached files (requires --yes).
    Clear {
        #[arg(long)]
        yes: bool,
    },
}
