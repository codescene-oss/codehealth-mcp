use std::collections::HashMap;
use std::fmt::Write as _;

use serde::Deserialize;
use serde_json::Value;

use crate::errors::ApiError;

#[derive(Deserialize)]
struct Graph {
    elements: Option<Vec<Element>>,
    edges: Option<Vec<Edge>>,
    #[serde(rename = "expected-missing")]
    expected_missing: Option<Vec<Edge>>,
}

#[derive(Deserialize)]
struct Element {
    id: String,
    label: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Edge {
    source_id: String,
    target_id: String,
    status: Option<String>,
    #[serde(rename = "in-cycle?", default)]
    in_cycle: bool,
}

pub(super) fn render(data: &Value) -> Result<String, ApiError> {
    let graph = Graph::deserialize(data)
        .map_err(|error| ApiError::Transport(format!("Invalid architecture graph: {error}")))?;
    let elements = graph.elements.as_deref().unwrap_or_default();
    let indices: HashMap<_, _> = elements
        .iter()
        .enumerate()
        .map(|(index, element)| (element.id.as_str(), index))
        .collect();

    let mut diagram = String::from("flowchart LR\n");
    for (index, element) in elements.iter().enumerate() {
        let label = escape_label(&element.label);
        let _ = writeln!(diagram, "  n{index}[\"{label}\"]");
    }
    for edge in graph.edges.into_iter().flatten() {
        write_edge(&mut diagram, &indices, &edge, false);
    }
    for edge in graph.expected_missing.into_iter().flatten() {
        write_edge(&mut diagram, &indices, &edge, true);
    }
    Ok(diagram)
}

fn write_edge(diagram: &mut String, indices: &HashMap<&str, usize>, edge: &Edge, missing: bool) {
    let (Some(source), Some(target)) = (
        indices.get(edge.source_id.as_str()),
        indices.get(edge.target_id.as_str()),
    ) else {
        return;
    };
    let connection = match (missing, edge.status.as_deref(), edge.in_cycle) {
        (true, _, _) => "-. expected but missing .->",
        (_, Some("hidden-coupling"), _) => "-.-|possible co-change dependency|",
        (_, Some("violation"), true) => "-->|violation, cycle|",
        (_, Some("violation"), false) => "-->|violation|",
        (_, Some("undeclared"), true) => "-. undeclared, cycle .->",
        (_, Some("undeclared"), false) => "-. undeclared .->",
        (_, _, true) => "-->|cycle|",
        _ => "-->",
    };
    let _ = writeln!(diagram, "  n{source} {connection} n{target}");
}

/// Quote labels with Mermaid's decimal entities; repository text never becomes syntax.
fn escape_label(label: &str) -> String {
    let mut escaped = String::new();
    for ch in label.chars() {
        match ch {
            '.' | '/' | '-' | '_' => escaped.push(ch),
            ch if ch.is_alphanumeric() => escaped.push(ch),
            ch if ch.is_whitespace() => escaped.push(' '),
            ch => {
                let _ = write!(escaped, "#{};", u32::from(ch));
            }
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keeps_untrusted_labels_inside_nodes_and_draws_co_change_without_an_arrow() {
        let data = json!({
            "elements": [{"id":"m:app","label":"App\"]\n`<script>"}, {"id":"m:lib","label":"Lib"}],
            "edges": [{"source-id":"m:app","target-id":"m:lib","status":"hidden-coupling"}],
        });
        assert_eq!(
            render(&data).unwrap(),
            concat!(
                "flowchart LR\n",
                "  n0[\"App#34;#93; #96;#60;script#62;\"]\n",
                "  n1[\"Lib\"]\n",
                "  n0 -.-|possible co-change dependency| n1\n",
            )
        );
    }

    #[test]
    fn labels_observed_dependency_statuses_and_cycles() {
        for (status, cycle, connection) in [
            ("allowed", false, "-->"),
            ("allowed", true, "-->|cycle|"),
            ("violation", false, "-->|violation|"),
            ("violation", true, "-->|violation, cycle|"),
            ("undeclared", false, "-. undeclared .->"),
            ("undeclared", true, "-. undeclared, cycle .->"),
        ] {
            let data = json!({
                "elements": [{"id":"a","label":"src/app"}, {"id":"b","label":"lib"}],
                "edges": [{"source-id":"a","target-id":"b","status":status,"in-cycle?":cycle}],
            });
            let diagram = render(&data).unwrap();
            assert!(
                diagram.contains(&format!("  n0 {connection} n1\n")),
                "{diagram}"
            );
        }
    }

    #[test]
    fn shows_missing_dependencies_between_visible_elements_only() {
        let data = json!({
            "elements": [{"id":"a","label":"app"}, {"id":"b","label":"lib"}],
            "expected-missing": [
                {"source-id":"a","target-id":"not-in-scope"},
                {"source-id":"a","target-id":"b"}
            ],
        });
        assert_eq!(
            render(&data).unwrap(),
            concat!(
                "flowchart LR\n",
                "  n0[\"app\"]\n",
                "  n1[\"lib\"]\n",
                "  n0 -. expected but missing .-> n1\n",
            )
        );
    }

    #[test]
    fn reports_malformed_graph_data() {
        let error = render(&json!({"elements":[{"id":"a"}]})).unwrap_err();
        assert!(error.to_string().contains("Invalid architecture graph"));
    }
}
