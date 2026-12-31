pub const DEFAULT_PROMPT: &str =
    "DankOS, Dank Builder, Shardscape, DankBot, Brave, Off-Brand Studio, DankPrinter.";

pub fn default_terms() -> Vec<String> {
    [
        "DankOS",
        "Dank Builder",
        "Shardscape",
        "DankBot",
        "Brave",
        "Off-Brand Studio",
        "DankPrinter",
    ]
    .into_iter()
    .map(str::to_string)
    .collect()
}

pub fn prompt_from(terms: &[String]) -> String {
    let mut parts: Vec<String> = default_terms();
    for term in terms {
        let trimmed = term.trim();
        if !trimmed.is_empty() && !parts.iter().any(|p| p.eq_ignore_ascii_case(trimmed)) {
            parts.push(trimmed.to_string());
        }
    }
    parts.join(", ") + "."
}

pub fn normalize(transcript: &str) -> String {
    let mut out = transcript.to_string();
    let replacements = [
        ("dink os", "DankOS"),
        ("dank o s", "DankOS"),
        ("dank os", "DankOS"),
        ("dankos", "DankOS"),
        ("dank builder", "Dank Builder"),
        ("dankbuilder", "Dank Builder"),
        ("dank  builder", "Dank Builder"),
        ("shard scape", "Shardscape"),
        ("shardscape", "Shardscape"),
    ];
    for (from, to) in replacements {
        out = replace_whole_phrase(&out, from, to);
    }
    out
}

fn replace_whole_phrase(text: &str, from: &str, to: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut result = String::new();
    let mut i = 0;
    while i < text.len() {
        if lower[i..].starts_with(from) {
            let before_ok = i == 0 || !text.as_bytes()[i - 1].is_ascii_alphanumeric();
            let after = i + from.len();
            let after_ok = after == text.len() || !text.as_bytes()[after].is_ascii_alphanumeric();
            if before_ok && after_ok {
                result.push_str(to);
                i = after;
                continue;
            }
        }
        let ch = text[i..].chars().next().unwrap();
        result.push(ch);
        i += ch.len_utf8();
    }
    result
}
