use Pit::commands;
use clap::{Parser, Subcommand};

#[derive(Parser)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

// Derive macro from clap module, that convert all the enum into cli commands
// To add new command write it in enum Commands with parameter
#[derive(Subcommand)]
enum Commands {
    Add {
        files: Vec<String>,
    },
    Commit {
        message: String,
    },
    Start,
    Status,
}

fn main() {
    let cli = Cli::parse();

    let result = match cli.command {
        Commands::Add { files } => commands::add::run(&files),
        Commands::Commit { message } => commands::commit::run(&message),
        Commands::Start => commands::start::run(),
        Commands::Status => commands::status::run(),
    };

    if let Err(err) = result {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}