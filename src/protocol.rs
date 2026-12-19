// Server state, completion, and message dispatch.

use crate::json::Json;
use crate::json_rpc::Message;
use crate::types::{Config, Snippet};
use std::collections::HashMap;

pub fn log_debug(config: &Config, msg: &str) {
  if config.debug {
    eprintln!("[Snippets] {msg}");
  }
}

pub struct ServerState {
  pub snippets: HashMap<String, Snippet>,
  pub config: Config,
  pub documents: HashMap<String, Vec<String>>,
}

pub enum MessageResult {
  Response(Message),
  NoResponse,
  Shutdown,
}

/// Split text into lines, trimming trailing `\r` from each.
pub fn split_lines(text: &str) -> Vec<String> {
  text.split('\n').map(|line| line.trim_end_matches('\r').to_string()).collect()
}

fn position_json(line: u64, character: u64) -> Json {
  Json::Obj(vec![
    ("line".to_string(), Json::num_u64(line)),
    ("character".to_string(), Json::num_u64(character)),
  ])
}

fn range_json(line: u64, start: u64, end: u64) -> Json {
  Json::Obj(vec![
    ("start".to_string(), position_json(line, start)),
    ("end".to_string(), position_json(line, end)),
  ])
}

/// The `initialize` result payload.
pub fn create_initialize_result() -> Json {
  Json::Obj(vec![
    (
      "capabilities".to_string(),
      Json::Obj(vec![
        ("textDocumentSync".to_string(), Json::num_u64(1)),
        (
          "completionProvider".to_string(),
          Json::Obj(vec![
            ("resolveProvider".to_string(), Json::Bool(false)),
            (
              "triggerCharacters".to_string(),
              Json::Arr(vec![
                Json::str(":"),
                Json::str("^"),
                Json::str("_"),
                Json::str("\\"),
              ]),
            ),
          ]),
        ),
      ]),
    ),
    (
      "serverInfo".to_string(),
      Json::Obj(vec![
        ("name".to_string(), Json::str("Snippets")),
        ("version".to_string(), Json::str("0.2.0")),
      ]),
    ),
  ])
}

pub fn handle_did_open(state: &mut ServerState, uri: &str, text: &str) {
  state.documents.insert(uri.to_string(), split_lines(text));
}

pub fn handle_did_change(state: &mut ServerState, uri: &str, text: &str) {
  state.documents.insert(uri.to_string(), split_lines(text));
}

pub fn handle_did_close(state: &mut ServerState, uri: &str) {
  state.documents.remove(uri);
}

/// Completion items for a trigger character: no trigger means no items;
/// otherwise every key starting with the trigger character, in sorted key
/// order, replacing exactly one character.
///
/// A backslash trigger additionally offers the `:`-prefixed snippets under
/// backslash names (`\forall` for `:forall`, Lean/Agda-input style), so the
/// same definitions are reachable with either prefix. An explicit `\` key
/// wins over the alias of the corresponding `:` key.
pub fn completion_items(
  snippets: &HashMap<String, Snippet>,
  line: u64,
  character: u64,
  trigger_char: &str,
) -> Json {
  let mut items = Vec::new();
  if !trigger_char.is_empty() {
    // (presented label, expansion) pairs, sorted by label below.
    let mut presented: Vec<(String, String)> = Vec::new();
    for snippet in snippets.values() {
      if snippet.key.starts_with(trigger_char) {
        presented.push((snippet.key.clone(), snippet.expansion.clone()));
      }
    }
    if trigger_char == "\\" {
      let explicit: Vec<String> =
        presented.iter().map(|(label, _)| label.clone()).collect();
      for snippet in snippets.values() {
        if let Some(rest) = snippet.key.strip_prefix(':') {
          let label = format!("\\{rest}");
          if !explicit.contains(&label) {
            presented.push((label, snippet.expansion.clone()));
          }
        }
      }
    }
    presented.sort();
    let start = character.saturating_sub(1);
    for (label, expansion) in presented {
      let range = range_json(line, start, character);
      items.push(Json::Obj(vec![
        ("label".to_string(), Json::str(&label)),
        ("kind".to_string(), Json::num_u64(15)),
        ("detail".to_string(), Json::str(&expansion)),
        ("sortText".to_string(), Json::str("0")),
        ("filterText".to_string(), Json::str(&label)),
        ("insertTextFormat".to_string(), Json::num_u64(1)),
        (
          "textEdit".to_string(),
          Json::Obj(vec![
            ("newText".to_string(), Json::str(&expansion)),
            ("insert".to_string(), range.clone()),
            ("replace".to_string(), range),
          ]),
        ),
      ]));
    }
  }
  Json::Obj(vec![
    ("isIncomplete".to_string(), Json::Bool(false)),
    ("items".to_string(), Json::Arr(items)),
  ])
}

