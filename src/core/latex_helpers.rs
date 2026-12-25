use crate::core::logparse::LogCard;
use std::collections::{BTreeMap, HashSet};

/// Returns true if the TeX source declares a \documentclass or \begin{document}
/// outside of comments (including multi-line \documentclass[...]{...}).
pub fn has_documentclass_or_begin(source: &str) -> bool {
    let uncommented: String = source
        .lines()
        .map(strip_tex_comment)
        .collect::<Vec<_>>()
        .join("\n");
    if let Some(pos) = uncommented.find("\\begin") {
        let rest = uncommented[pos..].replace([' ', '\t', '\r', '\n'], "");
        if rest.contains("\\begin{document}") {
            return true;
        }
    }
    let mut from = 0;
    while let Some(rel) = uncommented[from..].find("\\documentclass") {
        let after = from + rel + "\\documentclass".len();
        let rest = uncommented[after..].trim_start();
        if rest.starts_with('[') || rest.starts_with('{') {
            return true;
        }
        from = after;
    }
    false
}

pub fn strip_tex_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'%' {
            let mut slashes = 0usize;
            let mut j = i;
            while j > 0 && bytes[j - 1] == b'\\' {
                slashes += 1;
                j -= 1;
            }
            if slashes % 2 == 0 {
                return &line[..i];
            }
        }
    }
    line
}

pub fn choose_compile_target(
    explicit_entry: Option<&str>,
    active_path: Option<&str>,
    active_content: Option<&str>,
    current_entry: Option<&str>,
    tex_files: &[String],
) -> Option<String> {
    if let Some(exp) = explicit_entry {
        if !exp.is_empty() {
            return Some(exp.to_string());
        }
    }
    if let (Some(path), Some(content)) = (active_path, active_content) {
        if path.to_ascii_lowercase().ends_with(".tex") && has_documentclass_or_begin(content) {
            return Some(path.to_string());
        }
    }
    if let Some(cur) = current_entry {
        if !cur.is_empty() {
            return Some(cur.to_string());
        }
    }
    if let Some(main) = tex_files.iter().find(|p| p.eq_ignore_ascii_case("main.tex")) {
        return Some(main.clone());
    }
    if let Some(active) = active_path {
        if tex_files.iter().any(|p| p == active) {
            return Some(active.to_string());
        }
    }
    tex_files
        .iter()
        .find(|p| !p.contains('/'))
        .or_else(|| tex_files.first())
        .cloned()
}

pub fn guard_pdftex_unicode_lines(source: &str) -> (bool, String) {
    let eol = if source.contains("\r\n") { "\r\n" } else { "\n" };
    let mut if_depth = 0usize;
    let mut changed = false;
    let mut out = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("\\ifdefined\\pdfgentounicode") || trimmed.starts_with("\\ifpdf") {
            if_depth += 1;
            out.push(line.to_string());
            continue;
        }
        if trimmed == "\\fi" && if_depth > 0 {
            if_depth -= 1;
            out.push(line.to_string());
            continue;
        }
        let is_pdftex = !trimmed.starts_with('%')
            && ((trimmed.starts_with("\\input") && trimmed.contains("glyphtounicode"))
                || trimmed.starts_with("\\pdfgentounicode=1")
                || trimmed.starts_with("\\pdfgentounicode = 1"));
        if is_pdftex && if_depth == 0 {
            changed = true;
            out.push(format!("\\ifdefined\\pdfgentounicode {trimmed} \\fi"));
        } else {
            out.push(line.to_string());
        }
    }
    let mut joined = out.join(eol);
    if source.ends_with('\n') {
        joined.push_str(eol);
    }
    (changed, if changed { joined } else { source.to_string() })
}

#[derive(Debug, Clone)]
pub struct OutlineHeading {
    pub level: u8,
    pub kind: &'static str,
    pub title: String,
    pub line: usize,
}

