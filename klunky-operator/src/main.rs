use std::path::PathBuf;

use clap::Parser;

use klunky::resourceset::ResourceSet;
use klunky::resourceset::ResourceSetError;

type Result<T> = std::result::Result<T, MainError>;

/// Errors that can occur during operator execution.
#[derive(Debug, thiserror::Error)]
pub enum MainError {
    /// Failed to write rendered resources to a directory.
    #[error("rendering to directory: {0}")]
    WritingToDirectory(ResourceSetError),

    /// Failed to parse command-line arguments.
    #[error("parsing command line: {0}")]
    ParsingCLI(clap::Error),

    /// Failed to read an overrides file from disk.
    #[error("loading overrides: {0}")]
    LoadingOverrides(std::io::Error),

    /// Failed to deserialize an overrides file from YAML.
    #[error("deserializing overrides: {0}")]
    DeserializingOverrides(serde_yaml::Error),
}

#[derive(Debug, clap::Parser)]
struct CliArgs {
    #[command(subcommand)]
    command: Option<Commands>,

    #[arg(short, long)]
    namespace: Option<String>,
}

#[derive(Debug, clap::Subcommand)]
enum Commands {
    RenderLocal {
        dir: PathBuf,

        #[arg(short, long, action = clap::ArgAction::Append)]
        overrides: Vec<PathBuf>,
    },
}

fn main() -> Result<()> {
    let cli = CliArgs::parse();

    match cli.command {
        Some(Commands::RenderLocal { dir, overrides: _ }) => {
            // TODO: load components and render
            let mut resources: ResourceSet = Default::default();
            resources
                .write_to_directory(dir)
                .map_err(MainError::WritingToDirectory)?;
        }
        None => {
            println!("No command specified. Use --help for usage.");
        }
    }

    Ok(())
}
