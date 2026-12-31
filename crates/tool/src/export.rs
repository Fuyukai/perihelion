use perihelion_script::{Comparison, Script, Segment, TextPart, Transfer, VariableNames};
use serde_json::{Value, json};

/// Returns the scripts in a form that other programs can search.
///
/// It has the variables and the segments, both by number. Branches name the segment to which they lead.
pub fn export(script: &Script, names: &VariableNames) -> Value {
    let variables: Vec<_> = script
        .variables()
        .iter()
        .zip(0..)
        .map(|(variable, id)| {
            json!({
                "name": names.get(id),
                "kind": variable.kind,
                "value": variable.value,
            })
        })
        .collect();

    let segments: Vec<_> = script
        .segments()
        .iter()
        .map(|segment| export_segment(script, segment))
        .collect();

    json!({ "variables": variables, "segments": segments })
}

fn export_segment(script: &Script, segment: &Segment) -> Value {
    let start = script.group_start(segment.group).unwrap_or_default();
    let fallback = segment.fallback();

    // Only the last branch without a condition counts.
    let branches: Vec<_> = segment
        .branches
        .iter()
        .enumerate()
        .filter(|(position, branch)| branch.condition.is_some() || Some(*position) == fallback)
        .map(|(_, branch)| {
            let tests = branch.condition.map(|condition| {
                let comparisons = &script.conditions()[condition].comparisons;
                comparisons
                    .iter()
                    .map(export_comparison)
                    .collect::<Vec<_>>()
            });
            json!({
                "to": start.wrapping_add_signed(branch.offset.into()),
                "tests": tests,
            })
        })
        .collect();

    json!({
        "group": segment.group,
        "parts": TextPart::parse(script.source(segment)),
        "transfer": export_transfer(segment.transfer),
        "branches": branches,
    })
}

fn export_comparison(comparison: &Comparison) -> Value {
    json!({
        "left": comparison.left,
        "relation": format!("{:?}", comparison.relation),
        "right": comparison.right,
        "join": format!("{:?}", comparison.join),
    })
}

fn export_transfer(transfer: Transfer) -> Value {
    match transfer {
        Transfer::None => json!({ "kind": "none" }),
        Transfer::Call(group) => json!({ "kind": "call", "group": group }),
        Transfer::Jump(group) => json!({ "kind": "jump", "group": group }),
        Transfer::Return => json!({ "kind": "return" }),
        Transfer::Scene(route) => json!({ "kind": "scene", "route": route }),
        Transfer::SpecialScene { route, parameter } => {
            json!({ "kind": "scene", "route": route, "parameter": parameter })
        }
    }
}
