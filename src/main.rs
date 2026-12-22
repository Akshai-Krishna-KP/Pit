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
    Branch {
        #[arg(short='d', long)]
        delete: bool,
        name: Option<String>,
    },
    Config {
        #[arg(long)]
        global: bool,
        key: String,
        value: Option<String>,
    },
    Commit {
        #[arg(short, long)]
        message: String,
    },
    Diff {
        #[arg(long)]
        staged: bool,
    },
    Log,
    Merge {
        branch: String,
    },
    Rebase {
        branch: String,
    },
    Reset {
        #[arg(long, conflicts_with_all = ["mixed", "hard"])]
        soft: bool,
        #[arg(long, conflicts_with_all = ["soft", "hard"])]
        mixed: bool,
        #[arg(long, conflicts_with_all = ["soft", "mixed"])]
        hard: bool,
        #[arg(default_value = "HEAD")]
        target: String,
    },
    Restore {
        #[arg(long)]
        staged: bool,
        #[arg(required = true)]
        files: Vec<String>,
    },
    Rm {
        #[arg(long)]
        cached: bool,
        files: Vec<String>,
    },
    Start,
    Status,
    Switch {
        #[arg(short = 'c', long, conflicts_with = "detach")]
        create: bool,
        #[arg(long)]
        detach: bool,
        target: String,
    },
    Tag {
        #[arg(short = 'a', long)]
        annotate: bool,
        #[arg(short = 'm', long)]
        message: Option<String>,
        #[arg(short = 'd', long, conflicts_with_all = ["annotate", "message"])]
        delete: bool,
        name: Option<String>,
    },
}

fn main() {
    let cli = Cli::parse();

    // Enforce guardrail to make sure there is always .pit directory
    if !matches!(cli.command, Commands::Start) && !std::path::Path::new(".pit").is_dir() {
        eprintln!("Error: not a pit repository (run `pit start` first)");
        std::process::exit(1);
    }

    let result = match cli.command {
        Commands::Add { files } => commands::add::run(&files),
        Commands::Commit { message } => commands::commit::run(&message),
        Commands::Log => commands::log::run(),
        Commands::Rm { cached, files } => commands::rm::run(&files, cached),
        Commands::Start => commands::start::run(),
        Commands::Status => commands::status::run(),
        Commands::Branch { delete, name } => commands::branch::run(name.as_deref(), delete),
        Commands::Config { global, key, value } => commands::config::run(&key, value.as_deref(), global),
        Commands::Switch { create, detach, target } => commands::switch::run(&target, create, detach),
        Commands::Restore { staged, files } => commands::restore::run(&files, staged),
        Commands::Rebase { branch } => commands::rebase::run(&branch),
        Commands::Tag { annotate, message, delete, name } => commands::tag::run(name.as_deref(), annotate, message.as_deref(), delete),
        Commands::Diff { staged } => commands::diff::run(staged),
        Commands::Reset { soft, hard, target, .. } => commands::reset::run(&target, soft, hard),
        Commands::Merge { branch } => commands::merge::run(&branch),
    };

    if let Err(err) = result {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}