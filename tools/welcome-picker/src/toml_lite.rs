//! Minimal, strict TOML parser for flat `[table]` sections and `[[array_of_tables]]`.
//! Supports quoted strings, booleans, comments, and line-numbered error messages.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Str(String),
    Bool(bool),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

pub type Table = BTreeMap<String, Value>;

#[derive(Debug, Default, Clone)]
pub struct Document {
    pub tables: BTreeMap<String, Table>,
    pub arrays: BTreeMap<String, Vec<Table>>,
}

enum Target {
    None,
    Table(String),
    Array(String),
}

pub fn parse(input: &str) -> Result<Document, String> {
    let mut doc = Document::default();
    let mut target = Target::None;

    for (idx, raw_line) in input.lines().enumerate() {
        let line_no = idx + 1;
        let line = strip_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }

        if line.starts_with("[[") && line.ends_with("]]") {
            let name = line[2..line.len() - 2].trim();
            if name.is_empty() {
                return Err(format!("line {line_no}: empty array-of-tables header"));
            }
            doc.arrays
                .entry(name.to_string())
                .or_default()
                .push(Table::new());
            target = Target::Array(name.to_string());
            continue;
        }

        if line.starts_with('[') && line.ends_with(']') {
            let name = line[1..line.len() - 1].trim();
            if name.is_empty() {
                return Err(format!("line {line_no}: empty table header"));
            }
            doc.tables.entry(name.to_string()).or_default();
            target = Target::Table(name.to_string());
            continue;
        }

        let Some((raw_key, raw_val)) = line.split_once('=') else {
            return Err(format!(
                "line {line_no}: expected key = value, got '{line}'"
            ));
        };
        let key = raw_key.trim();
        if key.is_empty() {
            return Err(format!("line {line_no}: empty key"));
        }
        let val = parse_value(raw_val.trim(), line_no)?;

        match &target {
            Target::Table(name) => {
                doc.tables
                    .get_mut(name)
                    .expect("table initialized")
                    .insert(key.to_string(), val);
            }
            Target::Array(name) => {
                doc.arrays
                    .get_mut(name)
                    .and_then(|v| v.last_mut())
                    .expect("array item initialized")
                    .insert(key.to_string(), val);
            }
            Target::None => {
                return Err(format!(
                    "line {line_no}: key '{key}' found outside any table"
                ));
            }
        }
    }

    Ok(doc)
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_quotes => escaped = true,
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..i],
            _ => {}
        }
    }
    line
}

fn parse_value(raw: &str, line_no: usize) -> Result<Value, String> {
    if raw == "true" {
        return Ok(Value::Bool(true));
    }
    if raw == "false" {
        return Ok(Value::Bool(false));
    }
    if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
        let inner = &raw[1..raw.len() - 1];
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => return Err(format!("line {line_no}: trailing backslash in string")),
                }
            } else {
                out.push(ch);
            }
        }
        return Ok(Value::Str(out));
    }
    Err(format!("line {line_no}: unsupported TOML value '{raw}'"))
}
