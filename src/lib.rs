use std::collections::HashMap;

pub mod coq;
pub mod dot;
pub mod error;
pub mod parser;
pub mod query;
pub mod search;
pub mod serial;
pub mod sql;

/// A unique identifier for types and aspects within an olog.
pub type Id = u64;

/// A type (box) in an olog — represents a set of things.
/// The label should be a singular noun phrase, e.g. "a person".
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OlogType {
    pub id: Id,
    pub label: String,
}

/// An aspect (arrow) in an olog — a functional relationship between two types.
/// The label should be a verb phrase, e.g. "has a name".
/// Every instance of `source` must yield exactly one instance of `target`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OlogAspect {
    pub id: Id,
    pub label: String,
    pub source: Id,
    pub target: Id,
}

/// A fact — asserts that two paths through the olog are equivalent (commutative diagram).
/// Each path is a sequence of aspect IDs forming a chain from a shared source to a shared target.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OlogFact {
    pub id: Id,
    pub label: String,
    pub path_a: Vec<Id>,
    pub path_b: Vec<Id>,
}

/// A named element of an olog type — an enum-like constructor.
/// e.g. `Pass : ValidationResult`, `Fail : ValidationResult`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OlogInstance {
    pub id: Id,
    pub label: String,
    pub type_id: Id,
}

/// A raw Coq definition to embed verbatim in the structural `.v` file.
/// Lets users express predicates (`Definition`, `Lemma`) that depend on
/// olog concepts but can't be derived from the graph structure alone.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct OlogCoqDef {
    pub id: Id,
    pub label: String,
    pub body: String,
}

/// An olog: a directed labeled graph with optional commutativity constraints.
#[derive(Debug, Default)]
pub struct Olog {
    pub(crate) next_id: Id,
    pub(crate) types: HashMap<Id, OlogType>,
    pub(crate) aspects: HashMap<Id, OlogAspect>,
    pub(crate) facts: HashMap<Id, OlogFact>,
    pub(crate) instances: HashMap<Id, OlogInstance>,
    pub(crate) coq_defs: HashMap<Id, OlogCoqDef>,
}

impl Olog {
    pub fn new() -> Self {
        Self::default()
    }

    fn alloc_id(&mut self) -> Id {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Add a type (box). Returns its ID.
    pub fn add_type(&mut self, label: impl Into<String>) -> Id {
        let id = self.alloc_id();
        self.types.insert(id, OlogType { id, label: label.into() });
        id
    }

    /// Add an aspect (arrow) between two types. Returns its ID.
    pub fn add_aspect(
        &mut self,
        label: impl Into<String>,
        source: Id,
        target: Id,
    ) -> Result<Id, OlogError> {
        if !self.types.contains_key(&source) {
            return Err(OlogError::UnknownType(source));
        }
        if !self.types.contains_key(&target) {
            return Err(OlogError::UnknownType(target));
        }
        let id = self.alloc_id();
        self.aspects.insert(id, OlogAspect { id, label: label.into(), source, target });
        Ok(id)
    }

    /// Add a fact asserting path_a == path_b (commutative diagram).
    pub fn add_fact(
        &mut self,
        label: impl Into<String>,
        path_a: Vec<Id>,
        path_b: Vec<Id>,
    ) -> Result<Id, OlogError> {
        let (src_a, tgt_a) = self.validate_path(&path_a)?;
        let (src_b, tgt_b) = self.validate_path(&path_b)?;
        if src_a != src_b || tgt_a != tgt_b {
            return Err(OlogError::PathEndpointMismatch);
        }
        let id = self.alloc_id();
        self.facts.insert(id, OlogFact { id, label: label.into(), path_a, path_b });
        Ok(id)
    }

    fn validate_path(&self, path: &[Id]) -> Result<(Id, Id), OlogError> {
        if path.is_empty() {
            return Err(OlogError::EmptyPath);
        }
        let first = self.aspects.get(&path[0]).ok_or(OlogError::UnknownAspect(path[0]))?;
        let mut current_target = first.target;
        for &aspect_id in &path[1..] {
            let asp = self.aspects.get(&aspect_id).ok_or(OlogError::UnknownAspect(aspect_id))?;
            if asp.source != current_target {
                return Err(OlogError::PathNotComposable(aspect_id));
            }
            current_target = asp.target;
        }
        Ok((first.source, current_target))
    }

    /// Add a named instance (constructor) of a type.
    pub fn add_instance(&mut self, label: impl Into<String>, type_id: Id) -> Result<Id, OlogError> {
        if !self.types.contains_key(&type_id) {
            return Err(OlogError::UnknownType(type_id));
        }
        let id = self.alloc_id();
        self.instances.insert(id, OlogInstance { id, label: label.into(), type_id });
        Ok(id)
    }

    /// Add a raw Coq definition to embed in the structural `.v` file.
    pub fn add_coq_def(&mut self, label: impl Into<String>, body: impl Into<String>) -> Id {
        let id = self.alloc_id();
        self.coq_defs.insert(id, OlogCoqDef { id, label: label.into(), body: body.into() });
        id
    }

    pub fn instances(&self) -> impl Iterator<Item = &OlogInstance> {
        self.instances.values()
    }

    pub fn coq_defs(&self) -> impl Iterator<Item = &OlogCoqDef> {
        self.coq_defs.values()
    }

    // --- Raw inserts for deserialization (bypasses ID allocation) ---

    pub(crate) fn insert_type_raw(&mut self, t: OlogType) {
        self.types.insert(t.id, t);
    }

    pub(crate) fn insert_aspect_raw(&mut self, a: OlogAspect) {
        self.aspects.insert(a.id, a);
    }

    pub(crate) fn insert_fact_raw(&mut self, f: OlogFact) {
        self.facts.insert(f.id, f);
    }

    pub(crate) fn insert_instance_raw(&mut self, i: OlogInstance) {
        self.instances.insert(i.id, i);
    }

    pub(crate) fn insert_coq_def_raw(&mut self, d: OlogCoqDef) {
        self.coq_defs.insert(d.id, d);
    }

    pub(crate) fn set_next_id(&mut self, id: Id) {
        self.next_id = id;
    }

    // --- Accessors ---

    pub fn get_type(&self, id: Id) -> Option<&OlogType> {
        self.types.get(&id)
    }

    pub fn get_aspect(&self, id: Id) -> Option<&OlogAspect> {
        self.aspects.get(&id)
    }

    pub fn get_fact(&self, id: Id) -> Option<&OlogFact> {
        self.facts.get(&id)
    }

    pub fn types(&self) -> impl Iterator<Item = &OlogType> {
        self.types.values()
    }

    pub fn aspects(&self) -> impl Iterator<Item = &OlogAspect> {
        self.aspects.values()
    }

    pub fn facts(&self) -> impl Iterator<Item = &OlogFact> {
        self.facts.values()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum OlogError {
    UnknownType(Id),
    UnknownAspect(Id),
    EmptyPath,
    PathNotComposable(Id),
    PathEndpointMismatch,
}

impl std::fmt::Display for OlogError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OlogError::UnknownType(id) => write!(f, "unknown type id: {id}"),
            OlogError::UnknownAspect(id) => write!(f, "unknown aspect id: {id}"),
            OlogError::EmptyPath => write!(f, "path must contain at least one aspect"),
            OlogError::PathNotComposable(id) => write!(f, "aspect {id} source does not match previous target"),
            OlogError::PathEndpointMismatch => write!(f, "paths do not share the same source and target types"),
        }
    }
}

