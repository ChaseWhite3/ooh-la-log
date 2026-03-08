use std::collections::HashMap;
use crate::{Id, Olog};

/// A parse error with a line number and message.
#[derive(Debug)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl ParseError {
    fn new(line: usize, msg: impl Into<String>) -> Self {
        ParseError { line, message: msg.into() }
    }
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

/// Parse an olog from the `.olog` text format.
///
/// # Format
///
/// ```text
/// # comment
/// type "a person"
/// type "a name"
/// type "an employer"
///
/// aspect "has a name" : "a person" -> "a name"
/// aspect "works for"  : "a person" -> "an employer"
/// aspect "has a name" : "an employer" -> "a name"
///
/// fact "names match via employer"
///     path_a : "works for"("a person") -> "has a name"("an employer")
///     path_b : "has a name"("a person")
/// ```
///
/// Path steps use `"aspect label"("source type label")` to disambiguate
/// aspects that share a label but have different source types.
/// Types must be declared before aspects that reference them.
pub fn parse(src: &str) -> Result<Olog, ParseError> {
    let mut olog = Olog::new();
    // label → id
    let mut type_by_label: HashMap<String, Id> = HashMap::new();
    // (source_id, aspect_label) → aspect_id
    let mut aspect_lookup: HashMap<(Id, String), Id> = HashMap::new();

    let lines: Vec<(usize, &str)> = src
        .lines()
        .enumerate()
        .map(|(i, l)| (i + 1, l.trim()))
        .collect();

    let mut i = 0;
    while i < lines.len() {
        let (line_num, line) = lines[i];
        i += 1;

        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        if let Some(rest) = line.strip_prefix("type ") {
            let label = parse_quoted_full(rest.trim(), line_num)?;
            if type_by_label.contains_key(&label) {
                return Err(ParseError::new(line_num, format!("duplicate type: {label:?}")));
            }
            let id = olog.add_type(&label);
            type_by_label.insert(label, id);
        } else if let Some(rest) = line.strip_prefix("aspect ") {
            // "label" : "source" -> "target"
            let (label, rest) = parse_quoted(rest.trim(), line_num)?;
            let rest = rest.trim().strip_prefix(':')
                .ok_or_else(|| ParseError::new(line_num, "expected ':' after aspect label"))?;
            let (src_label, rest) = parse_quoted(rest.trim(), line_num)?;
            let rest = rest.trim().strip_prefix("->")
                .ok_or_else(|| ParseError::new(line_num, "expected '->' between types"))?;
            let tgt_label = parse_quoted_full(rest.trim(), line_num)?;

            let src_id = resolve_type(&src_label, &type_by_label, line_num)?;
            let tgt_id = resolve_type(&tgt_label, &type_by_label, line_num)?;
            let aspect_id = olog.add_aspect(&label, src_id, tgt_id)
                .map_err(|e| ParseError::new(line_num, e.to_string()))?;
            aspect_lookup.insert((src_id, label), aspect_id);
        } else if let Some(rest) = line.strip_prefix("fact ") {
            let fact_label = parse_quoted_full(rest.trim(), line_num)?;
            let path_a = consume_path_line(&lines, &mut i, "path_a", &type_by_label, &aspect_lookup)?;
            let path_b = consume_path_line(&lines, &mut i, "path_b", &type_by_label, &aspect_lookup)?;
            olog.add_fact(&fact_label, path_a, path_b)
                .map_err(|e| ParseError::new(line_num, e.to_string()))?;
        } else if let Some(rest) = line.strip_prefix("instance ") {
            // instance "Pass" : "a validation result"
            let (label, rest) = parse_quoted(rest.trim(), line_num)?;
            let rest = rest.trim().strip_prefix(':')
                .ok_or_else(|| ParseError::new(line_num, "expected ':' after instance label"))?;
            let type_label = parse_quoted_full(rest.trim(), line_num)?;
            let type_id = resolve_type(&type_label, &type_by_label, line_num)?;
            olog.add_instance(&label, type_id)
                .map_err(|e| ParseError::new(line_num, e.to_string()))?;
        } else if let Some(rest) = line.strip_prefix("coq ") {
            // coq "label"
            //   ... raw Coq body lines ...
            // end
            let def_label = parse_quoted_full(rest.trim(), line_num)?;
            let mut body_lines: Vec<&str> = Vec::new();
            loop {
                if i >= lines.len() {
                    return Err(ParseError::new(line_num, format!("unterminated coq block \"{def_label}\"")));
                }
                let (_, body_line) = lines[i];
                i += 1;
                if body_line == "end" {
                    break;
                }
                body_lines.push(body_line);
            }
            olog.add_coq_def(&def_label, body_lines.join("\n"));
        } else {
            return Err(ParseError::new(line_num, format!("expected 'type', 'aspect', 'fact', 'instance', or 'coq'; got: {line:?}")));
        }
    }

    Ok(olog)
}

fn consume_path_line(
    lines: &[(usize, &str)],
    i: &mut usize,
    prefix: &str,
    type_by_label: &HashMap<String, Id>,
    aspect_lookup: &HashMap<(Id, String), Id>,
) -> Result<Vec<Id>, ParseError> {
    // Skip blank/comment lines
    while *i < lines.len() && (lines[*i].1.is_empty() || lines[*i].1.starts_with('#')) {
        *i += 1;
    }
    if *i >= lines.len() {
        return Err(ParseError::new(0, format!("expected '{prefix} :' line, reached end of file")));
    }
    let (line_num, line) = lines[*i];
    *i += 1;

    let rest = line.strip_prefix(prefix)
        .ok_or_else(|| ParseError::new(line_num, format!("expected '{prefix} :'")))?;
    let rest = rest.trim().strip_prefix(':')
        .ok_or_else(|| ParseError::new(line_num, format!("expected ':' after '{prefix}'")))?;

    parse_path(rest.trim(), line_num, type_by_label, aspect_lookup)
}

