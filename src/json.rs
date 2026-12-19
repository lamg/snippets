// A small JSON value type with parser and compact serializer.
//
// Rattle's standard library has no JSON support, and the snippets server
// only needs the subset LSP messages use: objects with string keys, arrays,
// strings, numbers (kept as their raw text so ids round-trip verbatim),
// booleans and null. Object entries keep their order; looking a key up
// returns the first entry with that name.

#[derive(Clone, Debug, PartialEq)]
pub enum Json {
  Null,
  Bool(bool),
  Num(String),
  Str(String),
  Arr(Vec<Json>),
  Obj(Vec<(String, Json)>),
}

impl Json {
  pub fn str(s: &str) -> Json {
    Json::Str(s.to_string())
  }

  pub fn num_u64(n: u64) -> Json {
    Json::Num(n.to_string())
  }

  pub fn num_i64(n: i64) -> Json {
    Json::Num(n.to_string())
  }

  pub fn is_null(&self) -> bool {
    matches!(self, Json::Null)
  }

  pub fn get(&self, key: &str) -> Option<&Json> {
    match self {
      Json::Obj(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
      _ => None,
    }
  }

  pub fn as_str(&self) -> Option<&str> {
    match self {
      Json::Str(s) => Some(s),
      _ => None,
    }
  }

  pub fn as_arr(&self) -> Option<&Vec<Json>> {
    match self {
      Json::Arr(items) => Some(items),
      _ => None,
    }
  }

  pub fn as_u64(&self) -> Option<u64> {
    match self {
      Json::Num(raw) => match raw.parse::<u64>() {
        Ok(n) => Some(n),
        Err(_) => match raw.parse::<f64>() {
          Ok(f) if f >= 0.0 && f.fract() == 0.0 && f <= u64::MAX as f64 => Some(f as u64),
          _ => None,
        },
      },
      _ => None,
    }
  }

  pub fn as_i64(&self) -> Option<i64> {
    match self {
      Json::Num(raw) => match raw.parse::<i64>() {
        Ok(n) => Some(n),
        Err(_) => match raw.parse::<f64>() {
          Ok(f) if f.fract() == 0.0 && f >= i64::MIN as f64 && f <= i64::MAX as f64 => {
            Some(f as i64)
          }
          _ => None,
        },
      },
      _ => None,
    }
  }

  pub fn to_compact_string(&self) -> String {
    let mut out = String::new();
    self.write_to(&mut out);
    out
  }

  fn write_to(&self, out: &mut String) {
    match self {
      Json::Null => out.push_str("null"),
      Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
      Json::Num(raw) => out.push_str(raw),
      Json::Str(s) => write_json_string(s, out),
      Json::Arr(items) => {
        out.push('[');
        for (i, item) in items.iter().enumerate() {
          if i > 0 {
            out.push(',');
          }
          item.write_to(out);
        }
        out.push(']');
      }
      Json::Obj(entries) => {
        out.push('{');
        for (i, (key, value)) in entries.iter().enumerate() {
          if i > 0 {
            out.push(',');
          }
          write_json_string(key, out);
          out.push(':');
          value.write_to(out);
        }
        out.push('}');
      }
    }
  }
}

fn write_json_string(s: &str, out: &mut String) {
  out.push('"');
  for c in s.chars() {
    match c {
      '"' => out.push_str("\\\""),
      '\\' => out.push_str("\\\\"),
      '\n' => out.push_str("\\n"),
      '\r' => out.push_str("\\r"),
      '\t' => out.push_str("\\t"),
      '\u{0008}' => out.push_str("\\b"),
      '\u{000C}' => out.push_str("\\f"),
      c if (c as u32) < 0x20 => {
        out.push_str(&format!("\\u{:04x}", c as u32));
      }
      c => out.push(c),
    }
  }
  out.push('"');
}

pub fn parse(text: &str) -> Result<Json, String> {
  let mut parser = Parser { chars: text.chars().collect(), pos: 0 };
  parser.skip_ws();
  let value = parser.parse_value(0)?;
  parser.skip_ws();
  if parser.pos != parser.chars.len() {
    return Err("trailing characters after JSON value".to_string());
  }
  Ok(value)
}

const MAX_DEPTH: usize = 500;

struct Parser {
  chars: Vec<char>,
  pos: usize,
}

impl Parser {
  fn peek(&self) -> Option<char> {
    self.chars.get(self.pos).copied()
  }

  fn bump(&mut self) -> Option<char> {
    let c = self.peek()?;
    self.pos += 1;
    Some(c)
  }

  fn skip_ws(&mut self) {
    while matches!(self.peek(), Some(' ' | '\t' | '\n' | '\r')) {
      self.pos += 1;
    }
  }