fn get_prop<'a>(j: &'a Json, name: &str) -> Option<&'a Json> {
  match j.get(name) {
    Some(v) if !v.is_null() => Some(v),
    _ => None,
  }
}

fn get_str(j: &Json, name: &str) -> Option<String> {
  get_prop(j, name).and_then(|v| v.as_str()).map(|s| s.to_string())
}

fn get_u64(j: &Json, name: &str) -> Option<u64> {
  get_prop(j, name).and_then(|v| v.as_u64())
}

fn parse_did_open_params(params: &Json) -> Option<(String, String)> {
  let doc = get_prop(params, "textDocument")?;
  Some((get_str(doc, "uri")?, get_str(doc, "text")?))
}

fn parse_did_change_params(params: &Json) -> Option<(String, String)> {
  let uri = get_str(get_prop(params, "textDocument")?, "uri")?;
  let changes = get_prop(params, "contentChanges")?.as_arr()?;
  let first = changes.first()?;
  Some((uri, get_str(first, "text")?))
}

fn parse_did_close_params(params: &Json) -> Option<String> {
  let doc = get_prop(params, "textDocument")?;
  get_str(doc, "uri")
}

fn parse_completion_params(params: &Json) -> Option<(String, u64, u64, String)> {
  let uri = get_str(get_prop(params, "textDocument")?, "uri")?;
  let pos = get_prop(params, "position")?;
  let line = get_u64(pos, "line")?;
  let character = get_u64(pos, "character")?;
  let trigger_char = match get_prop(params, "context") {
    Some(ctx) => get_str(ctx, "triggerCharacter").unwrap_or_default(),
    None => String::new(),
  };
  Some((uri, line, character, trigger_char))
}

/// Dispatch an incoming JSON-RPC message.
pub fn handle_message(state: &mut ServerState, msg: Message) -> MessageResult {
  match msg {
    Message::Request { id, method, params } => match method.as_str() {
      "initialize" => {
        MessageResult::Response(Message::Response { id, result: create_initialize_result() })
      }
      "textDocument/completion" => {
        let result = match parse_completion_params(&params) {
          Some((_, line, character, trigger_char)) => {
            completion_items(&state.snippets, line, character, &trigger_char)
          }
          None => Json::Null,
        };
        MessageResult::Response(Message::Response { id, result })
      }
      "shutdown" => MessageResult::Response(Message::Response { id, result: Json::Null }),
      "exit" => MessageResult::Shutdown,
      _ => MessageResult::NoResponse,
    },
    Message::Notification { method, params } => match method.as_str() {
      "textDocument/didOpen" => {
        if let Some((uri, text)) = parse_did_open_params(&params) {
          handle_did_open(state, &uri, &text);
        }
        MessageResult::NoResponse
      }
      "textDocument/didChange" => {
        if let Some((uri, text)) = parse_did_change_params(&params) {
          handle_did_change(state, &uri, &text);
        }
        MessageResult::NoResponse
      }
      "textDocument/didClose" => {
        if let Some(uri) = parse_did_close_params(&params) {
          handle_did_close(state, &uri);
        }
        MessageResult::NoResponse
      }
      "exit" => MessageResult::Shutdown,
      _ => MessageResult::NoResponse,
    },
    _ => MessageResult::NoResponse,
  }
}
