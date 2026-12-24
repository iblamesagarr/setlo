use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::sync::OnceLock;

const RULES_JSON: &str = include_str!("logparse_rules.json");

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LogRule {
    id: String,
    severity: Severity,
    title: String,
    patterns: Vec<String>,
    explanation: String,
    suggestion: String,
    fix_kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FixAction {
    pub kind: String,
    pub label: String,
    pub target: Option<String>,
    pub replacement: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct LogCard {
    pub rule_id: String,
    pub severity: Severity,
    pub title: String,
    pub detail: String,
    pub explanation: String,
    pub suggestion: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub fix: Option<FixAction>,
}

fn loaded_rules() -> &'static [LogRule] {
    static RULES: OnceLock<Vec<LogRule>> = OnceLock::new();
    RULES.get_or_init(|| {
        serde_json::from_str(RULES_JSON).expect("logparse_rules.json must be valid JSON")
    })
}

pub fn rule_count() -> usize {
    loaded_rules().len()
}

fn parse_leading_u32(s: &str) -> Option<u32> {
    let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse().ok()
    }
}

fn extract_between(text: &str, open: &str, close: &str) -> Option<String> {
    let start = text.find(open)? + open.len();
    let rest = &text[start..];
    let end = rest.find(close)?;
    Some(rest[..end].to_string())
}

fn extract_tectonic_file_line(raw: &str) -> (Option<String>, Option<u32>) {
    let Some(rest) = raw.strip_prefix("error: ") else {
        return (None, None);
    };
    // Patterns like "error: main.tex:6: ..." or "error: glyphtounicode:7: ..."
    let mut parts = rest.splitn(3, ':');
    let Some(first_raw) = parts.next() else {
        return (None, None);
    };
    let Some(second_raw) = parts.next() else {
        return (None, None);
    };
    let first = first_raw.trim();
    let second = second_raw.trim();
    if let Ok(line_no) = second.parse::<u32>() {
        if !first.is_empty() && !first.contains(' ') {
            return (Some(first.replace('\\', "/")), Some(line_no));
        }
    }
    (None, None)
}

fn find_nearby_line_number(lines: &[&str], index: usize) -> Option<u32> {
    let current = lines[index].trim();
    if let Some(pos) = current.find("on input line ") {
        if let Some(n) = parse_leading_u32(&current[pos + "on input line ".len()..]) {
            return Some(n);
        }
    }
    if let Some(pos) = current.find("at lines ") {
        if let Some(n) = parse_leading_u32(&current[pos + "at lines ".len()..]) {
            return Some(n);
        }
    }
    if let Some(pos) = current.find("at line ") {
        if let Some(n) = parse_leading_u32(&current[pos + "at line ".len()..]) {
            return Some(n);
        }
    }

    for offset in 1..=5 {
        let Some(next) = lines.get(index + offset) else {
            break;
        };
        let t = next.trim();
        if let Some(rest) = t.strip_prefix("l.") {
            if let Some(n) = parse_leading_u32(rest) {
                return Some(n);
            }
        }
    }
    None
}

fn update_file_stack(line: &str, stack: &mut Vec<String>) {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'(' {
            let rest = &line[i + 1..];
            let token: String = rest
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != ')' && *c != '(')
                .collect();
            if token.ends_with(".tex") || token.ends_with(".sty") || token.ends_with(".cls") {
                stack.push(token.replace('\\', "/"));
            }
        } else if bytes[i] == b')' && !stack.is_empty() {
            // Only pop lightly when closing paren appears at a token boundary
            let next_is_boundary = bytes
                .get(i + 1)
                .is_none_or(|b| b.is_ascii_whitespace() || *b == b')' || *b == b'(');
            if next_is_boundary && line.trim_start().starts_with(')') {
                stack.pop();
            }
        }
        i += 1;
    }
}

fn extract_control_sequence_hint(lines: &[&str], index: usize) -> Option<String> {
    for offset in 1..=4 {
        let Some(next) = lines.get(index + offset) else {
            break;
        };
        let t = next.trim();
        if let Some(rest) = t.strip_prefix("l.") {
            let after_num = rest.trim_start_matches(|c: char| c.is_ascii_digit()).trim();
            if let Some(bs) = after_num.rfind('\\') {
                let cmd: String = after_num[bs..]
                    .chars()
                    .take_while(|c| *c == '\\' || c.is_ascii_alphabetic() || *c == '@')
                    .collect();
                if cmd.len() > 1 {
                    return Some(cmd);
                }
            }
        }
    }
    None
}