  fn expect(&mut self, wanted: char) -> Result<(), String> {
    match self.bump() {
      Some(c) if c == wanted => Ok(()),
      other => Err(format!("expected '{wanted}', found {other:?}")),
    }
  }

  fn parse_value(&mut self, depth: usize) -> Result<Json, String> {
    if depth > MAX_DEPTH {
      return Err("JSON nested too deeply".to_string());
    }
    match self.peek() {
      Some('{') => {
        self.bump();
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some('}') {
          self.bump();
          return Ok(Json::Obj(entries));
        }
        loop {
          self.skip_ws();
          let key = match self.parse_value(depth + 1)? {
            Json::Str(s) => s,
            _ => return Err("object key is not a string".to_string()),
          };
          self.skip_ws();
          self.expect(':')?;
          self.skip_ws();
          let value = self.parse_value(depth + 1)?;
          entries.push((key, value));
          self.skip_ws();
          match self.bump() {
            Some(',') => continue,
            Some('}') => break,
            other => return Err(format!("expected ',' or '}}', found {other:?}")),
          }
        }
        Ok(Json::Obj(entries))
      }
      Some('[') => {
        self.bump();
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') {
          self.bump();
          return Ok(Json::Arr(items));
        }
        loop {
          self.skip_ws();
          items.push(self.parse_value(depth + 1)?);
          self.skip_ws();
          match self.bump() {
            Some(',') => continue,
            Some(']') => break,
            other => return Err(format!("expected ',' or ']', found {other:?}")),
          }
        }
        Ok(Json::Arr(items))
      }
      Some('"') => Ok(Json::Str(self.parse_string()?)),
      Some('t') => {
        self.parse_literal("true")?;
        Ok(Json::Bool(true))
      }
      Some('f') => {
        self.parse_literal("false")?;
        Ok(Json::Bool(false))
      }
      Some('n') => {
        self.parse_literal("null")?;
        Ok(Json::Null)
      }
      Some(c) if c == '-' || c.is_ascii_digit() => self.parse_number(),
      other => Err(format!("unexpected character {other:?}")),
    }
  }

  fn parse_literal(&mut self, literal: &str) -> Result<(), String> {
    for expected in literal.chars() {
      if self.bump() != Some(expected) {
        return Err(format!("invalid literal, expected {literal}"));
      }
    }
    Ok(())
  }

  fn parse_number(&mut self) -> Result<Json, String> {
    let start = self.pos;
    while matches!(self.peek(), Some(c) if c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E')) {
      self.pos += 1;
    }
    let raw: String = self.chars[start..self.pos].iter().collect();
    match raw.parse::<f64>() {
      Ok(_) => Ok(Json::Num(raw)),
      Err(_) => Err(format!("invalid number '{raw}'")),
    }
  }

  fn parse_hex4(&mut self) -> Result<u32, String> {
    let mut value: u32 = 0;
    for _ in 0..4 {
      let c = self.bump().ok_or("unterminated \\u escape")?;
      let digit = c.to_digit(16).ok_or("invalid hex digit in \\u escape")?;
      value = value * 16 + digit;
    }
    Ok(value)
  }

  fn parse_string(&mut self) -> Result<String, String> {
    self.expect('"')?;
    let mut out = String::new();
    loop {
      let Some(c) = self.bump() else {
        return Err("unterminated string".to_string());
      };
      match c {
        '"' => break,
        '\\' => {
          let Some(esc) = self.bump() else {
            return Err("unterminated escape".to_string());
          };
          match esc {
            '"' => out.push('"'),
            '\\' => out.push('\\'),
            '/' => out.push('/'),
            'b' => out.push('\u{0008}'),
            'f' => out.push('\u{000C}'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'u' => {
              let first = self.parse_hex4()?;
              if (0xD800..0xDC00).contains(&first) {
                // High surrogate: a low-surrogate escape must follow.
                if self.bump() != Some('\\') || self.bump() != Some('u') {
                  return Err("unpaired high surrogate in string".to_string());
                }
                let second = self.parse_hex4()?;
                if !(0xDC00..0xE000).contains(&second) {
                  return Err("unpaired high surrogate in string".to_string());
                }
                let point = 0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00);
                let ch = char::from_u32(point).ok_or("invalid unicode escape")?;
                out.push(ch);
              } else if (0xDC00..0xE000).contains(&first) {
                return Err("unpaired low surrogate in string".to_string());
              } else {
                let ch = char::from_u32(first).ok_or("invalid unicode escape")?;
                out.push(ch);
              }
            }
            other => return Err(format!("invalid escape '\\{other}'")),
          }
        }
        c if (c as u32) < 0x20 => return Err("unescaped control character in string".to_string()),
        c => out.push(c),
      }
    }
    Ok(out)
  }
}
