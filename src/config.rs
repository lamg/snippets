// Snippet file lookup and loading.

use crate::toml_parser::parse_file;
use crate::types::{Config, Snippet};
use std::collections::HashMap;
use std::path::Path;

/// The default snippets location: `~/.config/helix/snippets.toml`.
pub fn default_snippets_path(home: &str) -> String {
  format!("{home}/.config/helix/snippets.toml")
}

pub fn default_config(home: &str) -> Config {
  Config {
    snippets_path: default_snippets_path(home),
    case_sensitive: false,
    debug: true,
  }
}

/// Find the snippets file: the global location first, then `./snippets.toml`.
pub fn load_config(home: &str) -> Result<Config, String> {
  let try_paths = [default_snippets_path(home), "snippets.toml".to_string()];
  for path in &try_paths {
    if Path::new(path).exists() {
      let mut config = default_config(home);
      config.snippets_path = path.clone();
      return Ok(config);
    }
  }
  Err(format!("No snippets file found. Tried: {}", try_paths.join(", ")))
}

pub fn load_snippets(config: &Config) -> Result<HashMap<String, Snippet>, String> {
  parse_file(&config.snippets_path)
}

/// Apply the `SNIPPETS_DEBUG` override.
pub fn with_debug_override(mut config: Config, env_value: Option<&str>) -> Config {
  match env_value {
    Some("1") | Some("true") | Some("True") | Some("TRUE") => config.debug = true,
    _ => {}
  }
  config
}
