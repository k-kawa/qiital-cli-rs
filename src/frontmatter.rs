use serde_yaml::{Mapping, Value};

/// Parsed frontmatter + markdown body, compatible with Node's `gray-matter`.
#[derive(Debug, Clone)]
pub struct ParsedMatter {
    pub data: Mapping,
    pub content: String,
}

/// Parses YAML frontmatter delimited by `---` lines at the start of `input`,
/// matching `gray-matter` behavior.
pub fn parse_matter(input: &str) -> ParsedMatter {
    // Strip optional UTF-8 BOM
    let text = input.strip_prefix('\u{feff}').unwrap_or(input);

    // Must start with `---` followed by newline (or end of string)
    let after_open = if let Some(rest) = text.strip_prefix("---\r\n") {
        rest
    } else if let Some(rest) = text.strip_prefix("---\n") {
        rest
    } else {
        return ParsedMatter {
            data: Mapping::new(),
            content: text.to_string(),
        };
    };

    // Find closing delimiter `---` on its own line
    let mut offset = 0usize;
    let bytes = after_open.as_bytes();
    while offset <= bytes.len() {
        let rest = &after_open[offset..];
        let line_end = rest.find('\n').map(|i| offset + i).unwrap_or(bytes.len());
        let line = after_open[offset..line_end].trim_end_matches('\r');

        if line == "---" {
            let yaml_str = &after_open[..offset];
            let body_start = if line_end < bytes.len() {
                line_end + 1
            } else {
                bytes.len()
            };
            let body = &after_open[body_start..];
            let data = parse_yaml_mapping(yaml_str);
            return ParsedMatter {
                data,
                content: body.to_string(),
            };
        }

        if line_end == bytes.len() {
            break;
        }
        offset = line_end + 1;
    }

    // No closing delimiter found
    ParsedMatter {
        data: Mapping::new(),
        content: text.to_string(),
    }
}

fn parse_yaml_mapping(yaml_str: &str) -> Mapping {
    if yaml_str.trim().is_empty() {
        return Mapping::new();
    }
    match serde_yaml::from_str::<Value>(yaml_str) {
        Ok(Value::Mapping(map)) => map,
        _ => Mapping::new(),
    }
}

/// Indents YAML sequence items under mapping keys by 2 spaces to match `js-yaml` / `gray-matter`.
fn indent_yaml_sequences(yaml: &str) -> String {
    let lines: Vec<&str> = yaml.lines().collect();
    let mut out = String::with_capacity(yaml.len() + 16);
    let mut active_seq_base: Option<usize> = None;

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let leading = line.len() - trimmed.len();

        if let Some(base) = active_seq_base {
            if (trimmed.starts_with("- ") && leading == base) || leading > base {
                out.push_str("  ");
                out.push_str(line);
                out.push('\n');
                continue;
            } else {
                active_seq_base = None;
            }
        }

        if trimmed.ends_with(':') && !trimmed.starts_with("- ") {
            // Only activate if the very next line is a sequence item at the same indent
            if let Some(next_line) = lines.get(idx + 1) {
                let next_trimmed = next_line.trim_start();
                let next_leading = next_line.len() - next_trimmed.len();
                if next_trimmed.starts_with("- ") && next_leading == leading {
                    active_seq_base = Some(leading);
                }
            }
        }

        out.push_str(line);
        out.push('\n');
    }

    out
}

/// Serializes YAML frontmatter and body in `gray-matter` `matter.stringify` format.
pub fn stringify_matter(body: &str, data: &Mapping) -> Result<String, serde_yaml::Error> {
    if data.is_empty() {
        return Ok(body.to_string());
    }
    let yaml = serde_yaml::to_string(&Value::Mapping(data.clone()))?;
    // serde_yaml may emit a leading `---\n` in some cases; strip if present
    let yaml_clean = yaml.strip_prefix("---\n").unwrap_or(&yaml);
    let yaml_indented = indent_yaml_sequences(yaml_clean);
    let mut out = String::with_capacity(yaml_indented.len() + body.len() + 16);
    out.push_str("---\n");
    out.push_str(&yaml_indented);
    if !yaml_indented.ends_with('\n') {
        out.push('\n');
    }
    out.push_str("---\n");
    out.push_str(body);
    if !body.is_empty() && !body.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

/// Helper to read a key from a `serde_yaml::Mapping`.
pub fn get_key<'a>(map: &'a Mapping, key: &str) -> Option<&'a Value> {
    map.get(Value::String(key.to_string()))
}

/// Helper to insert a key-value pair into a `serde_yaml::Mapping`.
pub fn insert_key(map: &mut Mapping, key: &str, value: Value) {
    map.insert(Value::String(key.to_string()), value);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_standard_frontmatter() {
        let input = "---\ntitle: Hello\ntags:\n  - Rust\nprivate: false\n---\n# Body\n";
        let parsed = parse_matter(input);
        assert_eq!(
            get_key(&parsed.data, "title"),
            Some(&Value::String("Hello".into()))
        );
        assert_eq!(parsed.content, "# Body\n");
    }

    #[test]
    fn parses_without_frontmatter() {
        let input = "# Just Markdown\n";
        let parsed = parse_matter(input);
        assert!(parsed.data.is_empty());
        assert_eq!(parsed.content, input);
    }

    #[test]
    fn roundtrips_stringify_matter() {
        let mut map = Mapping::new();
        insert_key(&mut map, "title", Value::String("Test".into()));
        insert_key(&mut map, "private", Value::Bool(false));
        let out = stringify_matter("# Hello", &map).unwrap();
        assert_eq!(out, "---\ntitle: Test\nprivate: false\n---\n# Hello\n");
        let reparsed = parse_matter(&out);
        assert_eq!(
            get_key(&reparsed.data, "title"),
            Some(&Value::String("Test".into()))
        );
        assert_eq!(reparsed.content, "# Hello\n");
    }
}
