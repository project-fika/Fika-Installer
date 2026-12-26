use std::fs;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::logger::Logger;

pub struct JsonUtils;

impl JsonUtils {
    pub fn deserialize_from_file<T: DeserializeOwned>(json_path: &Path) -> Option<T> {
        if !json_path.is_file() {
            return None;
        }

        let content = match fs::read_to_string(json_path) {
            Ok(text) => text,
            Err(err) => {
                Logger::error(&format!(
                    "An error occurred while reading: {}. {}",
                    json_path.display(),
                    err
                ));
                return None;
            }
        };

        let cleaned = strip_jsonc(&content);
        match serde_json::from_str::<T>(&cleaned) {
            Ok(parsed) => Some(parsed),
            Err(err) => {
                Logger::error(&format!(
                    "An error occurred while reading: {}. {}",
                    json_path.display(),
                    err
                ));
                None
            }
        }
    }

    pub fn serialize_to_file<T: Serialize>(json_path: &Path, obj: &T) -> bool {
        match serde_json::to_string_pretty(obj) {
            Ok(json) => match fs::write(json_path, json) {
                Ok(()) => true,
                Err(err) => {
                    Logger::error(&format!(
                        "An error occurred while writing to: {}. {}",
                        json_path.display(),
                        err
                    ));
                    false
                }
            },
            Err(err) => {
                Logger::error(&format!(
                    "An error occurred while writing to: {}. {}",
                    json_path.display(),
                    err
                ));
                false
            }
        }
    }
}

/// Strips UTF-8 BOM, `//` line comments, `/* ... */` block comments, and trailing commas
/// outside of JSON string literals so `.jsonc` files deserialize cleanly with `serde_json`.
pub fn strip_jsonc(input: &str) -> String {
    let input = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut without_comments = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    let mut escape = false;

    while let Some(c) = chars.next() {
        if in_string {
            without_comments.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }

        if c == '"' {
            in_string = true;
            without_comments.push(c);
        } else if c == '/' {
            match chars.peek().copied() {
                Some('/') => {
                    let _ = chars.next();
                    while let Some(nc) = chars.next() {
                        if nc == '\n' {
                            without_comments.push('\n');
                            break;
                        }
                    }
                }
                Some('*') => {
                    let _ = chars.next();
                    while let Some(nc) = chars.next() {
                        if nc == '*' && chars.peek().copied() == Some('/') {
                            let _ = chars.next();
                            break;
                        } else if nc == '\n' {
                            without_comments.push('\n');
                        }
                    }
                }
                _ => without_comments.push(c),
            }
        } else {
            without_comments.push(c);
        }
    }

    // Second pass: remove trailing commas before `}` or `]` outside strings.
    let bytes = without_comments.as_bytes();
    let mut out = String::with_capacity(without_comments.len());
    let mut in_str = false;
    let mut esc = false;
    let mut i = 0;

    while i < bytes.len() {
        let ch = without_comments[i..].chars().next().unwrap();
        let ch_len = ch.len_utf8();

        if in_str {
            out.push(ch);
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            i += ch_len;
            continue;
        }

        if ch == '"' {
            in_str = true;
            out.push(ch);
        } else if ch == ',' {
            let mut j = i + ch_len;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && (bytes[j] == b'}' || bytes[j] == b']') {
                // Skip trailing comma
            } else {
                out.push(ch);
            }
        } else {
            out.push(ch);
        }
        i += ch_len;
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_jsonc_comments_and_trailing_commas() {
        let raw = r#"{
            // Server section
            "server": {
                "url": "https://127.0.0.1:6969", /* keep url */
                "port": 6969,
            },
            "list": [1, 2, 3,],
        }"#;
        let cleaned = strip_jsonc(raw);
        let val: serde_json::Value = serde_json::from_str(&cleaned).expect("valid json");
        assert_eq!(val["server"]["url"], "https://127.0.0.1:6969");
        assert_eq!(val["server"]["port"], 6969);
    }
}
