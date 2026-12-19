//! Shell completion generators for `cctag` powered by `clap_complete`.

use clap::{CommandFactory, ValueEnum};
use clap_complete::Shell;

/// Supported shells for `cctag completions <SHELL>`.
#[derive(Copy, Clone, Debug, ValueEnum, PartialEq, Eq)]
pub enum CompletionShell {
    Bash,
    Zsh,
    Fish,
    Powershell,
}

impl From<CompletionShell> for Shell {
    fn from(shell: CompletionShell) -> Self {
        match shell {
            CompletionShell::Bash => Self::Bash,
            CompletionShell::Zsh => Self::Zsh,
            CompletionShell::Fish => Self::Fish,
            CompletionShell::Powershell => Self::PowerShell,
        }
    }
}

/// Generate a shell completion script for `shell` from the `clap` command definition.
pub fn generate_completion_script(shell: CompletionShell) -> String {
    let mut cmd = crate::Args::command();
    let mut out = Vec::new();
    clap_complete::generate(Shell::from(shell), &mut cmd, "cctag", &mut out);
    String::from_utf8(out).expect("clap_complete generates valid UTF-8")
}