fn build_fix(rule: &LogRule, line_text: &str) -> Option<FixAction> {
    let kind = rule.fix_kind.as_deref()?;
    match kind {
        "guard_pdftex_unicode" => Some(FixAction {
            kind: kind.to_string(),
            label: "Guard for Tectonic".to_string(),
            target: None,
            replacement: None,
        }),
        "lowercase_package" => {
            let file_name = extract_between(line_text, "File `", ".sty' not found")?;
            let lower = file_name.to_ascii_lowercase();
            if lower != file_name {
                Some(FixAction {
                    kind: kind.to_string(),
                    label: format!("Change to {lower}"),
                    target: Some(file_name),
                    replacement: Some(lower),
                })
            } else {
                None
            }
        }
        "fix_end_env" => {
            let expected = extract_between(line_text, "\\begin{", "}")?;
            let found = extract_between(line_text, "ended by \\end{", "}")?;
            if expected != found && !expected.is_empty() && !found.is_empty() {
                Some(FixAction {
                    kind: kind.to_string(),
                    label: format!("Change to \\end{{{expected}}}"),
                    target: Some(found),
                    replacement: Some(expected),
                })
            } else {
                None
            }
        }
        "escape_ampersand" => Some(FixAction {
            kind: kind.to_string(),
            label: "Escape as \\&".to_string(),
            target: Some("&".to_string()),
            replacement: Some(r"\&".to_string()),
        }),
        _ => None,
    }
}

fn build_detail(rule: &LogRule, lines: &[&str], index: usize) -> String {
    let line = lines[index].trim();
    match rule.id.as_str() {
        "missing_sty_package" => {
            if let Some(name) = extract_between(line, "File `", "' not found") {
                return format!("Package file `{name}` was not found.");
            }
        }
        "missing_cls_class" | "missing_image_file" => {
            if let Some(name) = extract_between(line, "File `", "' not found") {
                return format!("File `{name}` was not found.");
            }
        }
        "mismatched_end_env" => {
            if let (Some(a), Some(b)) = (
                extract_between(line, "\\begin{", "}"),
                extract_between(line, "ended by \\end{", "}"),
            ) {
                return format!("\\begin{{{a}}} was closed by \\end{{{b}}}.");
            }
        }
        "undefined_environment" => {
            if let Some(env) = extract_between(line, "Environment ", " undefined") {
                return format!("Environment `{env}` is not defined.");
            }
        }
        "undefined_control_sequence" => {
            if let Some(cmd) = extract_control_sequence_hint(lines, index) {
                return format!("Unknown command `{cmd}`.");
            }
        }
        "undefined_citation" => {
            if let Some(key) = extract_between(line, "Citation `", "'") {
                return format!("Citation key `{key}` was not found.");
            }
        }
        "undefined_reference" => {
            if let Some(key) = extract_between(line, "Reference `", "'") {
                return format!("Reference key `{key}` has no matching \\label.");
            }
        }
        "multiply_defined_label" => {
            if let Some(key) = extract_between(line, "Label `", "'") {
                return format!("Label `{key}` is defined more than once.");
            }
        }
        "overfull_hbox" => {
            if let Some(pt) = extract_between(line, "(", " too wide)") {
                return format!("Line extends {pt} past the right margin.");
            }
        }
        _ => {}
    }

    line.trim_start_matches("! ")
        .trim_start_matches("error: ")
        .to_string()
}

