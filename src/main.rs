mod cli;
mod commands;
mod config;
mod credentials;
mod env_paths;
mod error;
mod lock;
mod process;
mod sequence;

use anyhow::Result;
use clap::Parser;

use cli::{Cli, Command};

fn main() -> Result<()> {
    let cli = Cli::parse();

    let backup_dir = env_paths::backup_dir();
    let claude_dir = env_paths::claude_dir();
    let store = credentials::build_store(&backup_dir);

    match cli.command {
        Command::AddAccount { email } => {
            commands::add_account::run(email, &backup_dir, &claude_dir, store.as_ref())
        }
        Command::List => commands::list::run(&backup_dir, &claude_dir),
        Command::Switch => commands::switch::run(&backup_dir, &claude_dir, store.as_ref()),
        Command::SwitchTo { email } => {
            commands::switch_to::run(&email, &backup_dir, &claude_dir, store.as_ref())
        }
        Command::RemoveAccount { email } => {
            commands::remove_account::run(&email, &backup_dir, &claude_dir, store.as_ref())
        }
        Command::Repair => commands::repair::run(&backup_dir, &claude_dir),
    }
}
