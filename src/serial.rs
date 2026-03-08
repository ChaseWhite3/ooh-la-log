use serde::{Deserialize, Serialize};
use crate::{Id, Olog, OlogAspect, OlogCoqDef, OlogFact, OlogInstance, OlogType};

/// Serialization mirror of `Olog` — stable JSON/TOML representation.
#[derive(Serialize, Deserialize)]
struct OlogData {
    types: Vec<OlogType>,
    aspects: Vec<OlogAspect>,
    facts: Vec<OlogFact>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    instances: Vec<OlogInstance>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    coq_defs: Vec<OlogCoqDef>,
}

impl From<&Olog> for OlogData {
    fn from(o: &Olog) -> Self {
        let mut types: Vec<_> = o.types().cloned().collect();
        types.sort_by_key(|t| t.id);
        let mut aspects: Vec<_> = o.aspects().cloned().collect();
        aspects.sort_by_key(|a| a.id);
        let mut facts: Vec<_> = o.facts().cloned().collect();
        facts.sort_by_key(|f| f.id);
        let mut instances: Vec<_> = o.instances().cloned().collect();
        instances.sort_by_key(|i| i.id);
        let mut coq_defs: Vec<_> = o.coq_defs().cloned().collect();
        coq_defs.sort_by_key(|d| d.id);
        OlogData { types, aspects, facts, instances, coq_defs }
    }
}

impl From<OlogData> for Olog {
    fn from(data: OlogData) -> Self {
        let mut olog = Olog::new();
        let max_id: Id = data.types.iter().map(|t| t.id)
            .chain(data.aspects.iter().map(|a| a.id))
            .chain(data.facts.iter().map(|f| f.id))
            .chain(data.instances.iter().map(|i| i.id))
            .chain(data.coq_defs.iter().map(|d| d.id))
            .max()
            .map(|id| id + 1)
            .unwrap_or(0);
        olog.set_next_id(max_id);
        for t in data.types    { olog.insert_type_raw(t); }
        for a in data.aspects  { olog.insert_aspect_raw(a); }
        for f in data.facts    { olog.insert_fact_raw(f); }
        for i in data.instances { olog.insert_instance_raw(i); }
        for d in data.coq_defs  { olog.insert_coq_def_raw(d); }
        olog
    }
}

impl Serialize for Olog {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        OlogData::from(self).serialize(s)
    }
}

impl<'de> Deserialize<'de> for Olog {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        OlogData::deserialize(d).map(Olog::from)
    }
}

/// Serialize an olog to a JSON string.
pub fn to_json(olog: &Olog) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(olog)
}

/// Deserialize an olog from a JSON string.
pub fn from_json(s: &str) -> Result<Olog, serde_json::Error> {
    serde_json::from_str(s)
}

/// Serialize an olog to a TOML string.
pub fn to_toml(olog: &Olog) -> Result<String, toml::ser::Error> {
    toml::to_string_pretty(olog)
}

/// Deserialize an olog from a TOML string.
pub fn from_toml(s: &str) -> Result<Olog, toml::de::Error> {
    toml::from_str(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Olog;

    fn example() -> Olog {
        let mut o = Olog::new();
        let p = o.add_type("a person");
        let n = o.add_type("a name");
        let e = o.add_type("an employer");
        let wf = o.add_aspect("works for", p, e).unwrap();
        let en = o.add_aspect("has a name", e, n).unwrap();
        let pn = o.add_aspect("has a name", p, n).unwrap();
        o.add_fact("names match", vec![wf, en], vec![pn]).unwrap();
        o
    }

    #[test]
    fn json_roundtrip() {
        let original = example();
        let json = to_json(&original).unwrap();
        let restored: Olog = from_json(&json).unwrap();

        let mut orig_types: Vec<_> = original.types().map(|t| t.label.clone()).collect();
        let mut rest_types: Vec<_> = restored.types().map(|t| t.label.clone()).collect();
        orig_types.sort();
        rest_types.sort();
        assert_eq!(orig_types, rest_types);

        assert_eq!(
            original.aspects().count(),
            restored.aspects().count()
        );
        assert_eq!(
            original.facts().count(),
            restored.facts().count()
        );
    }

    #[test]
    fn toml_roundtrip() {
        let original = example();
        let toml_str = to_toml(&original).unwrap();
        let restored: Olog = from_toml(&toml_str).unwrap();
        assert_eq!(original.types().count(), restored.types().count());
        assert_eq!(original.aspects().count(), restored.aspects().count());
    }
}
