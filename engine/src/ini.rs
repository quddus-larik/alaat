use std::collections::BTreeMap;

use crate::error::{EngineError, Result};

#[derive(Debug, Clone, Default)]
pub struct IniDocument {
    pub sections: BTreeMap<String, BTreeMap<String, String>>,
}

impl IniDocument {
    pub fn parse(input: &str) -> Result<Self> {
        let mut doc = Self::default();
        let mut current_section = String::new();

        for (idx, raw_line) in input.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = strip_comment(raw_line).trim();
            if trimmed.is_empty() {
                continue;
            }

            if let Some(rest) = trimmed.strip_prefix('[') {
                let end = rest.find(']').ok_or_else(|| EngineError::IniParse {
                    line: line_no,
                    message: "unclosed section header".into(),
                })?;
                let name = rest[..end].trim().to_ascii_lowercase();
                if name.is_empty() {
                    return Err(EngineError::IniParse {
                        line: line_no,
                        message: "empty section name".into(),
                    });
                }
                current_section = name;
                doc.sections.entry(current_section.clone()).or_default();
                continue;
            }

            let Some((key, val)) = trimmed.split_once('=') else {
                return Err(EngineError::IniParse {
                    line: line_no,
                    message: format!("expected 'key = value', got '{}'", trimmed),
                });
            };

            let key = key.trim().to_ascii_lowercase();
            let val = val.trim().trim_matches('"').to_string();
            if key.is_empty() {
                return Err(EngineError::IniParse {
                    line: line_no,
                    message: "empty key name".into(),
                });
            }

            doc.sections
                .entry(current_section.clone())
                .or_default()
                .insert(key, val);
        }

        Ok(doc)
    }

    pub fn section(&self, name: &str) -> Option<&BTreeMap<String, String>> {
        self.sections.get(&name.to_ascii_lowercase())
    }

    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.section(section)
            .and_then(|sec| sec.get(&key.to_ascii_lowercase()))
            .map(String::as_str)
    }

    pub fn sections_with_prefix(&self, prefix: &str) -> Vec<(&str, &BTreeMap<String, String>)> {
        let p = prefix.to_ascii_lowercase();
        self.sections
            .iter()
            .filter_map(|(k, v)| k.strip_prefix(&p).map(|name| (name, v)))
            .collect()
    }
}

fn strip_comment(line: &str) -> &str {
    let trimmed_start = line.trim_start();
    if trimmed_start.starts_with(';') || trimmed_start.starts_with('#') {
        return "";
    }
    let mut in_quotes = false;
    let mut saw_eq = false;
    let mut prev_ws = false;
    let mut saw_val_char = false;
    for (i, ch) in line.char_indices() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                if saw_eq {
                    saw_val_char = true;
                }
                prev_ws = false;
            }
            '=' if !in_quotes && !saw_eq => {
                saw_eq = true;
                prev_ws = false;
            }
            ';' if !in_quotes => return &line[..i],
            // Allow `#hex` right after `=`, while stripping trailing ` # inline comment` after a value.
            '#' if !in_quotes && saw_eq && saw_val_char && prev_ws => return &line[..i],
            c if c.is_whitespace() => {
                prev_ws = true;
            }
            _ => {
                if saw_eq {
                    saw_val_char = true;
                }
                prev_ws = false;
            }
        }
    }
    line
}
