/// OpenSearch integration: index mapping generation and live cluster operations.
///
/// # Mapping design
/// Each `OlogType` maps to one OpenSearch index.
/// Each outgoing `OlogAspect` maps to a field in the source index:
///   - Aspects whose target has no outgoing aspects ("leaf" types) get `text` + `keyword`.
///   - Aspects whose target has sub-structure ("branch" types) get `keyword` (stores a doc ID).
/// A `_olog_type_id` metadata field is added to every index for round-trip reconstruction.
use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use crate::{Id, Olog};
use crate::sql::{sanitize_column_name, sanitize_type_name};

const OLOGS_INDEX: &str = ".ologs";

// ---------------------------------------------------------------------------
// Mapping generation (pure, synchronous)
// ---------------------------------------------------------------------------

/// Generate OpenSearch index mappings for all types in the olog.
/// Returns `{ "<index_name>": { "mappings": { "properties": { ... } } }, ... }`.
pub fn index_mappings(olog: &Olog) -> HashMap<String, Value> {
    // Types that appear as the *source* of at least one aspect have sub-structure.
    let branch_sources: HashSet<Id> = olog.aspects().map(|a| a.source).collect();

    // Group aspects by source type, sorted for determinism.
    let mut by_source: HashMap<Id, Vec<_>> = HashMap::new();
    let mut all_aspects: Vec<_> = olog.aspects().collect();
    all_aspects.sort_by_key(|a| a.id);
    for a in &all_aspects {
        by_source.entry(a.source).or_default().push(*a);
    }

    let mut types: Vec<_> = olog.types().collect();
    types.sort_by_key(|t| t.id);

    let mut result = HashMap::new();
    for t in &types {
        let index_name = sanitize_type_name(&t.label);
        let mut props = serde_json::Map::new();

        // Metadata field so we can identify which olog type a document belongs to.
        props.insert("_olog_type_id".into(), json!({ "type": "keyword" }));

        if let Some(aspects) = by_source.get(&t.id) {
            let mut used: HashSet<String> = HashSet::new();
            for a in aspects {
                let base = sanitize_column_name(&a.label);
                let field = dedup_name(&base, &mut used);

                // Leaf target → store the actual value as searchable text.
                // Branch target → store a reference (doc ID) as an opaque keyword.
                let target_is_leaf = !branch_sources.contains(&a.target);
                let field_def = if target_is_leaf {
                    json!({
                        "type": "text",
                        "fields": { "keyword": { "type": "keyword", "ignore_above": 256 } }
                    })
                } else {
                    json!({ "type": "keyword" })
                };
                props.insert(field, field_def);
            }
        }

        result.insert(index_name, json!({ "mappings": { "properties": Value::Object(props) } }));
    }
    result
}