impl std::error::Error for OlogError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn example_olog() -> (Olog, Id, Id, Id, Id, Id) {
        let mut o = Olog::new();
        let person = o.add_type("a person");
        let name = o.add_type("a name");
        let employer = o.add_type("an employer");
        let has_name = o.add_aspect("has a name", person, name).unwrap();
        let works_for = o.add_aspect("works for", person, employer).unwrap();
        (o, person, name, employer, has_name, works_for)
    }

    #[test]
    fn add_types_and_aspects() {
        let (o, person, name, _emp, has_name, _works_for) = example_olog();
        assert_eq!(o.get_type(person).unwrap().label, "a person");
        assert_eq!(o.get_type(name).unwrap().label, "a name");
        let asp = o.get_aspect(has_name).unwrap();
        assert_eq!(asp.source, person);
        assert_eq!(asp.target, name);
    }

    #[test]
    fn aspect_unknown_type_errors() {
        let mut o = Olog::new();
        let p = o.add_type("a person");
        assert_eq!(o.add_aspect("has a name", p, 999), Err(OlogError::UnknownType(999)));
    }

    #[test]
    fn add_valid_fact() {
        let mut o = Olog::new();
        let person = o.add_type("a person");
        let employer = o.add_type("an employer");
        let name = o.add_type("a name");
        let works_for = o.add_aspect("works for", person, employer).unwrap();
        let emp_has_name = o.add_aspect("has a name", employer, name).unwrap();
        let person_has_name = o.add_aspect("has a name", person, name).unwrap();
        let fact = o.add_fact(
            "a person's employer's name equals their own name",
            vec![works_for, emp_has_name],
            vec![person_has_name],
        );
        assert!(fact.is_ok());
    }

    #[test]
    fn fact_endpoint_mismatch_errors() {
        let mut o = Olog::new();
        let a = o.add_type("a");
        let b = o.add_type("b");
        let c = o.add_type("c");
        let ab = o.add_aspect("to b", a, b).unwrap();
        let ac = o.add_aspect("to c", a, c).unwrap();
        assert_eq!(
            o.add_fact("bad", vec![ab], vec![ac]),
            Err(OlogError::PathEndpointMismatch)
        );
    }
}
