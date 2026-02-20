#![allow(dead_code)]

mod categories;
mod cli;
mod config;
mod discover;
mod filters;
mod gain;
mod init;
mod output;
mod runner;
mod tracking;

use anyhow::Result;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.is_empty() {
        cli::print_help();
        return Ok(());
    }

    match args[0].as_str() {
        // Proxied commands: intercept and compress output
        "flutter" => run_filtered(&args),
        "dart" => run_filtered(&args),

        // Meta commands
        "init" => init::run(&args[1..]),
        "gain" => gain::run(&args[1..]),
        "discover" => discover::run(&args[1..]),
        "proxy" => run_passthrough(&args[1..]),
        "config" => config::run_cmd(&args[1..]),

        "--version" | "-V" => {
            println!("ftk {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        "--help" | "-h" => {
            cli::print_help();
            Ok(())
        }

        unknown => {
            eprintln!("ftk: unknown command '{}'", unknown);
            eprintln!("Run 'ftk --help' for usage.");
            std::process::exit(1);
        }
    }
}

/// Execute a command through the filter pipeline.
fn run_filtered(args: &[String]) -> Result<()> {
    let cmd_parts: Vec<&str> = args.iter().map(|s| s.as_str()).collect();

    let registry = filters::FilterRegistry::new();
    let filter = registry.find_filter(&cmd_parts);

    let output = runner::execute(args)?;

    let result = match filter {
        Some(f) => f.compress(&output.stdout, &output.stderr, output.exit_code),
        None => filters::FilterResult::passthrough(&output.stdout, &output.stderr),
    };

    tracking::record(
        &args.join(" "),
        &format!("ftk {}", args.join(" ")),
        result.input_tokens,
        result.output_tokens,
        output.exec_time_ms,
    )?;

    print!("{}", result.output);

    std::process::exit(output.exit_code);
}

/// Execute a command without filtering (passthrough mode).
fn run_passthrough(args: &[String]) -> Result<()> {
    if args.is_empty() {
        eprintln!("ftk proxy: missing command");
        std::process::exit(1);
    }

    let output = runner::execute(args)?;
    print!("{}", output.stdout);
    eprint!("{}", output.stderr);
    std::process::exit(output.exit_code);
}
