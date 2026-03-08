use std::collections::{HashMap, HashSet};
use crate::{Id, Olog};

/// Convert a type label to a SQL table name.
/// Strips a leading article ("a ", "an ", "the "), lowercases, snake_cases.
pub fn sanitize_type_name(label: &str) -> String {
    let stripped = strip_article(label);
    to_snake_case(stripped)
}

/// Convert an aspect label to a SQL column name (no article stripping).
pub fn sanitize_column_name(label: &str) -> String {
    to_snake_case(label)
}

pub(crate) fn strip_article(s: &str) -> &str {
    let lower = s.to_lowercase();
    for article in &["a ", "an ", "the "] {
        if lower.starts_with(article) {
            return &s[article.len()..];
        }
    }
    s
}

pub(crate) fn to_snake_case(s: &str) -> String {
    let mut result = String::new();
    let mut prev_underscore = true; // suppress leading underscores
    for c in s.chars() {
        if c.is_alphanumeric() {
            result.push(c.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore {
            result.push('_');
            prev_underscore = true;
        }
    }
    // trim trailing underscore
    result.trim_end_matches('_').to_string()
}

/// Convert a label to PascalCase (strips article, capitalises each word).
/// e.g. "a test suite" → "TestSuite", "a layer 2 validation" → "Layer2Validation"
pub(crate) fn to_pascal_case(s: &str) -> String {
    let stripped = strip_article(s);
    stripped
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut chars = w.chars();
            match chars.next() {
                None => String::new(),
                Some(c) => c.to_uppercase().to_string() + chars.as_str(),
            }
        })
        .collect()
}

/// Generate SQL DDL (CREATE TABLE statements) from an olog.
/// Each type becomes a table; each aspect becomes a foreign-key column
/// in the source type's table referencing the target type.
pub fn to_sql(olog: &Olog) -> String {
    // Build table name map, handling collisions by appending the id.
    let mut table_names: HashMap<Id, String> = HashMap::new();
    let mut seen_names: HashMap<String, Id> = HashMap::new();
    let mut types: Vec<_> = olog.types().collect();
    types.sort_by_key(|t| t.id);

    for t in &types {
        let base = sanitize_type_name(&t.label);
        let name = if seen_names.contains_key(&base) {
            format!("{base}_{}", t.id)
        } else {
            base.clone()
        };
        seen_names.insert(name.clone(), t.id);
        table_names.insert(t.id, name);
    }

    // Group aspects by source type.
    let mut aspects_by_source: HashMap<Id, Vec<_>> = HashMap::new();
    let mut all_aspects: Vec<_> = olog.aspects().collect();
    all_aspects.sort_by_key(|a| a.id);
    for a in &all_aspects {
        aspects_by_source.entry(a.source).or_default().push(*a);
    }

    let mut out = String::new();

    for t in &types {
        let table = &table_names[&t.id];
        out.push_str(&format!("CREATE TABLE {table} (\n    id INTEGER PRIMARY KEY"));

        let mut used_cols: HashSet<String> = HashSet::new();
        if let Some(aspects) = aspects_by_source.get(&t.id) {
            for a in aspects {
                let tgt_table = &table_names[&a.target];
                let base_col = format!("{}_id", sanitize_column_name(&a.label));
                // resolve collision
                let col = if used_cols.contains(&base_col) {
                    let mut n = 2u32;
                    loop {
                        let candidate = format!("{base_col}_{n}");
                        if !used_cols.contains(&candidate) {
                            break candidate;
                        }
                        n += 1;
                    }
                } else {
                    base_col
                };
                used_cols.insert(col.clone());
                out.push_str(&format!(
                    ",\n    {col} INTEGER REFERENCES {tgt_table}(id)"
                ));
            }
        }

        out.push_str("\n);\n\n");
    }

    // Render facts as comments.
    let mut facts: Vec<_> = olog.facts().collect();
    facts.sort_by_key(|f| f.id);
    for f in &facts {
        out.push_str(&format!("-- FACT: \"{}\"\n", f.label));
        out.push_str(&format!("--   path_a: {}\n", render_path(&f.path_a, olog)));
        out.push_str(&format!("--   path_b: {}\n", render_path(&f.path_b, olog)));
        out.push('\n');
    }

    out.trim_end().to_string() + "\n"
}

fn render_path(path: &[Id], olog: &Olog) -> String {
    path.iter()
        .filter_map(|id| olog.get_aspect(*id))
        .map(|a| a.label.as_str())
        .collect::<Vec<_>>()
        .join(" -> ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Olog;

    #[test]
    fn sanitize_names() {
        assert_eq!(sanitize_type_name("a person"), "person");
        assert_eq!(sanitize_type_name("an employer"), "employer");
        assert_eq!(sanitize_type_name("the thing"), "thing");
        assert_eq!(sanitize_column_name("has a name"), "has_a_name");
        assert_eq!(sanitize_column_name("works for"), "works_for");
    }

    #[test]
    fn sql_output() {
        let mut o = Olog::new();
        let person = o.add_type("a person");
        let name = o.add_type("a name");
        let employer = o.add_type("an employer");
        o.add_aspect("has a name", person, name).unwrap();
        o.add_aspect("works for", person, employer).unwrap();
        o.add_aspect("has a name", employer, name).unwrap();

        let sql = to_sql(&o);
        assert!(sql.contains("CREATE TABLE person"));
        assert!(sql.contains("CREATE TABLE name"));
        assert!(sql.contains("CREATE TABLE employer"));
        assert!(sql.contains("REFERENCES name(id)"));
        assert!(sql.contains("REFERENCES employer(id)"));
    }
}
