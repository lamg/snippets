// Configuration types for the snippet server.

#[derive(Clone, Debug)]
pub struct Config {
  pub snippets_path: String,
  pub case_sensitive: bool,
  pub debug: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snippet {
  pub key: String,
  pub expansion: String,
}
