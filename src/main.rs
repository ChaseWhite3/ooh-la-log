use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use ologs::{error::AppError, Olog};

#[derive(Parser)]
#[command(name = "ologs", about = "Olog knowledge-representation tool (categorical framework)")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Parse and validate an olog file (exits 0 if valid)
    Check {
        /// Input file (.olog, .json, or .toml)
        file: PathBuf,
    },
    /// Render an olog as a Graphviz DOT digraph
    Dot {
        /// Input file (.olog, .json, or .toml)
        file: PathBuf,
        /// Output file (default: stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Generate SQL CREATE TABLE schema from an olog
    Sql {
        /// Input file (.olog, .json, or .toml)
        file: PathBuf,
        /// Output file (default: stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Convert an olog between formats (json / toml)
    Convert {
        /// Input file (.olog, .json, or .toml)
        file: PathBuf,
        /// Output format: json or toml
        #[arg(short, long, default_value = "json")]
        format: String,
        /// Output file (default: stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Print a minimal example .olog file to stdout
    New {
        /// Optional name/title for the olog
        #[arg(short, long)]
        name: Option<String>,
    },
    /// OpenSearch integration: generate mappings or sync with a live cluster
    Search {
        #[command(subcommand)]
        action: SearchAction,
    },
    /// Generate a Coq/ROCQ structural .v file from an olog schema
    Coq {
        /// Input file (.olog, .json, or .toml)
        file: PathBuf,
        /// Output file (default: stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Interactive query: filter OpenSearch data and emit a Coq data .v file
    Query {
        /// Input file (.olog, .json, or .toml)
        file: PathBuf,
        /// OpenSearch URL
        #[arg(short, long, default_value = "http://localhost:9200")]
        url: String,
        /// Pre-select a type label (skips the type-selection prompt)
        #[arg(short, long)]
        r#type: Option<String>,
        /// Output file for the generated .v file (default: stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Soundness certificate module to import (e.g. soundness_v2_3)
        #[arg(long)]
        soundness: Option<String>,
    },
    /// Generate a soundness certificate template .v file from OpenSearch data
    Soundness {
        /// Input file (.olog, .json, or .toml)
        file: PathBuf,
        /// OpenSearch URL
        #[arg(short, long, default_value = "http://localhost:9200")]
        url: String,
        /// Type to scan for (default: most-connected type)
        #[arg(short, long)]
        r#type: Option<String>,
        /// Aspect label whose target is the test-call type (default: auto-detect)
        #[arg(long)]
        call_aspect: Option<String>,
        /// Aspect label whose target is the requirement type (default: auto-detect)
        #[arg(long)]
        req_aspect: Option<String>,
        /// Output file for the template .v file (default: stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum SearchAction {
    /// Print OpenSearch index mappings for all types in the olog
    Mapping {
        /// Input file (.olog, .json, or .toml)
        file: PathBuf,
        /// Output file (default: stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Create indices and store the olog schema in the cluster
    Push {
        /// Input file (.olog, .json, or .toml)
        file: PathBuf,
        /// OpenSearch URL
        #[arg(short, long, default_value = "http://localhost:9200")]
        url: String,
        /// Name to store the olog under (default: input filename stem)
        #[arg(short, long)]
        name: Option<String>,
    },
    /// Retrieve an olog schema from the cluster and print its stats
    Pull {
        /// Name of the olog to retrieve
        name: String,
        /// OpenSearch URL
        #[arg(short, long, default_value = "http://localhost:9200")]
        url: String,
        /// Output file for the retrieved olog JSON (default: stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Delete all indices created for an olog
    Drop {
        /// Input file (.olog, .json, or .toml) describing which indices to drop
        file: PathBuf,
        /// OpenSearch URL
        #[arg(short, long, default_value = "http://localhost:9200")]
        url: String,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli).await {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

async fn run(cli: Cli) -> Result<(), AppError> {
    match cli.command {
        Commands::Check { file } => {
            let olog = load_olog(&file)?;
            println!(
                "OK — {} type(s), {} aspect(s), {} fact(s)",
                olog.types().count(),
                olog.aspects().count(),
                olog.facts().count(),
            );
        }
        Commands::Dot { file, output } => {
            let olog = load_olog(&file)?;
            write_output(&ologs::dot::to_dot(&olog), output)?;
        }
        Commands::Sql { file, output } => {
            let olog = load_olog(&file)?;
            write_output(&ologs::sql::to_sql(&olog), output)?;
        }
        Commands::Convert { file, format, output } => {
            let olog = load_olog(&file)?;
            let content = match format.as_str() {
                "json" => ologs::serial::to_json(&olog)?,
                "toml" => ologs::serial::to_toml(&olog)
                    .map_err(|e| AppError::UnsupportedFormat(e.to_string()))?,
                other => return Err(AppError::UnsupportedFormat(other.to_string())),
            };
            write_output(&content, output)?;
        }
        Commands::New { name } => {
            print!("{}", ologs::parser::example_file(name.as_deref()));
        }
        Commands::Search { action } => {
            run_search(action).await?;
        }
        Commands::Coq { file, output } => {
            let olog = load_olog(&file)?;
            write_output(&ologs::coq::to_coq_structure(&olog), output)?;
        }
        Commands::Query { file, url, r#type, output, soundness } => {
            let olog = load_olog(&file)?;
            let config = ologs::query::QueryConfig {
                olog_path: file,
                url,
                type_label: r#type,
                output,
                soundness_module: soundness,
            };
            ologs::query::run_query(config, &olog).await?;
        }
        Commands::Soundness { file, url, r#type, call_aspect, req_aspect, output } => {
            run_soundness(file, url, r#type, call_aspect, req_aspect, output).await?;
        }
    }
    Ok(())
}

async fn run_search(action: SearchAction) -> Result<(), AppError> {
    match action {
        SearchAction::Mapping { file, output } => {
            let olog = load_olog(&file)?;
            let mappings = ologs::search::index_mappings(&olog);
            // Pretty-print as a single JSON object keyed by index name.
            let json = serde_json::to_string_pretty(&mappings)
                .map_err(|e| AppError::OpenSearch(e.to_string()))?;
            write_output(&json, output)?;
        }
        SearchAction::Push { file, url, name } => {
            let olog = load_olog(&file)?;
            let name = name.unwrap_or_else(|| {
                file.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("olog")
                    .to_string()
            });
            let store = ologs::search::OlogStore::connect(&url)
                .map_err(AppError::OpenSearch)?;
            store.create_indices(&olog).await.map_err(AppError::OpenSearch)?;
            store.store_olog(&olog, &name).await.map_err(AppError::OpenSearch)?;
            println!(
                "pushed '{name}' to {url} — {} index(es) created",
                olog.types().count()
            );
        }
        SearchAction::Pull { name, url, output } => {
            let store = ologs::search::OlogStore::connect(&url)
                .map_err(AppError::OpenSearch)?;
            let olog = store.load_olog(&name).await.map_err(AppError::OpenSearch)?;
            let json = ologs::serial::to_json(&olog)?;
            if output.is_some() {
                write_output(&json, output)?;
            } else {
                println!(
                    "pulled '{name}' from {url} — {} type(s), {} aspect(s), {} fact(s)",
                    olog.types().count(),
                    olog.aspects().count(),
                    olog.facts().count(),
                );
            }
        }
        SearchAction::Drop { file, url } => {
            let olog = load_olog(&file)?;
            let store = ologs::search::OlogStore::connect(&url)
                .map_err(AppError::OpenSearch)?;
            store.drop_indices(&olog).await.map_err(AppError::OpenSearch)?;
            println!("dropped {} index(es) from {url}", olog.types().count());
        }
    }
    Ok(())
}

async fn run_soundness(
    file: PathBuf,
    url: String,
    type_label: Option<String>,
    call_aspect: Option<String>,
    req_aspect: Option<String>,
    output: Option<PathBuf>,
) -> Result<(), AppError> {
    let olog = load_olog(&file)?;

    // Resolve which type to scan.
    let type_id = match type_label {
        Some(ref label) => olog
            .types()
            .find(|t| &t.label == label)
            .map(|t| t.id)
            .ok_or_else(|| AppError::OpenSearch(format!("type not found: {label:?}")))?,
        None => {
            // Pick the most-connected type (most outgoing aspects).
            let mut counts: std::collections::HashMap<ologs::Id, usize> =
                std::collections::HashMap::new();
            for a in olog.aspects() {
                *counts.entry(a.source).or_insert(0) += 1;
            }
            olog.types()
                .max_by_key(|t| counts.get(&t.id).copied().unwrap_or(0))
                .map(|t| t.id)
                .ok_or_else(|| AppError::OpenSearch("olog has no types".into()))?
        }
    };

    let type_label_str = olog.get_type(type_id).unwrap().label.clone();
    let index_name = ologs::sql::sanitize_type_name(&type_label_str);
    let fields = ologs::search::field_infos_for_type(&olog, type_id);

    // Auto-detect call and requirement fields (branch fields whose target
    // type label contains "call" or "requirement" respectively).
    let find_field = |aspect_hint: &Option<String>, target_hint: &str| -> Option<&ologs::search::FieldInfo> {
        if let Some(label) = aspect_hint {
            return fields.iter().find(|f| f.aspect_label == *label);
        }
        fields.iter().find(|f| !f.is_text && f.target_type_label.to_lowercase().contains(target_hint))
    };

    let call_field = find_field(&call_aspect, "call")
        .ok_or_else(|| AppError::OpenSearch(
            "could not find a call aspect; use --call-aspect".into()
        ))?;
    let req_field = find_field(&req_aspect, "requirement")
        .ok_or_else(|| AppError::OpenSearch(
            "could not find a requirement aspect; use --req-aspect".into()
        ))?;

    // Query OpenSearch for all records of this type.
    let store = ologs::search::OlogStore::connect(&url).map_err(AppError::OpenSearch)?;
    let hits = store
        .query_index(&index_name, &[], 10_000)
        .await
        .map_err(AppError::OpenSearch)?;

    let struct_module = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("olog_structure")
        .to_string()
        + "_structure";

    let template = ologs::coq::soundness_template(
        &hits,
        &call_field.field_name,
        &req_field.field_name,
        &call_field.coq_target_type,
        &req_field.coq_target_type,
        &struct_module,
    );

    write_output(&template, output)?;
    Ok(())
}

fn load_olog(path: &Path) -> Result<Olog, AppError> {
    let src = std::fs::read_to_string(path)?;
    match path.extension().and_then(|e| e.to_str()) {
        Some("olog") => ologs::parser::parse(&src).map_err(AppError::Parse),
        Some("json") => ologs::serial::from_json(&src).map_err(AppError::Json),
        Some("toml") => ologs::serial::from_toml(&src).map_err(AppError::Toml),
        ext => Err(AppError::UnsupportedFormat(format!("{ext:?}"))),
    }
}

fn write_output(content: &str, output: Option<PathBuf>) -> Result<(), AppError> {
    match output {
        Some(path) => std::fs::write(path, content)?,
        None => print!("{content}"),
    }
    Ok(())
}