pub fn parse_log_cards(raw_log: &str, default_entry: Option<&str>) -> Vec<LogCard> {
    let rules = loaded_rules();
    let lines: Vec<&str> = raw_log.lines().collect();
    let mut file_stack: Vec<String> = Vec::new();
    let mut cards: Vec<LogCard> = Vec::new();
    let mut seen: HashSet<(String, Option<String>, Option<u32>, String)> = HashSet::new();

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("Fontconfig error:")
            || trimmed.starts_with("note: ")
        {
            continue;
        }

        let (tectonic_file, tectonic_line) = extract_tectonic_file_line(trimmed);
        update_file_stack(trimmed, &mut file_stack);

        // For TeX "! ..." errors, include the immediately following l.<n> line so rules
        // like \pdfglyphtounicode match both Tectonic summaries and raw XeTeX logs.
        let match_window = if trimmed.starts_with('!') {
            let mut buf = trimmed.to_string();
            for offset in 1..=2 {
                if let Some(next) = lines.get(idx + offset) {
                    let nt = next.trim();
                    if nt.starts_with("l.") {
                        buf.push('\n');
                        buf.push_str(nt);
                    }
                }
            }
            buf
        } else {
            trimmed.to_string()
        };

        for rule in rules {
            let matches = rule
                .patterns
                .iter()
                .all(|pat| match_window.contains(pat.as_str()));
            if !matches {
                continue;
            }

            let detail = build_detail(rule, &lines, idx);
            let file = tectonic_file
                .clone()
                .or_else(|| file_stack.last().cloned())
                .or_else(|| default_entry.map(|s| s.to_string()));
            let line_no = tectonic_line.or_else(|| find_nearby_line_number(&lines, idx));
            let fix = build_fix(rule, trimmed);

            let key = (rule.id.clone(), file.clone(), line_no, detail.clone());
            // Also collapse duplicates that lack a line number when the same rule/detail already has one.
            let already_with_line = line_no.is_none()
                && cards.iter().any(|c| c.rule_id == rule.id && c.detail == detail);
            if already_with_line || !seen.insert(key) {
                break;
            }

            // If this new card has a line number, drop any earlier line-less twin of the same error.
            if line_no.is_some() {
                cards.retain(|c| !(c.rule_id == rule.id && c.detail == detail && c.line.is_none()));
            }

            cards.push(LogCard {
                rule_id: rule.id.clone(),
                severity: rule.severity,
                title: rule.title.clone(),
                detail,
                explanation: rule.explanation.clone(),
                suggestion: rule.suggestion.clone(),
                file,
                line: line_no,
                fix,
            });
            break;
        }
    }

    cards.sort_by_key(|c| match c.severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    });
    cards
}

#[tauri::command]
pub fn parse_compile_log(raw_log: String, entry_path: Option<String>) -> Vec<LogCard> {
    parse_log_cards(&raw_log, entry_path.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_at_least_25_valid_rules() {
        assert!(rule_count() >= 25, "Expected >= 25 rules, got {}", rule_count());
    }

    #[test]
    fn ignores_fontconfig_noise_and_notes() {
        let log = "\
note: \"version 2\" Tectonic command-line interface activated\n\
note: downloading hyperref.sty\n\
Fontconfig error: Cannot load default config file: No such file: (null)\n\
";
        assert!(parse_log_cards(log, Some("main.tex")).is_empty());
    }

    #[test]
    fn parses_real_tectonic_titlesec_typo_and_deduplicates() {
        let log = "\
error: main.tex:6: ! LaTeX Error: File `titleseC.sty' not found.\n\
(main.tex\n\
! ! LaTeX Error: File `titleseC.sty' not found..\n\
l.6 \\usepackage\n\
               {marvosym}\n\
";
        let cards = parse_log_cards(log, Some("main.tex"));
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0].rule_id, "missing_sty_package");
        assert_eq!(cards[0].line, Some(6));
        assert_eq!(cards[0].file.as_deref(), Some("main.tex"));
        let fix = cards[0].fix.as_ref().expect("case fix");
        assert_eq!(fix.kind, "lowercase_package");
        assert_eq!(fix.replacement.as_deref(), Some("titlesec"));
    }

    #[test]
    fn detects_pdftex_unicode_and_mismatched_end_and_ampersand() {
        let log = "\
(main.tex\n\
! Undefined control sequence.\n\
l.7 \\pdfglyphtounicode\n\
! LaTeX Error: \\begin{itemize} on input line 12 ended by \\end{enumerate}.\n\
! Misplaced alignment tab character &.\n\
l.19 Research & Development\n\
! Missing $ inserted.\n\
l.22 x_1 + y_2\n\
LaTeX Warning: Citation `knuth1984' on page 1 undefined on input line 25.\n\
Overfull \\hbox (14.2pt too wide) in paragraph at lines 30--33\n\
";
        let cards = parse_log_cards(log, Some("main.tex"));
        let ids: Vec<&str> = cards.iter().map(|c| c.rule_id.as_str()).collect();
        assert!(ids.contains(&"pdftex_unicode_primitive"));
        assert!(ids.contains(&"mismatched_end_env"));
        assert!(ids.contains(&"misplaced_alignment_tab"));
        assert!(ids.contains(&"missing_dollar"));
        assert!(ids.contains(&"undefined_citation"));
        assert!(ids.contains(&"overfull_hbox"));

        let env_card = cards.iter().find(|c| c.rule_id == "mismatched_end_env").unwrap();
        assert_eq!(env_card.fix.as_ref().unwrap().replacement.as_deref(), Some("itemize"));
    }
}
