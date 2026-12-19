// Test binary ported from `Tests/Main.lean`: parser, protocol, and
// framing checks. Prints one line per check and a summary; exits
// non-zero if anything failed.

mod config;
mod json;
mod json_rpc;
mod protocol;
mod toml_parser;
mod types;

use json::Json;
use json_rpc::{parse_message, read_message, write_message, Message};
use protocol::{
  completion_items, create_initialize_result, handle_did_close, handle_did_open, handle_message,
  MessageResult, ServerState,
};
use std::collections::HashMap;
use std::io::Cursor;
use std::process::ExitCode;
use toml_parser::parse_content;
use types::{Config, Snippet};

#[derive(Default)]
struct Harness {
  failures: usize,
  total: usize,
}

impl Harness {
  fn check(&mut self, name: &str, cond: bool) {
    self.total += 1;
    if cond {
      println!("ok - {name}");
    } else {
      self.failures += 1;
      eprintln!("FAIL - {name}");
    }
  }

  fn expect_parse(
    &mut self,
    name: &str,
    content: &str,
    test: impl Fn(&HashMap<String, Snippet>) -> bool,
  ) {
    match parse_content(content) {
      Ok(snippets) => self.check(name, test(&snippets)),
      Err(msg) => {
        eprintln!("  parse error: {msg}");
        self.check(name, false);
      }
    }
  }

  fn expect_error(&mut self, name: &str, content: &str, expected: &str) {
    match parse_content(content) {
      Ok(_) => self.check(name, false),
      Err(msg) => self.check(name, msg.contains(expected)),
    }
  }
}

fn expansion(snippets: &HashMap<String, Snippet>, key: &str) -> Option<String> {
  snippets.get(key).map(|s| s.expansion.clone())
}

fn parser_tests(h: &mut Harness) {
  h.expect_parse("parse simple key=value pair", "forloop=for i in 0..10 do", |s| {
    s.len() == 1 && expansion(s, "forloop").as_deref() == Some("for i in 0..10 do")
  });
  h.expect_parse("parse multiple snippets", "key1=value1\nkey2=value2\nkey3=value3", |s| {
    s.len() == 3
      && expansion(s, "key1").as_deref() == Some("value1")
      && expansion(s, "key2").as_deref() == Some("value2")
      && expansion(s, "key3").as_deref() == Some("value3")
  });
  h.expect_parse("ignore comments and blank lines", "# comment\n\nkey=value\n\n# another comment", |s| {
    s.len() == 1 && expansion(s, "key").as_deref() == Some("value")
  });
  h.expect_error("error on missing equals", "invalidline", "Missing '=' separator");
  h.expect_error("error on empty key", "=value", "Empty key");
  h.expect_parse("handle whitespace around key and value", "  key  =  value  ", |s| {
    s.len() == 1
      && s.get("key").map(|sn| sn.key.clone()).as_deref() == Some("key")
      && expansion(s, "key").as_deref() == Some("value")
  });
  h.expect_parse("parse empty file", "", |s| s.is_empty());
}

fn parse_msg(text: &str) -> Option<Message> {
  json::parse(text).ok().and_then(|j| parse_message(&j))
}

fn sample_snippets() -> HashMap<String, Snippet> {
  HashMap::from([
    (":eq".to_string(), Snippet { key: ":eq".into(), expansion: "≡".into() }),
    (
      ":forall".to_string(),
      Snippet { key: ":forall".into(), expansion: "∀".into() },
    ),
    (":and".to_string(), Snippet { key: ":and".into(), expansion: "∧".into() }),
    ("^2".to_string(), Snippet { key: "^2".into(), expansion: "²".into() }),
    ("\\alpha".to_string(), Snippet { key: "\\alpha".into(), expansion: "α".into() }),
    (
      "\\eq".to_string(),
      Snippet { key: "\\eq".into(), expansion: "explicit-eq".into() },
    ),
  ])
}

fn labels_of(j: &Json) -> Vec<String> {
  let Some(items) = j.get("items").and_then(|v| v.as_arr()) else {
    return Vec::new();
  };
  items
    .iter()
    .filter_map(|item| item.get("label"))
    .filter_map(|label| label.as_str())
    .map(|s| s.to_string())
    .collect()
}

