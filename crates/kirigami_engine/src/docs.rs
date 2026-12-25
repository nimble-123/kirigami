//! The documentation of the rules as text, for `kirigami rules` and the
//! MCP server.

use crate::config::Profile;

fn profiles_of(id: &str) -> Vec<&'static str> {
    Profile::ALL
        .iter()
        .filter(|p| p.rules().contains_key(id))
        .map(|p| p.as_str())
        .collect()
}

/// One line per rule: ID, group, default severity and profiles.
pub fn rule_table() -> String {
    let mut out = String::new();
    out.push_str("rule                          group        severity  profiles\n");
    for e in kirigami_rules::all() {
        out.push_str(&format!(
            "{:<29} {:<12} {:<9} {}\n",
            e.meta.id,
            e.meta.group.as_str(),
            e.meta.severity.as_str(),
            profiles_of(e.meta.id).join(", ")
        ));
    }
    out
}

/// The documentation of one rule: description, metadata, examples, options
/// and default configuration.
pub fn rule_doc(id: &str) -> Result<String, String> {
    let e = kirigami_rules::find(id)
        .ok_or_else(|| format!("unknown rule `{id}`; `kirigami rules` lists all rules"))?;
    let m = e.meta;
    let mut out = String::new();
    out.push_str(&format!("{}: {}\n\n{}\n\n", m.id, m.title, m.description));
    out.push_str(&format!("group:    {}\n", m.group.as_str()));
    out.push_str(&format!("severity: {}\n", m.severity.as_str()));
    let tags: Vec<&str> = m.tags.iter().map(|t| t.as_str()).collect();
    out.push_str(&format!("tags:     {}\n", tags.join(", ")));
    out.push_str(&format!("profiles: {}\n", profiles_of(m.id).join(", ")));
    if let Some(p) = m.pragma {
        out.push_str(&format!("pragma:   ##{p}\n"));
    }
    if let Some(p) = m.pseudo_comment {
        out.push_str(&format!("pseudo comment: \"#EC {p}\n"));
    }
    if !m.bad_example.is_empty() {
        out.push_str(&format!("\nbad:\n{}\n", indent(m.bad_example)));
    }
    if !m.good_example.is_empty() {
        out.push_str(&format!("\ngood:\n{}\n", indent(m.good_example)));
    }
    if !m.options.is_empty() {
        out.push_str("\noptions:\n");
        for o in m.options {
            out.push_str(&format!("  {}: {}\n", o.name, o.description));
        }
    }
    let mut section = toml::Table::new();
    section.insert("severity".into(), m.severity.as_str().into());
    section.extend(e.defaults());
    let mut rules = toml::Table::new();
    rules.insert(m.id.into(), section.into());
    let mut doc = toml::Table::new();
    doc.insert("rules".into(), rules.into());
    out.push_str(&format!(
        "\ndefault configuration:\n{}",
        // korsai-ignore[silent-error]: plain tables always serialize
        indent(&toml::to_string(&doc).unwrap_or_default())
    ));
    out.push('\n');
    Ok(out)
}

fn indent(text: &str) -> String {
    text.lines()
        .map(|l| format!("    {l}"))
        .collect::<Vec<_>>()
        .join("\n")
}
