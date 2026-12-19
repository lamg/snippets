// Parser for the simple `key=value` snippet format: blank lines and `#`
// comments are skipped, key and value are trimmed, a later duplicate key
// wins. This mirrors `Snippets.TomlParser` in the Lean rewrite.

use crate::types::Snippet;
use std::collections::HashMap;
use std::path::Path;

pub fn parse_content(content: &str) -> Result<HashMap<String, Snippet>, String> {
  let mut acc: HashMap<String, Snippet> = HashMap::new();
  for (index, raw_line) in content.split('\n').enumerate() {
    let line_num = index + 1;
    let line = raw_line.trim();
    if line.is_empty() || line.starts_with('#') {
      continue;
    }
    let Some((key, value)) = line.split_once('=') else {
      return Err(format!("Line {line_num}: Missing '=' separator: {line}"));
    };
    let key = key.trim();
    if key.is_empty() {
      return Err(format!("Line {line_num}: Empty key before '='"));
    }
    let value = value.trim();
    acc.insert(
      key.to_string(),
      Snippet { key: key.to_string(), expansion: value.to_string() },
    );
  }
  Ok(acc)
}

pub fn parse_file(path: &str) -> Result<HashMap<String, Snippet>, String> {
  if !Path::new(path).exists() {
    return Err(format!("Snippets file not found: {path}"));
  }
  match std::fs::read_to_string(path) {
    Ok(content) => parse_content(&content),
    Err(err) => Err(format!("Error reading file {path}: {err}")),
  }
}