fn dedup_name(base: &str, used: &mut HashSet<String>) -> String {
    if used.insert(base.to_string()) {
        return base.to_string();
    }
    let mut n = 2u32;
    loop {
        let candidate = format!("{base}_{n}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        n += 1;
    }
}

// ---------------------------------------------------------------------------
// FieldInfo — shared metadata between search, query, and coq modules
// ---------------------------------------------------------------------------

/// Describes how one olog aspect maps to an OpenSearch field.
#[derive(Debug, Clone)]
pub struct FieldInfo {
    pub aspect_id: Id,
    pub aspect_label: String,
    /// Exact field name in the OpenSearch index (deduplicated snake_case).
    pub field_name: String,
    /// `true` → mapped as `text` with `.keyword` sub-field (leaf target).
    /// `false` → mapped as pure `keyword` (branch/reference target).
    pub is_text: bool,
    /// snake_case Coq function name for this aspect.
    pub coq_fn_name: String,
    /// PascalCase Coq type name for the target type.
    pub coq_target_type: String,
    pub target_type_id: Id,
    pub target_type_label: String,
}

impl FieldInfo {
    /// Field name to use in OpenSearch term/terms filter queries.
    pub fn term_field(&self) -> String {
        if self.is_text {
            format!("{}.keyword", self.field_name)
        } else {
            self.field_name.clone()
        }
    }
}

/// Return FieldInfo for every outgoing aspect of `type_id`, sorted by aspect id.
pub fn field_infos_for_type(olog: &Olog, type_id: Id) -> Vec<FieldInfo> {
    let branch_sources: HashSet<Id> = olog.aspects().map(|a| a.source).collect();

    let mut aspects: Vec<_> = olog.aspects()
        .filter(|a| a.source == type_id)
        .collect();
    aspects.sort_by_key(|a| a.id);

    let mut used: HashSet<String> = HashSet::new();
    aspects.into_iter().map(|a| {
        let base = sanitize_column_name(&a.label);
        let field_name = dedup_name(&base, &mut used);
        let is_text = !branch_sources.contains(&a.target);
        let target = olog.get_type(a.target).expect("valid target id");
        FieldInfo {
            aspect_id: a.id,
            aspect_label: a.label.clone(),
            field_name,
            is_text,
            coq_fn_name: crate::sql::sanitize_column_name(&a.label),
            coq_target_type: crate::sql::to_pascal_case(&target.label),
            target_type_id: a.target,
            target_type_label: target.label.clone(),
        }
    }).collect()
}

// ---------------------------------------------------------------------------
// Live cluster client
// ---------------------------------------------------------------------------

/// Client for storing and retrieving ologs — and their data — in OpenSearch.
pub struct OlogStore {
    client: opensearch::OpenSearch,
}

impl OlogStore {
    /// Connect to an OpenSearch cluster at the given URL (e.g. `http://localhost:9200`).
    pub fn connect(url: &str) -> Result<Self, String> {
        let transport = opensearch::http::transport::Transport::single_node(url)
            .map_err(|e| e.to_string())?;
        Ok(OlogStore { client: opensearch::OpenSearch::new(transport) })
    }

    /// Create one OpenSearch index per olog type with the correct field mappings.
    /// Silently skips indices that already exist.
    pub async fn create_indices(&self, olog: &Olog) -> Result<(), String> {
        use opensearch::indices::IndicesCreateParts;

        for (index_name, body) in &index_mappings(olog) {
            let resp = self.client
                .indices()
                .create(IndicesCreateParts::Index(index_name))
                .body(body)
                .send()
                .await
                .map_err(|e| e.to_string())?;

            if !resp.status_code().is_success() {
                let text = resp.text().await.unwrap_or_default();
                if !text.contains("already_exists_exception") {
                    return Err(format!("failed to create index '{index_name}': {text}"));
                }
            }
        }
        Ok(())
    }

    /// Store the olog schema definition itself in the `.ologs` system index.
    /// Use `name` as a stable identifier (e.g. `"employment"`).
    pub async fn store_olog(&self, olog: &Olog, name: &str) -> Result<(), String> {
        use opensearch::IndexParts;

        self.ensure_ologs_index().await?;

        let olog_json = crate::serial::to_json(olog).map_err(|e| e.to_string())?;
        let olog_value: Value = serde_json::from_str(&olog_json).map_err(|e| e.to_string())?;

        let resp = self.client
            .index(IndexParts::IndexId(OLOGS_INDEX, name))
            .body(json!({ "name": name, "olog": olog_value }))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status_code().is_success() {
            let text = resp.text().await.unwrap_or_default();
            return Err(format!("failed to store olog '{name}': {text}"));
        }
        Ok(())
    }

    /// Retrieve an olog schema definition from the `.ologs` system index by name.
    pub async fn load_olog(&self, name: &str) -> Result<Olog, String> {
        use opensearch::GetParts;

        let resp = self.client
            .get(GetParts::IndexId(OLOGS_INDEX, name))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status_code().is_success() {
            return Err(format!("olog '{name}' not found in cluster"));
        }

        let body: Value = resp.json().await.map_err(|e| e.to_string())?;
        let olog_value = &body["_source"]["olog"];
        let olog_json = serde_json::to_string(olog_value).map_err(|e| e.to_string())?;
        crate::serial::from_json(&olog_json).map_err(|e| e.to_string())
    }

    /// Delete all indices that were created for this olog.
    /// Silently skips indices that no longer exist.
    pub async fn drop_indices(&self, olog: &Olog) -> Result<(), String> {
        use opensearch::indices::IndicesDeleteParts;

        let mut types: Vec<_> = olog.types().collect();
        types.sort_by_key(|t| t.id);

        for t in &types {
            let index_name = sanitize_type_name(&t.label);
            let resp = self.client
                .indices()
                .delete(IndicesDeleteParts::Index(&[index_name.as_str()]))
                .send()
                .await
                .map_err(|e| e.to_string())?;

            if !resp.status_code().is_success() {
                let text = resp.text().await.unwrap_or_default();
                if !text.contains("index_not_found_exception") {
                    return Err(format!("failed to delete index '{index_name}': {text}"));
                }
            }
        }
        Ok(())
    }

    /// Fetch up to `size` distinct values for a field via a terms aggregation.
    /// Returns a sorted list of string values, empty if the field has no data.
    pub async fn fetch_distinct_values(
        &self,
        index: &str,
        field: &FieldInfo,
        size: u32,
    ) -> Result<Vec<String>, String> {
        use opensearch::SearchParts;

        let agg_field = field.term_field();
        let resp = self.client
            .search(SearchParts::Index(&[index]))
            .body(json!({
                "size": 0,
                "aggs": { "distinct": { "terms": { "field": agg_field, "size": size } } }
            }))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let body: Value = resp.json().await.map_err(|e| e.to_string())?;
        let mut values: Vec<String> = body["aggregations"]["distinct"]["buckets"]
            .as_array()
            .map(|arr| arr.iter()
                .filter_map(|b| b["key"].as_str().map(str::to_string))
                .collect())
            .unwrap_or_default();
        values.sort();
        Ok(values)
    }

    /// Execute a bool/filter query on `index` and return raw `_source` objects.
    /// An empty `filters` slice produces a `match_all` query.
    pub async fn query_index(
        &self,
        index: &str,
        filters: &[(FieldInfo, String)],
        size: u32,
    ) -> Result<Vec<Value>, String> {
        use opensearch::SearchParts;

        let query = if filters.is_empty() {
            json!({ "match_all": {} })
        } else {
            let clauses: Vec<Value> = filters.iter()
                .map(|(f, v)| json!({ "term": { f.term_field(): v } }))
                .collect();
            json!({ "bool": { "filter": clauses } })
        };

        let resp = self.client
            .search(SearchParts::Index(&[index]))
            .body(json!({ "query": query, "size": size }))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        let body: Value = resp.json().await.map_err(|e| e.to_string())?;
        Ok(body["hits"]["hits"]
            .as_array()
            .cloned()
            .unwrap_or_default())
    }

    async fn ensure_ologs_index(&self) -> Result<(), String> {
        use opensearch::indices::IndicesCreateParts;

        let resp = self.client
            .indices()
            .create(IndicesCreateParts::Index(OLOGS_INDEX))
            .body(json!({
                "mappings": {
                    "properties": {
                        "name": { "type": "keyword" },
                        // Store olog JSON as a blob; not indexed for search.
                        "olog": { "type": "object", "enabled": false }
                    }
                }
            }))
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status_code().is_success() {
            let text = resp.text().await.unwrap_or_default();
            if !text.contains("already_exists_exception") {
                return Err(format!("failed to create {OLOGS_INDEX} index: {text}"));
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Tests (mapping generation — no network required)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Olog;

    fn employment_olog() -> Olog {
        let mut o = Olog::new();
        let person   = o.add_type("a person");
        let name     = o.add_type("a name");
        let employer = o.add_type("an employer");
        o.add_aspect("has a name", person, name).unwrap();
        o.add_aspect("works for",  person, employer).unwrap();
        o.add_aspect("has a name", employer, name).unwrap();
        o
    }

    #[test]
    fn mapping_has_expected_indices() {
        let m = index_mappings(&employment_olog());
        assert!(m.contains_key("person"),   "missing 'person' index");
        assert!(m.contains_key("name"),     "missing 'name' index");
        assert!(m.contains_key("employer"), "missing 'employer' index");
    }

    #[test]
    fn person_mapping_has_aspect_fields() {
        let m = index_mappings(&employment_olog());
        let props = &m["person"]["mappings"]["properties"];
        assert!(props.get("has_a_name").is_some(), "missing has_a_name field");
        assert!(props.get("works_for").is_some(),  "missing works_for field");
    }

    #[test]
    fn leaf_type_gets_text_field() {
        // "a name" has no outgoing aspects → leaf → text field in person
        let m = index_mappings(&employment_olog());
        let has_a_name = &m["person"]["mappings"]["properties"]["has_a_name"];
        assert_eq!(has_a_name["type"], "text", "leaf aspect should be text type");
    }

    #[test]
    fn branch_type_gets_keyword_field() {
        // "an employer" has outgoing aspects → branch → keyword reference in person
        let m = index_mappings(&employment_olog());
        let works_for = &m["person"]["mappings"]["properties"]["works_for"];
        assert_eq!(works_for["type"], "keyword", "branch aspect should be keyword type");
    }

    #[test]
    fn duplicate_aspect_labels_deduplicated() {
        let mut o = Olog::new();
        let a = o.add_type("a thing");
        let b = o.add_type("a value");
        o.add_aspect("has a name", a, b).unwrap();
        o.add_aspect("has a name", a, b).unwrap(); // duplicate label, same source
        let m = index_mappings(&o);
        let props = &m["thing"]["mappings"]["properties"];
        assert!(props.get("has_a_name").is_some());
        assert!(props.get("has_a_name_2").is_some(), "second duplicate should be has_a_name_2");
    }
}
