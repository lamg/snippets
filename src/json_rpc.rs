// JSON-RPC messages and `Content-Length` framing for LSP over stdio.

use crate::json::Json;
use std::io::{BufRead, Write};

/// A JSON-RPC message. The request id is kept as raw JSON so it is echoed
/// back verbatim.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
  Request { id: Json, method: String, params: Json },
  Notification { method: String, params: Json },
  Response { id: Json, result: Json },
  ResponseError { id: Json, code: i64, message: String },
}

fn object_with_params(head: Vec<(String, Json)>, params: &Json) -> Json {
  let mut entries = head;
  if !params.is_null() {
    entries.push(("params".to_string(), params.clone()));
  }
  Json::Obj(entries)
}

pub fn message_to_json(msg: &Message) -> Json {
  match msg {
    Message::Request { id, method, params } => object_with_params(
      vec![
        ("jsonrpc".to_string(), Json::str("2.0")),
        ("id".to_string(), id.clone()),
        ("method".to_string(), Json::str(method)),
      ],
      params,
    ),
    Message::Notification { method, params } => object_with_params(
      vec![
        ("jsonrpc".to_string(), Json::str("2.0")),
        ("method".to_string(), Json::str(method)),
      ],
      params,
    ),
    Message::Response { id, result } => Json::Obj(vec![
      ("jsonrpc".to_string(), Json::str("2.0")),
      ("id".to_string(), id.clone()),
      ("result".to_string(), result.clone()),
    ]),
    Message::ResponseError { id, code, message } => Json::Obj(vec![
      ("jsonrpc".to_string(), Json::str("2.0")),
      ("id".to_string(), id.clone()),
      (
        "error".to_string(),
        Json::Obj(vec![
          ("code".to_string(), Json::num_i64(*code)),
          ("message".to_string(), Json::str(message)),
        ]),
      ),
    ]),
  }
}

/// Classify a parsed JSON value as a JSON-RPC message.
pub fn parse_message(j: &Json) -> Option<Message> {
  let method = j.get("method").and_then(|m| m.as_str()).map(|s| s.to_string());
  let params = j.get("params").cloned().unwrap_or(Json::Null);
  match (j.get("id"), method) {
    (Some(id), Some(method)) => Some(Message::Request {
      id: id.clone(),
      method,
      params,
    }),
    (None, Some(method)) => Some(Message::Notification { method, params }),
    (Some(id), None) => match j.get("result") {
      Some(result) => Some(Message::Response { id: id.clone(), result: result.clone() }),
      None => {
        let err = j.get("error")?;
        let code = err.get("code")?.as_i64()?;
        let message = err.get("message")?.as_str()?.to_string();
        Some(Message::ResponseError { id: id.clone(), code, message })
      }
    },
    (None, None) => None,
  }
}

/// Read header lines up to the blank line. Returns `None` on EOF.
fn read_header_lines(reader: &mut dyn BufRead) -> Option<Vec<String>> {
  let mut headers = Vec::new();
  loop {
    let mut line = String::new();
    match reader.read_line(&mut line) {
      Ok(0) | Err(_) => return None,
      Ok(_) => {}
    }
    if line.is_empty() {
      return None;
    }
    let line = line.trim_end_matches(['\r', '\n']).to_string();
    if line.is_empty() {
      return Some(headers);
    }
    headers.push(line);
  }
}

fn content_length(headers: &[String]) -> Option<usize> {
  let header = headers.iter().find(|h| h.starts_with("Content-Length:"))?;
  header["Content-Length:".len()..].trim().parse::<usize>().ok()
}

/// Read one framed LSP message. Returns `None` on EOF or on malformed
/// input, which ends the server loop.
pub fn read_message(reader: &mut dyn BufRead) -> Option<Message> {
  let headers = read_header_lines(reader)?;
  let length = content_length(&headers)?;
  let mut bytes = vec![0u8; length];
  reader.read_exact(&mut bytes).ok()?;
  let text = String::from_utf8(bytes).ok()?;
  let json = crate::json::parse(&text).ok()?;
  parse_message(&json)
}

/// Write one framed LSP message, with the content length in bytes.
pub fn write_message(writer: &mut dyn Write, msg: &Message) -> std::io::Result<()> {
  let payload = message_to_json(msg).to_compact_string();
  write!(writer, "Content-Length: {}\r\n\r\n", payload.len())?;
  writer.write_all(payload.as_bytes())?;
  writer.flush()
}
