// Snippets: an LSP server for code-snippet completion over stdio.

mod config;
mod json;
mod json_rpc;
mod protocol;
mod toml_parser;
mod types;

use config::{default_config, load_config, load_snippets, with_debug_override};
use json_rpc::{read_message, write_message};
use protocol::{handle_message, log_debug, MessageResult, ServerState};
use std::collections::HashMap;
use std::process::ExitCode;

fn run() -> ExitCode {
  let home = std::env::var("HOME").unwrap_or_default();
  let base_config = match load_config(&home) {
    Ok(cfg) => cfg,
    Err(err) => {
      eprintln!("[Snippets] Config error: {err}, using defaults");
      default_config(&home)
    }
  };
  let config = with_debug_override(
    base_config,
    std::env::var("SNIPPETS_DEBUG").ok().as_deref(),
  );
  log_debug(&config, "Snippets Language Server v0.2.0");

  let snippets = match load_snippets(&config) {
    Ok(snippets) => {
      log_debug(&config, &format!("Loaded {} snippets", snippets.len()));
      snippets
    }
    Err(err) => {
      eprintln!("[Snippets] Snippets error: {err}, using empty map");
      HashMap::new()
    }
  };

  let mut state = ServerState { snippets, config, documents: HashMap::new() };
  let stdin = std::io::stdin();
  let mut input = stdin.lock();
  let stdout = std::io::stdout();
  let mut output = stdout.lock();

  loop {
    let Some(msg) = read_message(&mut input) else {
      log_debug(&state.config, "EOF reached, exiting");
      return ExitCode::SUCCESS;
    };
    match handle_message(&mut state, msg) {
      MessageResult::Response(response) => {
        if let Err(err) = write_message(&mut output, &response) {
          eprintln!("[Snippets] Error handling message: {err}");
        }
      }
      MessageResult::NoResponse => {}
      MessageResult::Shutdown => {
        log_debug(&state.config, "Shutting down cleanly");
        return ExitCode::SUCCESS;
      }
    }
  }
}

fn main() -> ExitCode {
  run()
}
