mod api;
mod article;
mod cli;
mod commands;
mod config;
mod errors;
mod frontmatter;
mod server;
mod slide;
mod sync;

use std::process::ExitCode;

use crate::cli::{HELP_TEXT, parse_cli_args};
use crate::config::Config;
use crate::errors::{QiitaError, handle_error};

#[tokio::main]
async fn main() -> ExitCode {
    let _ = dotenvy::dotenv();

    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let parsed = match parse_cli_args(raw_args) {
        Ok(p) => p,
        Err(msg) => {
            eprintln!("Error: {msg}");
            return ExitCode::from(1);
        }
    };

    let config = match Config::load(parsed.config_options) {
        Ok(c) => c,
        Err(e) => {
            handle_error(&e);
            return ExitCode::from(1);
        }
    };

    let result: Result<i32, QiitaError> = match parsed.command.as_str() {
        "init" => commands::init::run(&config).map(|_| 0),
        "login" => commands::login::run(&config).await.map(|_| 0),
        "new" => commands::new_articles::run(&config, &parsed.command_args).map(|_| 0),
        "pull" => commands::pull::run(&config, &parsed.command_args)
            .await
            .map(|_| 0),
        "publish" => commands::publish::run(&config, &parsed.command_args).await,
        "preview" => commands::preview::run(&config).await.map(|_| 0),
        "posting-campaigns" => commands::posting_campaigns::run(&config).await.map(|_| 0),
        "version" | "--version" => {
            commands::version::run();
            Ok(0)
        }
        "help" | "--help" => {
            println!("{HELP_TEXT}");
            Ok(0)
        }
        unknown => {
            eprintln!("Unknown command '{unknown}'");
            eprintln!();
            eprintln!("{HELP_TEXT}");
            Ok(1)
        }
    };

    match result {
        Ok(code) => ExitCode::from(code as u8),
        Err(e) => {
            handle_error(&e);
            ExitCode::from(1)
        }
    }
}
