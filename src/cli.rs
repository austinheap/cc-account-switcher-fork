use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "ccswitch",
    version,
    about = "Multi-account switcher for Claude Code",
    long_about = "Manages and switches between multiple Claude Code authentication credentials."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Add a new account (saves current credentials as a named account)
    #[command(name = "add-account")]
    AddAccount {
        /// Email address for the account
        #[arg(long)]
        email: Option<String>,
    },

    /// List all configured accounts
    #[command(name = "list")]
    List,

    /// Switch to the next account in the rotation
    #[command(name = "switch")]
    Switch,

    /// Switch to a specific account by email
    #[command(name = "switch-to")]
    SwitchTo {
        /// Email address of the account to switch to
        email: String,
    },

    /// Remove an account from the rotation
    #[command(name = "remove-account")]
    RemoveAccount {
        /// Email address of the account to remove
        email: String,
    },

    /// Check and repair state desync between sequence.json and .claude.json
    #[command(name = "repair")]
    Repair,
}