fn protocol_tests(h: &mut Harness) {
  let cfg = Config { snippets_path: String::new(), case_sensitive: false, debug: false };
  let mut state = ServerState {
    snippets: sample_snippets(),
    config: cfg,
    documents: HashMap::new(),
  };
  let samples = sample_snippets();

  h.check(
    "untriggered completion returns no items",
    labels_of(&completion_items(&samples, 0, 5, "")).is_empty(),
  );
  h.check(
    "triggered completion returns matching keys sorted",
    labels_of(&completion_items(&samples, 0, 1, ":")) == [":and", ":eq", ":forall"],
  );
  h.check(
    "backslash trigger returns backslash keys and ':' aliases",
    labels_of(&completion_items(&samples, 0, 1, "\\"))
      == ["\\alpha", "\\and", "\\eq", "\\forall"],
  );
  let backslash_result = completion_items(&samples, 0, 1, "\\");
  let eq_detail = backslash_result
    .get("items")
    .and_then(|v| v.as_arr())
    .and_then(|items| {
      items
        .iter()
        .find(|item| item.get("label").and_then(|l| l.as_str()) == Some("\\eq"))
    })
    .and_then(|item| item.get("detail"))
    .and_then(|d| d.as_str())
    .map(|s| s.to_string());
  h.check(
    "explicit backslash key wins over the ':' alias",
    eq_detail.as_deref() == Some("explicit-eq"),
  );

  let result = completion_items(&samples, 2, 7, ":");
  let range_start_end = result
    .get("items")
    .and_then(|v| v.as_arr())
    .and_then(|items| items.first())
    .and_then(|item| item.get("textEdit"))
    .and_then(|edit| edit.get("replace"))
    .and_then(|range| {
      let start = range.get("start")?.get("character")?.as_u64()?;
      let end = range.get("end")?.get("character")?.as_u64()?;
      Some((start, end))
    });
  h.check("completion replaces exactly one character", range_start_end == Some((6, 7)));

  let init_result = create_initialize_result();
  let sync_kind = init_result
    .get("capabilities")
    .and_then(|caps| caps.get("textDocumentSync"))
    .and_then(|v| v.as_u64());
  let trigger_characters: Vec<String> = init_result
    .get("capabilities")
    .and_then(|caps| caps.get("completionProvider"))
    .and_then(|provider|
      provider.get("triggerCharacters")
    )
    .and_then(|v| v.as_arr())
    .map(|items| {
      items
        .iter()
        .filter_map(|item| item.as_str())
        .map(|s| s.to_string())
        .collect()
    })
    .unwrap_or_default();
  h.check(
    "initialize advertises full sync and trigger characters",
    sync_kind == Some(1) && trigger_characters == [":", "^", "_", "\\"],
  );

  handle_did_open(&mut state, "file:///tmp/a.md", "one\r\ntwo");
  h.check(
    "didOpen splits lines and strips carriage returns",
    state.documents.get("file:///tmp/a.md") == Some(&vec!["one".to_string(), "two".to_string()]),
  );
  handle_did_close(&mut state, "file:///tmp/a.md");
  h.check("didClose removes the document", !state.documents.contains_key("file:///tmp/a.md"));

  let init = parse_msg("{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{}}");
  let init_ok = match init {
    Some(msg) => matches!(handle_message(&mut state, msg), MessageResult::Response(_)),
    None => false,
  };
  h.check("initialize request gets a response", init_ok);

  let exit = parse_msg("{\"jsonrpc\":\"2.0\",\"method\":\"exit\"}");
  let exit_ok = match exit {
    Some(msg) => matches!(handle_message(&mut state, msg), MessageResult::Shutdown),
    None => false,
  };
  h.check("exit notification shuts down", exit_ok);

  let unknown = parse_msg("{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"unknown/thing\",\"params\":{}}");
  let unknown_ok = match unknown {
    Some(msg) => matches!(handle_message(&mut state, msg), MessageResult::NoResponse),
    None => false,
  };
  h.check("unknown method is ignored without a response", unknown_ok);
}

fn framing_tests(h: &mut Harness) {
  let original = Message::Response {
    id: Json::num_u64(42),
    result: Json::Obj(vec![("ok".to_string(), Json::Bool(true))]),
  };
  let mut buffer: Vec<u8> = Vec::new();
  let write_ok = write_message(&mut buffer, &original).is_ok();
  let mut cursor = Cursor::new(buffer);
  let round_tripped = read_message(&mut cursor);
  h.check("LSP framing round-trips a response message", write_ok && round_tripped == Some(original));

  let parsed = json::parse("{\"a\":\"∀\\u2200\",\"b\":\"😀\",\"c\":[1,2.5e3,null]}");
  let a = parsed.as_ref().ok().and_then(|j| j.get("a")).and_then(|v| v.as_str());
  h.check("JSON parser handles unicode escapes and literals", a == Some("∀∀"));
}

fn main() -> ExitCode {
  let mut harness = Harness::default();
  parser_tests(&mut harness);
  protocol_tests(&mut harness);
  framing_tests(&mut harness);
  println!("{}/{} tests passed", harness.total - harness.failures, harness.total);
  if harness.failures == 0 {
    ExitCode::SUCCESS
  } else {
    ExitCode::FAILURE
  }
}
