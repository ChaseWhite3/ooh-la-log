use crate::Olog;

/// Render an olog as a Graphviz DOT digraph.
pub fn to_dot(olog: &Olog) -> String {
    let mut out = String::from("digraph olog {\n");
    out.push_str("    rankdir=LR;\n");
    out.push_str("    node [shape=box, fontname=\"Helvetica\"];\n");
    out.push_str("    edge [fontname=\"Helvetica\", fontsize=10];\n");

    if olog.types().next().is_some() {
        out.push('\n');
        let mut types: Vec<_> = olog.types().collect();
        types.sort_by_key(|t| t.id);
        for t in types {
            out.push_str(&format!("    n{} [label=\"{}\"];\n", t.id, escape(& t.label)));
        }
    }

    if olog.aspects().next().is_some() {
        out.push('\n');
        let mut aspects: Vec<_> = olog.aspects().collect();
        aspects.sort_by_key(|a| a.id);
        for a in aspects {
            out.push_str(&format!(
                "    n{} -> n{} [label=\"{}\"];\n",
                a.source, a.target, escape(&a.label)
            ));
        }
    }

    if olog.facts().next().is_some() {
        out.push('\n');
        let mut facts: Vec<_> = olog.facts().collect();
        facts.sort_by_key(|f| f.id);
        for f in facts {
            let path_a = render_path(&f.path_a, olog);
            let path_b = render_path(&f.path_b, olog);
            out.push_str(&format!("    // FACT: \"{}\"\n", escape(&f.label)));
            out.push_str(&format!("    //   path_a: {path_a}\n"));
            out.push_str(&format!("    //   path_b: {path_b}\n"));
        }
    }

    out.push_str("}\n");
    out
}

fn render_path(path: &[crate::Id], olog: &Olog) -> String {
    path.iter()
        .filter_map(|id| olog.get_aspect(*id))
        .map(|a| a.label.as_str())
        .collect::<Vec<_>>()
        .join(" -> ")
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Olog;

    #[test]
    fn dot_contains_labels() {
        let mut o = Olog::new();
        let p = o.add_type("a person");
        let n = o.add_type("a name");
        o.add_aspect("has a name", p, n).unwrap();
        let dot = to_dot(&o);
        assert!(dot.contains("a person"));
        assert!(dot.contains("a name"));
        assert!(dot.contains("has a name"));
        assert!(dot.contains("->"));
    }
}
