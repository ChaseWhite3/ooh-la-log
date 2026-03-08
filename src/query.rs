/// Interactive query UI: guides the user through filtering OpenSearch data
/// using only olog concepts, then emits a Coq data file from the results.
use std::path::PathBuf;

use dialoguer::{Confirm, Select, theme::ColorfulTheme};
use serde_json::Value;

use crate::{Id, Olog};
use crate::error::AppError;
use crate::search::{field_infos_for_type, FieldInfo, OlogStore};
use crate::sql::sanitize_type_name;

pub struct QueryConfig {
    pub olog_path: PathBuf,
    /// OpenSearch cluster URL.
    pub url: String,
    /// If set, skip the type-selection prompt and query this type directly.
    pub type_label: Option<String>,
    /// Where to write the generated `.v` file; `None` → stdout.
    pub output: Option<PathBuf>,
    /// If set, add `Require Import <module>.` to the data file for soundness certs.
    pub soundness_module: Option<String>,
}

/// Run the interactive query TUI.
/// Returns the generated Coq data file as a string (and writes it to `config.output`).
pub async fn run_query(config: QueryConfig, olog: &Olog) -> Result<String, AppError> {
    let theme = ColorfulTheme::default();

    // ── 1. Resolve which type to query ──────────────────────────────────────
    let type_id = resolve_type(olog, config.type_label.as_deref(), &theme)?;
    let type_label = olog.get_type(type_id).unwrap().label.clone();
    let index_name = sanitize_type_name(&type_label);

    println!();
    println!("Querying: \"{}\" (index: {})", type_label, index_name);
    println!();

    // ── 2. Connect to OpenSearch ─────────────────────────────────────────────
    let store = OlogStore::connect(&config.url).map_err(AppError::OpenSearch)?;

    // ── 3. Build filters interactively ──────────────────────────────────────
    let fields = field_infos_for_type(olog, type_id);
    let mut selected_filters: Vec<(FieldInfo, String)> = Vec::new();

    for field in &fields {
        let want = Confirm::with_theme(&theme)
            .with_prompt(format!(
                "  Filter by \"{}\" (→ {})?",
                field.aspect_label, field.target_type_label
            ))
            .default(false)
            .interact()?;

        if !want {
            continue;
        }

        // Fetch distinct values from OS for this field.
        let values = store
            .fetch_distinct_values(&index_name, field, 200)
            .await
            .map_err(AppError::OpenSearch)?;

        if values.is_empty() {
            println!("  (no existing values found — skipping)");
            continue;
        }

        let idx = Select::with_theme(&theme)
            .with_prompt(format!("  Choose value for \"{}\"", field.aspect_label))
            .items(&values)
            .default(0)
            .interact()?;

        selected_filters.push((field.clone(), values[idx].clone()));
    }

    // ── 4. Execute query ─────────────────────────────────────────────────────
    println!();
    println!("Executing query…");

    let hits: Vec<Value> = store
        .query_index(&index_name, &selected_filters, 1000)
        .await
        .map_err(AppError::OpenSearch)?;

    let total = hits.len();
    let active_filters: Vec<(String, String)> = selected_filters.iter()
        .map(|(f, v)| (f.aspect_label.clone(), v.clone()))
        .collect();

    print_summary(&type_label, &active_filters, total);

    // ── 5. Generate Coq data file ────────────────────────────────────────────
    let struct_module = config.olog_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("olog_structure")
        .to_string()
        + "_structure";

    let coq_text = crate::coq::to_coq_data(
        olog,
        type_id,
        &hits,
        &struct_module,
        &active_filters,
        config.soundness_module.as_deref(),
    );

    // ── 6. Write output ──────────────────────────────────────────────────────
    match &config.output {
        Some(path) => {
            std::fs::write(path, &coq_text)?;
            println!("Written to {}", path.display());
        }
        None => print!("{coq_text}"),
    }

    Ok(coq_text)
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/// Resolve the target type: use the provided label, or prompt the user to pick
/// from the types ordered by number of outgoing aspects (most-connected first).
fn resolve_type(
    olog: &Olog,
    type_label: Option<&str>,
    theme: &ColorfulTheme,
) -> Result<Id, AppError> {
    if let Some(label) = type_label {
        return olog.types()
            .find(|t| t.label == label)
            .map(|t| t.id)
            .ok_or_else(|| AppError::OpenSearch(format!("type not found: {label:?}")));
    }

    // Count outgoing aspects per type.
    let mut counts: std::collections::HashMap<Id, usize> = std::collections::HashMap::new();
    for a in olog.aspects() {
        *counts.entry(a.source).or_insert(0) += 1;
    }

    let mut types: Vec<_> = olog.types().collect();
    // Sort: most outgoing aspects first, then by id for ties.
    types.sort_by(|a, b| {
        counts.get(&b.id).unwrap_or(&0)
            .cmp(counts.get(&a.id).unwrap_or(&0))
            .then(a.id.cmp(&b.id))
    });

    let labels: Vec<String> = types.iter()
        .map(|t| format!("\"{}\" ({} aspect(s))", t.label, counts.get(&t.id).unwrap_or(&0)))
        .collect();

    println!("Select the type to query:");
    let idx = Select::with_theme(theme)
        .items(&labels)
        .default(0)
        .interact()?;

    Ok(types[idx].id)
}

fn print_summary(type_label: &str, filters: &[(String, String)], total: usize) {
    println!();
    println!("─────────────────────────────────────");
    println!("  Type:    \"{}\"", type_label);
    if filters.is_empty() {
        println!("  Filters: (none)");
    } else {
        for (k, v) in filters {
            println!("  Filter:  {k} = {v}");
        }
    }
    println!("  Results: {total} hit(s)");
    println!("─────────────────────────────────────");
    println!();
}