pub fn extract_outline(source: &str) -> Vec<OutlineHeading> {
    let markers: &[(&str, u8, &'static str)] = &[
        ("\\chapter", 1, "chapter"),
        ("\\section", 1, "section"),
        ("\\subsection", 2, "subsection"),
        ("\\subsubsection", 3, "subsubsection"),
    ];
    let mut headings = Vec::new();
    for (idx, raw) in source.lines().enumerate() {
        let line = strip_tex_comment(raw).trim();
        for &(cmd, level, kind) in markers {
            if let Some(after) = line.strip_prefix(cmd) {
                let after = after.trim_start_matches('*').trim_start();
                if let Some(open) = after.find('{') {
                    let rest = &after[open + 1..];
                    if let Some(close) = rest.find('}') {
                        let title = rest[..close].trim().to_string();
                        if !title.is_empty() {
                            headings.push(OutlineHeading {
                                level,
                                kind,
                                title,
                                line: idx + 1,
                            });
                        }
                    }
                }
                break;
            }
        }
    }
    headings
}

pub fn scan_labels(tex_sources: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for src in tex_sources {
        for raw in src.lines() {
            let line = strip_tex_comment(raw);
            let mut from = 0;
            while let Some(pos) = line[from..].find("\\label{") {
                let start = from + pos + "\\label{".len();
                if let Some(end) = line[start..].find('}') {
                    let key = line[start..start + end].trim();
                    if !key.is_empty() && seen.insert(key.to_string()) {
                        out.push(key.to_string());
                    }
                    from = start + end + 1;
                } else {
                    break;
                }
            }
        }
    }
    out.sort();
    out
}

pub fn scan_bib_keys(bib_sources: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for src in bib_sources {
        for raw in src.lines() {
            let t = raw.trim();
            if t.starts_with('@') && !t.to_ascii_lowercase().starts_with("@comment") {
                if let Some(open) = t.find('{') {
                    if let Some(comma) = t[open + 1..].find(',') {
                        let key = t[open + 1..open + 1 + comma].trim();
                        if !key.is_empty() && seen.insert(key.to_string()) {
                            out.push(key.to_string());
                        }
                    }
                }
            }
        }
    }
    out.sort();
    out
}

pub fn apply_diagnostic_fix(source: &str, card: &LogCard) -> (bool, String, Option<String>) {
    let Some(fix) = &card.fix else {
        return (false, source.to_string(), Some("No automatic fix available for this diagnostic.".to_string()));
    };
    if fix.kind == "guard_pdftex_unicode" {
        let (changed, content) = guard_pdftex_unicode_lines(source);
        return if changed {
            (true, content, None)
        } else {
            (false, source.to_string(), Some("No unguarded pdfTeX unicode lines found.".to_string()))
        };
    }

    let Some(line_no) = card.line else {
        return (false, source.to_string(), Some("Diagnostic has no line number.".to_string()));
    };
    let eol = if source.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = source.lines().map(str::to_string).collect();
    let idx = line_no.saturating_sub(1) as usize;
    if idx >= lines.len() {
        return (false, source.to_string(), Some("Diagnostic line is past end of file.".to_string()));
    }

    let (Some(target), Some(replacement)) = (&fix.target, &fix.replacement) else {
        return (false, source.to_string(), Some("Fix action missing target/replacement.".to_string()));
    };

    let original_line = &lines[idx];
    let updated = match fix.kind.as_str() {
        "lowercase_package" => original_line.replace(target.as_str(), replacement.as_str()),
        "fix_end_env" => original_line.replace(&format!("\\end{{{target}}}"), &format!("\\end{{{replacement}}}")),
        "escape_ampersand" => {
            if original_line.contains(r"\&") {
                original_line.clone()
            } else {
                original_line.replace('&', r"\&")
            }
        }
        _ => original_line.clone(),
    };

    if updated == *original_line {
        return (false, source.to_string(), Some("Target text not found on the reported line.".to_string()));
    }
    lines[idx] = updated;
    let mut joined = lines.join(eol);
    if source.ends_with('\n') {
        joined.push_str(eol);
    }
    (true, joined, None)
}

pub fn escape_latex_cell(cell: &str) -> String {
    let mut out = String::with_capacity(cell.len());
    for ch in cell.chars() {
        match ch {
            '&' => out.push_str(r"\&"),
            '%' => out.push_str(r"\%"),
            '#' => out.push_str(r"\#"),
            '_' => out.push_str(r"\_"),
            '$' => out.push_str(r"\$"),
            other => out.push(other),
        }
    }
    out
}

pub fn build_booktabs_table(
    rows: &[Vec<String>],
    alignments: &[char],
    caption: &str,
    label: &str,
    header_row: bool,
) -> String {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let align_spec: String = (0..cols)
        .map(|i| alignments.get(i).copied().unwrap_or('l'))
        .collect();
    let mut lines = vec![
        "\\begin{table}[htbp]".to_string(),
        "  \\centering".to_string(),
        format!("  \\caption{{{}}}", if caption.trim().is_empty() { "Table caption." } else { caption.trim() }),
    ];
    if !label.trim().is_empty() {
        lines.push(format!("  \\label{{{}}}", label.trim()));
    }
    lines.push(format!("  \\begin{{tabular}}{{{align_spec}}}"));
    lines.push("    \\toprule".to_string());
    for (r_idx, row) in rows.iter().enumerate() {
        let mut cells = Vec::with_capacity(cols);
        for c in 0..cols {
            let val = row.get(c).map(|s| s.trim()).unwrap_or("");
            cells.push(escape_latex_cell(val));
        }
        lines.push(format!("    {} \\\\", cells.join(" & ")));
        if header_row && r_idx == 0 && rows.len() > 1 {
            lines.push("    \\midrule".to_string());
        }
    }
    lines.push("    \\bottomrule".to_string());
    lines.push("  \\end{tabular}".to_string());
    lines.push("\\end{table}".to_string());
    lines.join("\n")
}

pub fn parse_tsv_or_csv(raw: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let delim = if line.contains('\t') { '\t' } else { ',' };
        rows.push(line.split(delim).map(|c| c.trim().to_string()).collect());
    }
    rows
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TemplateId {
    Report,
    Paper,
    Resume,
}

pub fn generate_template_files(
    id: TemplateId,
    title: &str,
    author: &str,
    institution: &str,
) -> BTreeMap<String, String> {
    let t = if title.trim().is_empty() { "Untitled Document" } else { title.trim() };
    let a = if author.trim().is_empty() { "Author Name" } else { author.trim() };
    let inst = if institution.trim().is_empty() { "Department / University" } else { institution.trim() };
    let mut files = BTreeMap::new();

    match id {
        TemplateId::Report => {
            files.insert(
                "main.tex".to_string(),
                format!(
                    "\\documentclass[11pt,a4paper]{{report}}\n\
\\usepackage[margin=25mm]{{geometry}}\n\
\\usepackage{{amsmath,amssymb,booktabs,graphicx,hyperref}}\n\
\n\
\\title{{{t}}}\n\
\\author{{{a}\\\\{inst}}}\n\
\\date{{\\today}}\n\
\n\
\\begin{{document}}\n\
\\maketitle\n\
\\tableofcontents\n\
\n\
\\chapter{{Introduction}}\n\
Write your project background and objectives here. See Table~\\ref{{tab:summary}}.\n\
\n\
\\begin{{table}}[htbp]\n\
  \\centering\n\
  \\caption{{Project milestones.}}\n\
  \\label{{tab:summary}}\n\
  \\begin{{tabular}}{{lcc}}\n\
    \\toprule\n\
    Phase & Target & Status \\\\\n\
    \\midrule\n\
    Design & Week 2 & Complete \\\\\n\
    Implementation & Week 6 & In progress \\\\\n\
    \\bottomrule\n\
  \\end{{tabular}}\n\
\\end{{table}}\n\
\n\
\\chapter{{Conclusion}}\n\
Summarize your findings and future work.\n\
\\end{{document}}\n"
                ),
            );
        }
        TemplateId::Paper => {
            files.insert(
                "main.tex".to_string(),
                format!(
                    "\\documentclass[10pt,twocolumn]{{article}}\n\
\\usepackage[margin=19mm]{{geometry}}\n\
\\usepackage{{amsmath,amssymb,booktabs,graphicx,hyperref}}\n\
\n\
\\title{{{t}}}\n\
\\author{{{a} \\\\ {inst}}}\n\
\\date{{}}\n\
\n\
\\begin{{document}}\n\
\\maketitle\n\
\n\
\\begin{{abstract}}\n\
A concise summary of the problem, method, and key results.\n\
\\end{{abstract}}\n\
\n\
\\section{{Introduction}}\n\
State the motivation and main contributions of your paper.\n\
\n\
\\section{{Method}}\n\
Describe your formulation:\n\
\\begin{{equation}}\n\
  \\mathcal{{L}}(\\theta) = \\frac{{1}}{{N}} \\sum_{{i=1}}^{{N}} (y_i - \\hat{{y}}_i)^2\n\
\\end{{equation}}\n\
\n\
\\section{{Results and Discussion}}\n\
Present evaluation metrics and comparisons with citations~\\cite{{sample2026}}.\n\
\n\
\\bibliographystyle{{plain}}\n\
\\bibliography{{refs}}\n\
\\end{{document}}\n"
                ),
            );
            files.insert(
                "refs.bib".to_string(),
                format!(
                    "@article{{sample2026,\n  author  = {{{a}}},\n  title   = {{{t}}},\n  journal = {{Journal of Clear Writing}},\n  year    = {{2026}}\n}}\n"
                ),
            );
        }
        TemplateId::Resume => {
            files.insert(
                "main.tex".to_string(),
                format!(
                    "\\documentclass[10pt,a4paper]{{article}}\n\
\\usepackage[margin=16mm]{{geometry}}\n\
\\usepackage{{enumitem,hyperref}}\n\
\\pagestyle{{empty}}\n\
\\setlength{{\\parindent}}{{0pt}}\n\
\n\
\\begin{{document}}\n\
{{\\LARGE \\textbf{{{a}}}}}\\\\[2pt]\n\
{inst} \\textbar\\ email@example.com \\textbar\\ github.com/username\n\
\n\
\\section*{{Education}}\n\
\\textbf{{{inst}}} \\hfill 2022--2026\\\\\n\
B.Tech in Computer Science\n\
\n\
\\section*{{Projects}}\n\
\\textbf{{{t}}}\n\
\\begin{{itemize}}[noitemsep,topsep=2pt]\n\
  \\item Built a local-first desktop LaTeX proofing studio in pure Rust.\n\
  \\item Added automated pre-flight checks and SyncTeX navigation.\n\
\\end{{itemize}}\n\
\n\
\\section*{{Skills}}\n\
Rust, LaTeX, Systems Programming, Git\n\
\\end{{document}}\n"
                ),
            );
        }
    }
    files
}

pub const LATEX_COMMANDS: &[&str] = &[
    "\\section", "\\subsection", "\\subsubsection", "\\chapter", "\\paragraph",
    "\\textbf", "\\textit", "\\underline", "\\emph", "\\texttt",
    "\\begin{document}", "\\begin{figure}", "\\begin{table}", "\\begin{tabular}",
    "\\begin{equation}", "\\begin{align}", "\\begin{itemize}", "\\begin{enumerate}",
    "\\usepackage", "\\includegraphics", "\\caption", "\\label", "\\ref", "\\cite",
    "\\toprule", "\\midrule", "\\bottomrule", "\\multirow", "\\frac", "\\sum", "\\int",
    "\\input", "\\include", "\\bibliography", "\\bibliographystyle",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_multiline_and_begin_document_standalone_files() {
        assert!(has_documentclass_or_begin("\\documentclass[\n  12pt\n]{report}"));
        assert!(has_documentclass_or_begin("% \\documentclass{article}\n\\begin{document}\nHi\\end{document}"));
        assert!(!has_documentclass_or_begin("% \\documentclass{article}\n\\section{Chapter}"));
    }

    #[test]
    fn builds_booktabs_table_and_escapes_special_chars() {
        let rows = parse_tsv_or_csv("Item\tCost\nR&D\t50%");
        let tex = build_booktabs_table(&rows, &['l', 'r'], "Budget", "tab:b", true);
        assert!(tex.contains("\\toprule"));
        assert!(tex.contains("R\\&D & 50\\%"));
        assert!(tex.contains("\\midrule"));
        assert!(tex.contains("\\bottomrule"));
    }

    #[test]
    fn extracts_outline_labels_and_bib_keys() {
        let tex = "\\section{Intro}\n\\label{sec:intro}\n\\subsection{Scope}\n";
        let outline = extract_outline(tex);
        assert_eq!(outline.len(), 2);
        assert_eq!(outline[0].title, "Intro");
        assert_eq!(scan_labels(&[tex.to_string()]), vec!["sec:intro"]);
        assert_eq!(
            scan_bib_keys(&["@article{smith2024,\n  title={Hi}\n}".to_string()]),
            vec!["smith2024"]
        );
    }

    #[test]
    fn guards_pdftex_unicode_idempotently() {
        let src = "\\input{glyphtounicode}\n\\pdfgentounicode=1\n";
        let (changed, out) = guard_pdftex_unicode_lines(src);
        assert!(changed);
        assert!(out.contains("\\ifdefined\\pdfgentounicode \\input{glyphtounicode} \\fi"));
        assert!(!guard_pdftex_unicode_lines(&out).0);
    }
}