/// Parse a path: a sequence of `"aspect"("source")` steps separated by `->`.
fn parse_path(
    s: &str,
    line_num: usize,
    type_by_label: &HashMap<String, Id>,
    aspect_lookup: &HashMap<(Id, String), Id>,
) -> Result<Vec<Id>, ParseError> {
    let mut path = Vec::new();
    let mut rest = s;

    loop {
        rest = rest.trim();
        if rest.is_empty() {
            break;
        }
        // Parse "aspect label"
        let (asp_label, rem) = parse_quoted(rest, line_num)?;
        let rem = rem.trim();

        // Parse ("source type")
        let rem = rem.strip_prefix('(')
            .ok_or_else(|| ParseError::new(line_num, format!("expected '(' after aspect label {asp_label:?}")))?;
        let (src_label, rem) = parse_quoted(rem, line_num)?;
        let rem = rem.trim().strip_prefix(')')
            .ok_or_else(|| ParseError::new(line_num, "expected ')' after source type"))?;

        let src_id = resolve_type(&src_label, type_by_label, line_num)?;
        let key = (src_id, asp_label.clone());
        let &aspect_id = aspect_lookup.get(&key).ok_or_else(|| ParseError::new(
            line_num,
            format!("unknown aspect {asp_label:?} on source type {src_label:?}"),
        ))?;
        path.push(aspect_id);

        rest = rem.trim();
        if let Some(rem) = rest.strip_prefix("->") {
            rest = rem;
        } else {
            break;
        }
    }

    if path.is_empty() {
        return Err(ParseError::new(line_num, "path must have at least one step"));
    }
    Ok(path)
}

fn resolve_type(label: &str, type_by_label: &HashMap<String, Id>, line_num: usize) -> Result<Id, ParseError> {
    type_by_label.get(label)
        .copied()
        .ok_or_else(|| ParseError::new(line_num, format!("unknown type: {label:?}")))
}

/// Parse a quoted string and return (content, remaining input).
fn parse_quoted<'a>(s: &'a str, line_num: usize) -> Result<(String, &'a str), ParseError> {
    let s = s.trim_start();
    if !s.starts_with('"') {
        return Err(ParseError::new(line_num, format!("expected '\"', got: {s:?}")));
    }
    let s = &s[1..];
    let mut result = String::new();
    let mut chars = s.char_indices();
    loop {
        match chars.next() {
            None => return Err(ParseError::new(line_num, "unterminated string literal")),
            Some((_, '\\')) => match chars.next() {
                Some((_, '"'))  => result.push('"'),
                Some((_, '\\')) => result.push('\\'),
                Some((_, c))    => { result.push('\\'); result.push(c); }
                None => return Err(ParseError::new(line_num, "unterminated escape sequence")),
            },
            Some((i, '"')) => return Ok((result, &s[i + 1..])),
            Some((_, c))  => result.push(c),
        }
    }
}

/// Parse a quoted string that must consume the entire input (no trailing content).
fn parse_quoted_full(s: &str, line_num: usize) -> Result<String, ParseError> {
    let (content, rest) = parse_quoted(s, line_num)?;
    let rest = rest.trim();
    if !rest.is_empty() {
        return Err(ParseError::new(line_num, format!("unexpected trailing input: {rest:?}")));
    }
    Ok(content)
}

/// Return a minimal example `.olog` file as a string.
pub fn example_file(name: Option<&str>) -> String {
    let header = match name {
        Some(n) => format!("# {n}\n"),
        None    => "# Example olog\n".to_string(),
    };
    format!(
        r#"{header}#
# Types (boxes): singular noun phrases starting with "a" or "an"
# Aspects (arrows): verb phrases describing a functional relationship
# Facts: assert that two paths through the olog are equivalent

type "a person"
type "a name"
type "an employer"

aspect "has a name" : "a person" -> "a name"
aspect "works for"  : "a person" -> "an employer"
aspect "has a name" : "an employer" -> "a name"

fact "employer's name equals person's name"
    path_a : "works for"("a person") -> "has a name"("an employer")
    path_b : "has a name"("a person")
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str = r#"
# employment olog
type "a person"
type "a name"
type "an employer"

aspect "has a name" : "a person" -> "a name"
aspect "works for"  : "a person" -> "an employer"
aspect "has a name" : "an employer" -> "a name"

fact "names match"
    path_a : "works for"("a person") -> "has a name"("an employer")
    path_b : "has a name"("a person")
"#;

    #[test]
    fn parse_example() {
        let o = parse(EXAMPLE).expect("should parse");
        assert_eq!(o.types().count(), 3);
        assert_eq!(o.aspects().count(), 3);
        assert_eq!(o.facts().count(), 1);
    }

    #[test]
    fn parse_unknown_type_errors() {
        let result = parse("aspect \"has\" : \"a ghost\" -> \"a name\"");
        assert!(result.is_err());
    }

    #[test]
    fn duplicate_type_errors() {
        let result = parse("type \"a person\"\ntype \"a person\"");
        assert!(result.is_err());
    }

    #[test]
    fn example_file_parses() {
        let src = example_file(None);
        parse(&src).expect("built-in example should parse");
    }
}
