use crate::core::latex_helpers::strip_tex_comment;
use crate::core::project::resolve_within_root;
use flate2::read::ZlibDecoder;
use hayro::hayro_syntax::Pdf;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtsSeverity {
    High,
    Medium,
    Low,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtsCategory {
    pub name: &'static str,
    pub score: u32,
    pub max_score: u32,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtsIssue {
    pub severity: AtsSeverity,
    pub title: String,
    pub detail: String,
    pub points_hint: &'static str,
    pub line: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfAudit {
    pub pages: u32,
    pub width_pt: u32,
    pub height_pt: u32,
    pub standard_paper: bool,
    pub has_text_layer: bool,
    pub has_unicode_map: bool,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtsReport {
    pub score: u32,
    pub grade: &'static str,
    pub verdict: &'static str,
    pub word_count: usize,
    pub bullet_count: usize,
    pub strong_verb_bullets: usize,
    pub quantified_bullets: usize,
    pub pdf_pages: Option<u32>,
    pub pdf_has_unicode_map: Option<bool>,
    pub pdf_has_text_stream: Option<bool>,
    pub has_date_ranges: bool,
    pub elapsed_us: u64,
    pub categories: Vec<AtsCategory>,
    pub issues: Vec<AtsIssue>,
    pub sections_found: Vec<String>,
    pub sections_missing: Vec<&'static str>,
    pub matched_keywords: Vec<String>,
    pub missing_keywords: Vec<String>,
    pub jd_match_pct: Option<u32>,
}

impl AtsReport {
    pub fn to_plain_summary(&self) -> String {
        let mut out = format!(
            "Setlo ATS Report — Score: {}/100 ({}) — {}\n",
            self.score, self.grade, self.verdict
        );
        out.push_str(&format!(
            "Words: {} | Bullets: {} ({} strong verbs, {} quantified) | Scan: {:.2} ms\n",
            self.word_count,
            self.bullet_count,
            self.strong_verb_bullets,
            self.quantified_bullets,
            self.elapsed_us as f64 / 1000.0
        ));
        if let Some(p) = self.pdf_pages {
            out.push_str(&format!("Compiled PDF pages: {p}\n"));
        }
        out.push_str("\nCategories:\n");
        for c in &self.categories {
            out.push_str(&format!("- {}: {}/{} ({})\n", c.name, c.score, c.max_score, c.summary));
        }
        if let Some(pct) = self.jd_match_pct {
            out.push_str(&format!("\nJD Keyword Match: {pct}%\n"));
            if !self.missing_keywords.is_empty() {
                out.push_str(&format!("Missing: {}\n", self.missing_keywords.join(", ")));
            }
        }
        if !self.issues.is_empty() {
            out.push_str("\nActionable Fixes:\n");
            for issue in &self.issues {
                let loc = issue.line.map(|l| format!(" (line {l})")).unwrap_or_default();
                out.push_str(&format!(
                    "- [{:?}] {}{loc}: {}\n",
                    issue.severity, issue.title, issue.detail
                ));
            }
        }
        out
    }
}

// Strictly sorted unique slices for zero-allocation O(log N) binary_search lookups.
const STRONG_VERBS: &[&str] = &[
    "accelerated", "achieved", "analyzed", "architected", "automated", "benchmarked", "boosted",
    "built", "centralized", "collaborated", "compiled", "consolidated", "constructed",
    "coordinated", "crafted", "created", "cut", "debugged", "decreased", "delivered", "deployed",
    "designed", "developed", "devised", "directed", "documented", "drove", "eliminated",
    "enabled", "engineered", "enhanced", "established", "evaluated", "executed", "expanded",
    "expedited", "extracted", "fixed", "forecasted", "formulated", "founded", "generated",
    "grew", "hardened", "identified", "implemented", "improved", "increased", "indexed",
    "initiated", "integrated", "introduced", "investigated", "launched", "led", "lowered",
    "maintained", "managed", "mapped", "mentored", "migrated", "minimized", "modeled",
    "modernized", "monitored", "negotiated", "operated", "optimized", "orchestrated", "organized",
    "overhauled", "owned", "packaged", "parsed", "partnered", "patched", "performed", "piloted",
    "pioneered", "planned", "presented", "prioritized", "processed", "produced", "programmed",
    "prototyped", "provisioned", "published", "quantified", "raised", "rebuilt", "reconciled",
    "redesigned", "reduced", "refactored", "refined", "regulated", "released", "removed",
    "repaired", "replaced", "researched", "resolved", "restored", "restructured", "revamped",
    "reviewed", "rewrote", "scaled", "scheduled", "secured", "shipped", "simplified", "simulated",
    "solved", "spearheaded", "standardized", "streamlined", "strengthened", "structured",
    "supervised", "supported", "synthesized", "tested", "tracked", "trained", "transformed",
    "trimmed", "troubleshot", "tuned", "unified", "upgraded", "validated", "verified", "wrote",
];

const STOPWORDS: &[&str] = &[
    "a", "ability", "able", "about", "across", "activities", "all", "also", "an", "and", "any",
    "apply", "are", "as", "assist", "at", "bachelor", "based", "be", "benefits", "best", "bonus",
    "both", "build", "building", "business", "but", "by", "can", "candidate", "certifications",
    "client", "clients", "codebases", "collaborate", "collaborative", "company", "complex",
    "contributing", "create", "cross-functional", "customer", "customers", "day", "degree",
    "deliver", "demonstrate", "demonstrated", "designing", "develop", "developing", "diverse",
    "do", "driven", "each", "effective", "emerging", "end", "ensure", "environment", "environments",
    "equal", "etc", "every", "evolving", "excellent", "experience", "experienced", "familiarity",
    "fast", "field", "following", "for", "from", "full", "functional", "fundamentals", "get",
    "global", "good", "great", "growing", "hackathons", "hands", "has", "have", "help", "high",
    "highly", "how", "hybrid", "ideal", "impact", "in", "including", "individual", "industry",
    "innovative", "internships", "into", "is", "it", "its", "job", "join", "just", "knowledge",
    "learn", "learning", "level", "like", "looking", "maintenance", "make", "making", "manage",
    "many", "masters", "may", "meet", "mentors", "minimum", "modules", "more", "most", "must",
    "need", "needs", "network", "new", "nice", "not", "of", "office", "on", "one", "onsite",
    "opportunity", "or", "other", "our", "out", "over", "own", "paced", "part", "participate",
    "peers", "people", "per", "phd", "please", "plus", "position", "practices", "preferred",
    "problem", "problems", "product", "products", "proficiency", "proficient", "profile",
    "program", "programs", "project", "projects", "proven", "qualifications", "quality", "related",
    "relevant", "remote", "required", "requirements", "responsibilities", "role", "salary", "same",
    "scale", "self", "self-learning", "senior", "sharing", "should", "similar", "skill", "skills",
    "solid", "solutions", "solving", "some", "stakeholders", "strong", "successful", "such",
    "support", "sustainable", "team", "teams", "technical", "technologies", "technology", "than",
    "that", "the", "their", "them", "then", "there", "these", "they", "this", "through", "time",
    "to", "tools", "understand", "understanding", "up", "us", "use", "used", "using", "various",
    "verbal", "very", "via", "was", "we", "well", "were", "what", "when", "where", "which", "who",
    "why", "will", "with", "within", "without", "work", "working", "world", "would", "written",
    "year", "years", "you", "youll", "your",
];

const WEAK_OPENERS: &[&str] = &[
    "responsible for",
    "worked on",
    "helped with",
    "helped to",
    "helped ",
    "assisted with",
    "assisted in",
    "tasked with",
    "duties included",
    "involved in",
    "participated in",
];

const MULTI_WORD_TECH: &[&str] = &[
    "sap hana",
    "sap ui5",
    "power bi",
    "ms excel",
    "machine learning",
    "deep learning",
    "distributed systems",
    "system design",
    "rest api",
    "rest apis",
    "unit testing",
    "integration testing",
    "react native",
    "spring boot",
    "google cloud",
    "data structures",
    "computer vision",
    "natural language processing",
    "object oriented",
    "object-oriented programming",
    "event driven",
    "ci/cd",
];

const CORE_TECH_FOR_XCHECK: &[(&str, &str)] = &[
    ("java", "Java"),
    ("python", "Python"),
    ("rust", "Rust"),
    ("c++", "C++"),
    ("c#", "C#"),
    ("javascript", "JavaScript"),
    ("typescript", "TypeScript"),
    ("node.js", "Node.js"),
    ("react", "React"),
    ("next.js", "Next.js"),
    ("sql", "SQL"),
    ("postgresql", "PostgreSQL"),
    ("mysql", "MySQL"),
    ("mongodb", "MongoDB"),
    ("docker", "Docker"),
    ("kubernetes", "Kubernetes"),
    ("aws", "AWS"),
    ("azure", "Azure"),
    ("gcp", "GCP"),
    ("abap", "ABAP"),
    ("sap hana", "SAP HANA"),
    ("ui5", "UI5"),
    ("capm", "CAPM"),
    ("tensorrt", "TensorRT"),
    ("pytorch", "PyTorch"),
    ("tensorflow", "TensorFlow"),
];

fn bytes_contains(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    let first = needle[0];
    let limit = haystack.len() - needle.len() + 1;
    let mut i = 0usize;
    while i < limit {
        if haystack[i] == first && &haystack[i..i + needle.len()] == needle {
            return true;
        }
        i += 1;
    }
    false
}

fn find_bytes(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from + needle.len() > haystack.len() {
        return None;
    }
    let first = needle[0];
    let limit = haystack.len() - needle.len() + 1;
    let mut i = from;
    while i < limit {
        if haystack[i] == first && &haystack[i..i + needle.len()] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Counts uncompressed `/Type /Page` markers as a fallback if `hayro` parsing fails.
pub fn count_pdf_pages_raw(pdf_bytes: &[u8]) -> u32 {
    let needle = b"/Type";
    let mut count = 0u32;
    let mut i = 0usize;
    let limit = pdf_bytes.len().saturating_sub(needle.len());
    while i <= limit {
        if pdf_bytes[i] == b'/' && &pdf_bytes[i..i + 5] == needle {
            let mut j = i + 5;
            while j < pdf_bytes.len() && matches!(pdf_bytes[j], b' ' | b'\t' | b'\r' | b'\n') {
                j += 1;
            }
            if j + 5 <= pdf_bytes.len() && &pdf_bytes[j..j + 5] == b"/Page" {
                let next = pdf_bytes.get(j + 5).copied();
                if !matches!(next, Some(b's' | b'L' | b'M' | b'N')) {
                    count += 1;
                }
                i = j + 5;
                continue;
            }
        }
        i += 1;
    }
    count
}

fn check_stream_text_markers(data: &[u8], has_text: &mut bool, has_uni: &mut bool) {
    if !*has_uni {
        if bytes_contains(data, b"/ToUnicode")
            || bytes_contains(data, b"/CIDFontType")
            || bytes_contains(data, b"/Identity-H")
            || bytes_contains(data, b"/BaseFont")
        {
            *has_uni = true;
        }
    }
    if !*has_text {
        if bytes_contains(data, b"/Font")
            || bytes_contains(data, b" Tj")
            || bytes_contains(data, b" TJ")
            || bytes_contains(data, b"]TJ")
            || (bytes_contains(data, b"BT") && bytes_contains(data, b"ET"))
        {
            *has_text = true;
        }
    }
}

/// Accurately inspects real PDFs including PDF 1.5+ compressed `/ObjStm` & `/FlateDecode`
/// streams (like Tectonic / `xdvipdfmx` output) in under ~1–2 ms using `hayro` + `flate2`.
pub fn inspect_pdf_bytes(pdf_bytes: &[u8]) -> PdfAudit {
    let mut has_text = false;
    let mut has_uni = false;
    check_stream_text_markers(pdf_bytes, &mut has_text, &mut has_uni);

    // Inflate compressed FlateDecode streams (stopping immediately once both flags confirm).
    let mut cursor = 0usize;
    let mut inflated_count = 0usize;
    let mut buf = Vec::with_capacity(16 * 1024);
    while (!has_text || !has_uni) && inflated_count < 40 {
        let Some(s_pos) = find_bytes(pdf_bytes, b"stream", cursor) else {
            break;
        };
        let mut start = s_pos + 6;
        if pdf_bytes.get(start) == Some(&b'\r') {
            start += 1;
        }
        if pdf_bytes.get(start) == Some(&b'\n') {
            start += 1;
        } else {
            cursor = s_pos + 6;
            continue;
        }
        let Some(e_pos) = find_bytes(pdf_bytes, b"endstream", start) else {
            break;
        };
        let mut end = e_pos;
        while end > start && matches!(pdf_bytes[end - 1], b'\r' | b'\n') {
            end -= 1;
        }
        cursor = e_pos + 9;
        let dict_start = s_pos.saturating_sub(240);
        let dict_slice = &pdf_bytes[dict_start..s_pos];
        if bytes_contains(dict_slice, b"/FlateDecode") {
            inflated_count += 1;
            buf.clear();
            let mut dec = ZlibDecoder::new(&pdf_bytes[start..end]).take(128 * 1024);
            if dec.read_to_end(&mut buf).is_ok() && !buf.is_empty() {
                check_stream_text_markers(&buf, &mut has_text, &mut has_uni);
            }
        }
    }

    // Use hayro_syntax::Pdf for exact page count & page dimensions (handles /ObjStm 100%).
    let (pages, width_pt, height_pt) = match Pdf::new(Arc::new(pdf_bytes.to_vec())) {
        Ok(pdf) => {
            let pgs = pdf.pages();
            let n = pgs.len() as u32;
            if let Some(first) = pgs.first() {
                let (w, h) = first.render_dimensions();
                (n, w.round() as u32, h.round() as u32)
            } else {
                (n, 0, 0)
            }
        }
        Err(_) => (count_pdf_pages_raw(pdf_bytes), 0, 0),
    };

    // Standard A4 (595×842 pt) or US Letter (612×792 pt) ± 16 pt tolerance
    let is_a4 = (width_pt as i32 - 595).abs() <= 16 && (height_pt as i32 - 842).abs() <= 16;
    let is_letter = (width_pt as i32 - 612).abs() <= 16 && (height_pt as i32 - 792).abs() <= 16;
    let standard_paper = width_pt == 0 || is_a4 || is_letter;

    PdfAudit {
        pages,
        width_pt,
        height_pt,
        standard_paper,
        has_text_layer: has_text,
        has_unicode_map: has_uni,
        size_bytes: pdf_bytes.len(),
    }
}

/// Cycle-safe expansion of `\input{...}` and `\include{...}` within `project_root`.
pub fn expand_tex_inputs(root: &Path, entry_rel: &str, entry_source: &str) -> String {
    let mut visited = HashSet::new();
    visited.insert(entry_rel.replace('\\', "/"));
    expand_inputs_inner(root, entry_source, &mut visited, 0)
}

fn expand_inputs_inner(
    root: &Path,
    source: &str,
    visited: &mut HashSet<String>,
    depth: usize,
) -> String {
    if depth >= 4 {
        return source.to_string();
    }
    let mut out = String::with_capacity(source.len());
    for raw in source.lines() {
        let code = strip_tex_comment(raw);
        let trimmed = code.trim();
        let mut target_arg = None;
        for marker in ["\\input{", "\\include{"] {
            if let Some(pos) = trimmed.find(marker) {
                let rest = &trimmed[pos + marker.len()..];
                if let Some(end) = rest.find('}') {
                    let arg = rest[..end].trim();
                    if !arg.is_empty() && !arg.contains('#') {
                        target_arg = Some(arg.to_string());
                        break;
                    }
                }
            }
        }
        if let Some(arg) = target_arg {
            let rel = if arg.to_ascii_lowercase().ends_with(".tex") {
                arg
            } else {
                format!("{arg}.tex")
            };
            let norm = rel.replace('\\', "/");
            if visited.insert(norm.clone()) {
                if let Ok(resolved) = resolve_within_root(root, &norm) {
                    if let Ok(child) = fs::read_to_string(resolved) {
                        out.push_str(&expand_inputs_inner(root, &child, visited, depth + 1));
                        out.push('\n');
                        continue;
                    }
                }
            }
        }
        out.push_str(raw);
        out.push('\n');
    }
    out
}

fn skip_braced_group(chars: &[char], i: &mut usize) {
    if *i >= chars.len() || chars[*i] != '{' {
        return;
    }
    let mut depth = 0usize;
    while *i < chars.len() {
        if chars[*i] == '{' {
            depth += 1;
        } else if chars[*i] == '}' {
            depth -= 1;
            if depth == 0 {
                *i += 1;
                return;
            }
        }
        *i += 1;
    }
}

fn skip_bracket_group(chars: &[char], i: &mut usize) {
    if *i >= chars.len() || chars[*i] != '[' {
        return;
    }
    while *i < chars.len() && chars[*i] != ']' {
        *i += 1;
    }
    if *i < chars.len() {
        *i += 1;
    }
}

fn strip_latex_line_into(line: &str, out: &mut String) {
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\\' {
            i += 1;
            if i < chars.len() && !chars[i].is_ascii_alphabetic() {
                let sym = chars[i];
                if matches!(sym, '%' | '&' | '$' | '_' | '#' | '{' | '}') {
                    out.push(sym);
                } else {
                    out.push(' ');
                }
                i += 1;
                continue;
            }
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphabetic() || chars[i] == '@') {
                i += 1;
            }
            let cmd: String = chars[start..i].iter().collect();
            if i < chars.len() && chars[i] == '*' {
                i += 1;
            }
            if cmd == "href" {
                skip_bracket_group(&chars, &mut i);
                let url_start = i;
                skip_braced_group(&chars, &mut i);
                let url_end = i;
                if i < chars.len() && chars[i] == '{' {
                    let lbl_start = i + 1;
                    skip_braced_group(&chars, &mut i);
                    let lbl_end = i.saturating_sub(1);
                    if lbl_end > lbl_start {
                        out.push(' ');
                        let lbl_slice: String = chars[lbl_start..lbl_end].iter().collect();
                        strip_latex_line_into(&lbl_slice, out);
                        out.push(' ');
                        continue;
                    }
                }
                if url_end > url_start + 1 {
                    let url_slice: String = chars[url_start + 1..url_end - 1].iter().collect();
                    out.push(' ');
                    out.push_str(&url_slice);
                    out.push(' ');
                }
                continue;
            }
            if matches!(
                cmd.as_str(),
                "usepackage" | "documentclass" | "begin" | "end" | "vspace" | "hspace"
                    | "setlength" | "pagestyle" | "includegraphics" | "geometry" | "item"
                    | "hfill" | "quad" | "qquad" | "smallskip" | "medskip" | "bigskip"
                    | "noindent" | "centering" | "raggedright" | "label" | "color"
                    | "textcolor" | "fontsize" | "selectfont" | "scshape" | "small"
                    | "large" | "Large" | "LARGE" | "Huge" | "normalfont" | "resumeSubHeadingListStart"
                    | "resumeSubHeadingListEnd" | "resumeItemListStart" | "resumeItemListEnd"
            ) {
                skip_bracket_group(&chars, &mut i);
                if matches!(
                    cmd.as_str(),
                    "usepackage" | "documentclass" | "begin" | "end" | "vspace" | "hspace"
                        | "setlength" | "pagestyle" | "includegraphics" | "geometry"
                        | "label" | "color"
                ) {
                    skip_braced_group(&chars, &mut i);
                }
                out.push(' ');
                continue;
            }
            if cmd == "textbar" {
                out.push('|');
                continue;
            }
            out.push(' ');
        } else if matches!(ch, '{' | '}' | '$' | '~') {
            out.push(' ');
            i += 1;
        } else {
            out.push(ch);
            i += 1;
        }
    }
}

pub fn latex_to_plain_text(tex: &str) -> String {
    let in_doc = tex
        .find("\\begin{document}")
        .map(|p| &tex[p + "\\begin{document}".len()..])
        .unwrap_or(tex);
    let trimmed_doc = in_doc.split("\\end{document}").next().unwrap_or(in_doc);

    let mut body = String::with_capacity(trimmed_doc.len());
    for raw in trimmed_doc.lines() {
        let line = strip_tex_comment(raw);
        let trim = line.trim();
        if trim.starts_with("\\newcommand")
            || trim.starts_with("\\renewcommand")
            || trim.starts_with("\\definecolor")
            || trim.starts_with("\\titleformat")
            || trim.starts_with("\\setlength")
            || trim.starts_with("\\pdfgentounicode")
            || trim.starts_with("\\urlstyle")
            || trim.starts_with("\\pagestyle")
        {
            continue;
        }
        strip_latex_line_into(line, &mut body);
        body.push('\n');
    }
    body
}

struct BulletInfo {
    line: usize,
    plain: String,
    words: usize,
}

fn read_braced_arg(s: &str) -> Option<(String, usize)> {
    let bytes = s.as_bytes();
    if bytes.first().copied() != Some(b'{') {
        return None;
    }
    let mut depth = 0usize;
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth -= 1;
            if depth == 0 {
                return Some((s[1..idx].to_string(), idx + 1));
            }
        }
    }
    None
}

fn section_kind_of(title: &str) -> &'static str {
    let l = title.to_ascii_lowercase();
    if l.contains("skill") || l.contains("technolog") || l.contains("tech stack") || l.contains("competenc") {
        "skills"
    } else if l.contains("education") || l.contains("academic") {
        "education"
    } else if l.contains("summary") || l.contains("objective") || l.contains("profile") {
        "summary"
    } else if l.contains("experience") || l.contains("employment") || l.contains("internship") || l.contains("work") {
        "experience"
    } else if l.contains("project") {
        "projects"
    } else if l.contains("certif") {
        "certs"
    } else {
        "other"
    }
}

/// Extracts achievement bullets ONLY from non-Skills, non-Education sections
/// (so `\item` blocks inside Technical Skills don't distort action-verb/metric scores!).
fn extract_achievement_bullets(tex: &str) -> Vec<BulletInfo> {
    let mut bullets = Vec::new();
    let mut cur_line: Option<usize> = None;
    let mut cur_section = "other";
    let mut buf = String::new();

    let flush = |cur_line: &mut Option<usize>, buf: &mut String, out: &mut Vec<BulletInfo>| {
        if let Some(ln) = cur_line.take() {
            let mut stripped = String::with_capacity(buf.len());
            strip_latex_line_into(buf, &mut stripped);
            let plain = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
            if !plain.is_empty() {
                let words = plain.split_whitespace().count();
                out.push(BulletInfo { line: ln, plain, words });
            }
        }
        buf.clear();
    };

    let lines: Vec<&str> = tex.lines().collect();
    let mut idx = 0usize;
    while idx < lines.len() {
        let line_no = idx + 1;
        let line = strip_tex_comment(lines[idx]);
        let trimmed = line.trim();

        // Track active section heading
        let mut updated_sec = None;
        for marker in ["\\section*{", "\\section{", "\\cvsection{", "\\resheading{"] {
            if let Some(pos) = trimmed.find(marker) {
                let start = pos + marker.len();
                if let Some((inner, _)) = read_braced_arg(&trimmed[start - 1..]) {
                    updated_sec = Some(section_kind_of(&inner));
                    break;
                }
            }
        }
        if updated_sec.is_none() && trimmed.starts_with("\\textbf{") && trimmed.ends_with('}') {
            if let Some((inner, len)) = read_braced_arg(&trimmed["\\textbf".len()..]) {
                if len == trimmed.len() - "\\textbf".len()
                    && inner.len() <= 28
                    && inner.chars().all(|c| c.is_ascii_uppercase() || c == ' ' || c == '&')
                {
                    updated_sec = Some(section_kind_of(&inner));
                }
            }
        }
        if let Some(sec) = updated_sec {
            flush(&mut cur_line, &mut buf, &mut bullets);
            cur_section = sec;
            idx += 1;
            continue;
        }

        let skip_bullets = matches!(cur_section, "skills" | "education" | "summary" | "certs");
        if skip_bullets {
            idx += 1;
            continue;
        }

        // Jake's Resume \resumeItem{...} (multi-line safe)
        if let Some(pos) = line.find("\\resumeItem{") {
            flush(&mut cur_line, &mut buf, &mut bullets);
            let mut joined = line[pos + "\\resumeItem".len()..].to_string();
            let mut look = idx;
            let mut parsed = read_braced_arg(&joined);
            while parsed.is_none() && look + 1 < lines.len() && look - idx < 6 {
                look += 1;
                joined.push(' ');
                joined.push_str(strip_tex_comment(lines[look]));
                parsed = read_braced_arg(&joined);
            }
            if let Some((inner, _)) = parsed {
                let mut stripped = String::with_capacity(inner.len());
                strip_latex_line_into(&inner, &mut stripped);
                let plain = stripped.split_whitespace().collect::<Vec<_>>().join(" ");
                if !plain.is_empty() {
                    bullets.push(BulletInfo {
                        line: line_no,
                        words: plain.split_whitespace().count(),
                        plain,
                    });
                }
                idx = look + 1;
                continue;
            }
        }

        // Standard \item ...
        if let Some(pos) = line.find("\\item") {
            let after = line[pos + 5..].chars().next();
            if after.is_none_or(|c| c.is_whitespace() || c == '[') {
                flush(&mut cur_line, &mut buf, &mut bullets);
                cur_line = Some(line_no);
                let mut rest = line[pos + 5..].trim_start();
                if rest.starts_with('[') {
                    if let Some(close) = rest.find(']') {
                        rest = &rest[close + 1..];
                    }
                }
                buf.push_str(rest);
                buf.push(' ');
                idx += 1;
                continue;
            }
        }

        if cur_line.is_some() {
            if trimmed.starts_with("\\end{itemize}")
                || trimmed.starts_with("\\end{enumerate}")
                || trimmed.starts_with("\\end{description}")
                || trimmed.starts_with("\\resumeSubHeadingListEnd")
                || trimmed.starts_with("\\resumeItemListEnd")
                || trimmed.starts_with("\\end{document}")
            {
                flush(&mut cur_line, &mut buf, &mut bullets);
            } else {
                buf.push_str(line);
                buf.push(' ');
            }
        }
        idx += 1;
    }
    flush(&mut cur_line, &mut buf, &mut bullets);
    bullets
}

fn extract_section_body(tex: &str, wanted_kind: &str) -> String {
    let mut active = "other";
    let mut out = String::new();
    for raw in tex.lines() {
        let line = strip_tex_comment(raw);
        let trim = line.trim();
        let mut found = None;
        for marker in ["\\section*{", "\\section{", "\\cvsection{", "\\resheading{"] {
            if let Some(pos) = trim.find(marker) {
                let start = pos + marker.len();
                if let Some((inner, _)) = read_braced_arg(&trim[start - 1..]) {
                    found = Some(section_kind_of(&inner));
                    break;
                }
            }
        }
        if let Some(k) = found {
            active = k;
            continue;
        }
        if active == wanted_kind {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn find_first_line(tex: &str, needle: &str) -> Option<usize> {
    let low = needle.to_ascii_lowercase();
    for (idx, raw) in tex.lines().enumerate() {
        let line = strip_tex_comment(raw);
        if line.to_ascii_lowercase().contains(&low) {
            return Some(idx + 1);
        }
    }
    None
}

fn extract_emails(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for tok in text.split(|c: char| {
        c.is_whitespace() || matches!(c, '|' | ',' | ';' | '<' | '>' | '(' | ')' | '{' | '}' | ':' )
    }) {
        let t = tok.trim_matches('.').trim_start_matches("mailto:");
        if let Some((user, domain)) = t.split_once('@') {
            if !user.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && domain.split('.').next_back().is_some_and(|tld| {
                    tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic())
                })
            {
                let low = t.to_ascii_lowercase();
                if seen.insert(low.clone()) {
                    out.push(low);
                }
            }
        }
    }
    out
}

fn has_phone(text: &str) -> bool {
    let mut run_digits = 0usize;
    let mut cur_has_sep = false;
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            run_digits += 1;
        } else if matches!(ch, ' ' | '-' | '(' | ')' | '+' | '.') && run_digits > 0 {
            cur_has_sep = true;
        } else {
            if (10..=15).contains(&run_digits) && (cur_has_sep || run_digits == 10) {
                return true;
            }
            run_digits = 0;
            cur_has_sep = false;
        }
    }
    (10..=15).contains(&run_digits) && (cur_has_sep || run_digits == 10)
}

fn has_date_range(text: &str) -> bool {
    let low = text.to_ascii_lowercase();
    if low.contains("present") || low.contains("current") || low.contains("expected") {
        return true;
    }
    let bytes = text.as_bytes();
    for i in 0..bytes.len().saturating_sub(8) {
        if (bytes[i] == b'1' && bytes[i + 1] == b'9' || bytes[i] == b'2' && bytes[i + 1] == b'0')
            && bytes[i + 2].is_ascii_digit()
            && bytes[i + 3].is_ascii_digit()
        {
            let rest = &text[i + 4..].trim_start();
            if rest.starts_with("--") || rest.starts_with('-') || rest.starts_with('–') {
                return true;
            }
        }
    }
    false
}

fn is_quantified_bullet(plain: &str) -> bool {
    let low = plain.to_ascii_lowercase();
    if low.contains('%') || low.contains('$') || low.contains('€') || low.contains('£') || low.contains('₹') {
        return true;
    }
    if !low.bytes().any(|b| b.is_ascii_digit()) {
        return false;
    }
    const METRIC_HINTS: &[&str] = &[
        "ms", "sec", "second", "min", "hour", "day", "week", "fps", "qps", "rps", "gb", "mb", "tb",
        "kb", "user", "users", "client", "clients", "customer", "customers", "request", "requests",
        "query", "queries", "latency", "throughput", "revenue", "cost", "accuracy", "f1", "auc",
        "coverage", "uptime", "team", "engineer", "student", "repo", "commit", "endpoint", "api",
        "model", "dataset", "test", "tests", "bug", "bugs", "error", "errors", "service",
        "services", "node", "nodes", "server", "servers", "x ", "x)", "k+", "m+", "+", "percent",
        "fold", "faster", "reduced", "improved", "increased", "top ", "rank", "images", "samples",
    ];
    if METRIC_HINTS.iter().any(|h| low.contains(h)) {
        return true;
    }
    low.split_whitespace().any(|tok| {
        let t = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        !t.is_empty()
            && t.bytes().any(|b| b.is_ascii_digit())
            && !((t.len() == 4) && (t.starts_with("19") || t.starts_with("20")))
    })
}

fn extract_section_titles(tex: &str) -> Vec<String> {
    let mut titles = Vec::new();
    for raw in tex.lines() {
        let line = strip_tex_comment(raw);
        let trim = line.trim();
        for marker in [
            "\\section*{", "\\section{", "\\subsection*{", "\\subsection{",
            "\\cvsection{", "\\resheading{",
        ] {
            if let Some(pos) = trim.find(marker) {
                let start = pos + marker.len();
                if let Some((inner, _)) = read_braced_arg(&trim[start - 1..]) {
                    let clean = inner.trim();
                    if !clean.is_empty() {
                        titles.push(clean.to_string());
                    }
                }
            }
        }
        if trim.starts_with("\\textbf{") && trim.ends_with('}') {
            if let Some((inner, len)) = read_braced_arg(&trim["\\textbf".len()..]) {
                if len == trim.len() - "\\textbf".len() {
                    let t = inner.trim();
                    if !t.is_empty() && t.len() <= 28 && t.chars().all(|c| c.is_ascii_uppercase() || c == ' ' || c == '&') {
                        titles.push(t.to_string());
                    }
                }
            }
        }
    }
    titles
}

fn has_first_person_pronouns(bullets: &[BulletInfo]) -> Option<(usize, &'static str)> {
    for b in bullets {
        for raw_w in b.plain.split_whitespace() {
            let clean = raw_w.trim_matches(|c: char| !c.is_ascii_alphabetic());
            if matches!(clean, "I" | "me" | "my" | "mine" | "My" | "We" | "we" | "our" | "Our") {
                return Some((b.line, match clean {
                    "I" => "I",
                    "me" => "me",
                    "my" | "My" => "my",
                    "we" | "We" => "we",
                    _ => "our",
                }));
            }
        }
    }
    None
}

fn tokenize_keywords(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '+' | '#' | '.' | '/' | '-') {
            cur.push(ch.to_ascii_lowercase());
        } else if !cur.is_empty() {
            let trimmed = cur.trim_matches(|c: char| matches!(c, '.' | '-' | '/'));
            if trimmed.len() >= 2 {
                tokens.push(trimmed.to_string());
            }
            cur.clear();
        }
    }
    if !cur.is_empty() {
        let trimmed = cur.trim_matches(|c: char| matches!(c, '.' | '-' | '/'));
        if trimmed.len() >= 2 {
            tokens.push(trimmed.to_string());
        }
    }
    tokens
}

pub fn extract_jd_keywords(jd_text: &str) -> Vec<String> {
    let jd_lower = jd_text.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    for &phrase in MULTI_WORD_TECH {
        if jd_lower.contains(phrase) && seen.insert(phrase.to_string()) {
            out.push(phrase.to_string());
        }
    }

    let mut freq: BTreeMap<String, usize> = BTreeMap::new();
    for tok in tokenize_keywords(jd_text) {
        if STOPWORDS.binary_search(&tok.as_str()).is_ok() {
            continue;
        }
        if tok.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        if tok.len() == 2
            && !matches!(
                tok.as_str(),
                "go" | "c#" | "ml" | "ai" | "ui" | "ux" | "qa" | "ci" | "cd" | "js" | "ts" | "db" | "os" | "io"
            )
        {
            continue;
        }
        if seen.contains(&tok) {
            continue;
        }
        *freq.entry(tok).or_insert(0) += 1;
    }

    let mut ranked: Vec<(String, usize, bool)> = freq
        .into_iter()
        .map(|(k, count)| {
            let is_tech_punct = k.contains('+') || k.contains('#') || k.contains('.') || k.contains('/');
            (k, count, is_tech_punct)
        })
        .collect();
    ranked.sort_by(|a, b| {
        let sa = a.1 * 2 + usize::from(a.2) * 3;
        let sb = b.1 * 2 + usize::from(b.2) * 3;
        sb.cmp(&sa).then_with(|| a.0.cmp(&b.0))
    });

    for (k, _, _) in ranked {
        if out.len() >= 28 {
            break;
        }
        if seen.insert(k.clone()) {
            out.push(k);
        }
    }
    out
}

fn text_contains_keyword(plain_tokens: &HashSet<String>, lower_text: &str, kw: &str) -> bool {
    if kw.contains(' ') || kw.contains('+') || kw.contains('#') || kw.contains('.') || kw.contains('/') || kw.contains('-') {
        return lower_text.contains(kw) || plain_tokens.contains(kw);
    }
    plain_tokens.contains(kw)
}

/// Enterprise/MNC ATS evaluator calibrated for Workday, Taleo, Greenhouse, Lever, iCIMS,
/// and SAP SuccessFactors — inspecting real compressed PDF streams via `hayro` + `flate2`.
pub fn analyze_resume_ats(tex_source: &str, pdf_bytes: Option<&[u8]>, jd_text: &str) -> AtsReport {
    let started = Instant::now();
    let mut raw_uncommented = String::with_capacity(tex_source.len());
    for raw in tex_source.lines() {
        raw_uncommented.push_str(strip_tex_comment(raw));
        raw_uncommented.push('\n');
    }
    let plain = latex_to_plain_text(tex_source);
    let plain_lower = plain.to_ascii_lowercase();
    let raw_lower = raw_uncommented.to_ascii_lowercase();
    let plain_tokens: HashSet<String> = tokenize_keywords(&plain).into_iter().collect();
    let word_count = plain
        .split_whitespace()
        .filter(|w| w.bytes().any(|b| b.is_ascii_alphanumeric()))
        .count();

    let mut issues: Vec<AtsIssue> = Vec::new();
    let mut categories: Vec<AtsCategory> = Vec::with_capacity(6);

    // 1. Contact Info (15 pts)
    let mut contact_score = 0u32;
    let emails = extract_emails(&raw_uncommented);
    let found_email = !emails.is_empty();
    let found_phone = has_phone(&plain);
    let found_linkedin = raw_lower.contains("linkedin");
    let found_github = raw_lower.contains("github")
        || raw_lower.contains("gitlab")
        || raw_lower.contains("portfolio")
        || raw_lower.contains("https://");
    let found_location = {
        let head = plain_lower.lines().take(12).collect::<Vec<_>>().join(" ");
        head.contains("india")
            || head.contains("usa")
            || head.contains("uk")
            || head.contains("canada")
            || head.contains("germany")
            || head.contains("singapore")
            || head.contains(',')
    };

    if found_email {
        contact_score += 4;
        if emails.len() >= 2 {
            issues.push(AtsIssue {
                severity: AtsSeverity::Low,
                title: "Multiple emails in header".into(),
                detail: format!(
                    "Found {} emails ({}). Most MNC ATS parsers keep only one primary contact email — list your best one first.",
                    emails.len(),
                    emails.join(", ")
                ),
                points_hint: "clarity",
                line: find_first_line(tex_source, &emails[0]),
            });
        }
    } else {
        issues.push(AtsIssue {
            severity: AtsSeverity::High,
            title: "Missing email address".into(),
            detail: "Add a clear, plain-text email address at the top of your resume.".into(),
            points_hint: "+4 pts",
            line: Some(1),
        });
    }
    if found_phone {
        contact_score += 3;
    } else {
        issues.push(AtsIssue {
            severity: AtsSeverity::Medium,
            title: "Missing phone number".into(),
            detail: "Include a reachable phone number with country code (e.g., +91 98765 43210).".into(),
            points_hint: "+3 pts",
            line: Some(1),
        });
    }
    if found_linkedin {
        contact_score += 3;
    } else {
        issues.push(AtsIssue {
            severity: AtsSeverity::Low,
            title: "No LinkedIn profile link".into(),
            detail: "Adding linkedin.com/in/your-handle helps MNC recruiters verify work history.".into(),
            points_hint: "+3 pts",
            line: Some(1),
        });
    }
    if found_github {
        contact_score += 3;
    } else {
        issues.push(AtsIssue {
            severity: AtsSeverity::Low,
            title: "No GitHub or portfolio link".into(),
            detail: "Include github.com/username or a portfolio link for engineering roles.".into(),
            points_hint: "+3 pts",
            line: Some(1),
        });
    }
    if found_location {
        contact_score += 2;
    } else {
        issues.push(AtsIssue {
            severity: AtsSeverity::Low,
            title: "No city/location detected".into(),
            detail: "Recruiters filter by city/country (e.g., Kolkata, India or Bengaluru, India).".into(),
            points_hint: "+2 pts",
            line: Some(1),
        });
    }
    categories.push(AtsCategory {
        name: "Contact Info",
        score: contact_score,
        max_score: 15,
        summary: format!(
            "{}/5 present",
            [found_email, found_phone, found_linkedin, found_github, found_location]
                .into_iter()
                .filter(|&b| b)
                .count()
        ),
    });

    // 2. Standard ATS Sections (18 pts)
    let section_titles = extract_section_titles(tex_source);
    let titles_low: Vec<String> = section_titles.iter().map(|s| s.to_ascii_lowercase()).collect();
    let has_sec = |needles: &[&str]| {
        titles_low.iter().any(|t| needles.iter().any(|n| t.contains(n)))
            || needles.iter().any(|n| plain_lower.contains(&format!("\n{n}\n")))
    };

    let mut sec_score = 0u32;
    let mut sections_missing = Vec::new();
    let checks: &[(&'static str, &[&str], u32, AtsSeverity)] = &[
        ("Summary", &["summary", "objective", "profile"], 2, AtsSeverity::Low),
        ("Education", &["education", "academic"], 4, AtsSeverity::High),
        ("Experience", &["experience", "employment", "internship", "work history"], 5, AtsSeverity::High),
        ("Projects", &["project"], 3, AtsSeverity::Medium),
        ("Skills", &["skill", "technolog", "tech stack", "competenc"], 4, AtsSeverity::High),
    ];
    for &(label, needles, pts, sev) in checks {
        if has_sec(needles) {
            sec_score += pts;
        } else {
            sections_missing.push(label);
            issues.push(AtsIssue {
                severity: sev,
                title: format!("Missing '{label}' section"),
                detail: format!("Use a standard heading like \\section{{{label}}} so enterprise ATS parsers map it reliably."),
                points_hint: match pts {
                    5 => "+5 pts",
                    4 => "+4 pts",
                    3 => "+3 pts",
                    _ => "+2 pts",
                },
                line: None,
            });
        }
    }
    let has_date_ranges = has_date_range(&raw_uncommented);
    if !has_date_ranges && !section_titles.is_empty() {
        issues.push(AtsIssue {
            severity: AtsSeverity::Low,
            title: "No date ranges detected".into(),
            detail: "Include start–end dates (e.g., Aug 2022 -- May 2025 or Expected Apr 2027).".into(),
            points_hint: "clarity",
            line: None,
        });
    }
    categories.push(AtsCategory {
        name: "Sections",
        score: sec_score,
        max_score: 18,
        summary: format!(
            "{} detected{}",
            section_titles.len(),
            if has_date_ranges { " · dates ok" } else { "" }
        ),
    });

    // 3. ATS Formatting & Real Compressed-Stream PDF Safety (20 pts)
    let mut fmt_score = 20u32;
    if raw_lower.contains("twocolumn") || raw_lower.contains("\\begin{multicols}") || raw_lower.contains("\\begin{paracol}") {
        fmt_score = fmt_score.saturating_sub(6);
        issues.push(AtsIssue {
            severity: AtsSeverity::High,
            title: "Multi-column layout detected".into(),
            detail: "Two-column resumes scramble reading order in Workday/Taleo. Prefer a single-column layout.".into(),
            points_hint: "+6 pts",
            line: find_first_line(tex_source, "twocolumn")
                .or_else(|| find_first_line(tex_source, "multicols"))
                .or_else(|| find_first_line(tex_source, "paracol")),
        });
    }
    if raw_lower.contains("\\includegraphics") {
        fmt_score = fmt_score.saturating_sub(5);
        issues.push(AtsIssue {
            severity: AtsSeverity::Medium,
            title: "Embedded image or headshot".into(),
            detail: "ATS parsers cannot read text inside images, and photos are discouraged by global MNCs.".into(),
            points_hint: "+5 pts",
            line: find_first_line(tex_source, "\\includegraphics"),
        });
    }
    if raw_lower.contains("fontawesome") || raw_lower.contains("marvosym") || raw_lower.contains("\\begin{tikzpicture}") {
        fmt_score = fmt_score.saturating_sub(3);
        issues.push(AtsIssue {
            severity: AtsSeverity::Low,
            title: "Custom icon glyphs or TikZ graphics".into(),
            detail: "Icon fonts and TikZ drawings can copy as garbled symbols in plain-text extractors.".into(),
            points_hint: "+3 pts",
            line: find_first_line(tex_source, "fontawesome")
                .or_else(|| find_first_line(tex_source, "marvosym"))
                .or_else(|| find_first_line(tex_source, "tikzpicture")),
        });
    }
    if raw_lower.contains("\\begin{tcolorbox}") || raw_lower.contains("\\begin{mdframed}") || raw_lower.contains("\\begin{textblock}") {
        fmt_score = fmt_score.saturating_sub(3);
        issues.push(AtsIssue {
            severity: AtsSeverity::Medium,
            title: "Floating text boxes detected".into(),
            detail: "Workday and Taleo often skip or misorder content placed inside framed text boxes.".into(),
            points_hint: "+3 pts",
            line: find_first_line(tex_source, "tcolorbox")
                .or_else(|| find_first_line(tex_source, "mdframed"))
                .or_else(|| find_first_line(tex_source, "textblock")),
        });
    }
    if (raw_lower.contains("\\fancyhead") || raw_lower.contains("\\fancyfoot")) && raw_lower.contains('@') {
        fmt_score = fmt_score.saturating_sub(2);
        issues.push(AtsIssue {
            severity: AtsSeverity::Medium,
            title: "Contact info inside header/footer".into(),
            detail: "Keep name, email, and phone in the main document body — older ATS parsers ignore PDF headers/footers.".into(),
            points_hint: "+2 pts",
            line: find_first_line(tex_source, "\\fancyhead").or_else(|| find_first_line(tex_source, "\\fancyfoot")),
        });
    }
    let tabular_count = raw_lower.matches("\\begin{tabular").count();
    if tabular_count >= 4 {
        fmt_score = fmt_score.saturating_sub(3);
        issues.push(AtsIssue {
            severity: AtsSeverity::Medium,
            title: "Heavy table usage".into(),
            detail: format!("Found {tabular_count} tabular environments. Keep tables minimal so text flows top-to-bottom."),
            points_hint: "+3 pts",
            line: find_first_line(tex_source, "\\begin{tabular"),
        });
    }

    let pdf_audit = pdf_bytes.map(inspect_pdf_bytes);
    let pdf_pages = pdf_audit.as_ref().map(|a| a.pages);
    let pdf_has_unicode_map = pdf_audit.as_ref().map(|a| a.has_unicode_map);
    let pdf_has_text_stream = pdf_audit.as_ref().map(|a| a.has_text_layer);
    if let Some(ref audit) = pdf_audit {
        if audit.size_bytes < 1200 || !audit.has_text_layer {
            fmt_score = fmt_score.saturating_sub(7);
            issues.push(AtsIssue {
                severity: AtsSeverity::High,
                title: "PDF text layer looks empty".into(),
                detail: "Compiled PDF does not expose selectable text. Avoid rasterizing your resume.".into(),
                points_hint: "+7 pts",
                line: None,
            });
        } else if !audit.has_unicode_map {
            fmt_score = fmt_score.saturating_sub(4);
            issues.push(AtsIssue {
                severity: AtsSeverity::Medium,
                title: "PDF Unicode map not detected".into(),
                detail: "Recompile with Setlo/Tectonic Unicode fonts so copied text maps cleanly.".into(),
                points_hint: "+4 pts",
                line: None,
            });
        }
        if !audit.standard_paper {
            fmt_score = fmt_score.saturating_sub(2);
            issues.push(AtsIssue {
                severity: AtsSeverity::Low,
                title: "Non-standard paper size".into(),
                detail: format!("Detected {}×{} pt. Use A4 or US Letter for MNC application portals.", audit.width_pt, audit.height_pt),
                points_hint: "+2 pts",
                line: None,
            });
        }
        if audit.size_bytes > 2 * 1024 * 1024 {
            fmt_score = fmt_score.saturating_sub(2);
            issues.push(AtsIssue {
                severity: AtsSeverity::Medium,
                title: "PDF exceeds 2 MB portal limit".into(),
                detail: format!("PDF is {:.1} MB. Most MNC ATS portals reject resumes over 2 MB.", audit.size_bytes as f64 / (1024.0 * 1024.0)),
                points_hint: "+2 pts",
                line: None,
            });
        }
    }
    categories.push(AtsCategory {
        name: "ATS Safety",
        score: fmt_score,
        max_score: 20,
        summary: if fmt_score >= 18 { "Parser-safe".into() } else { "Needs cleanup".into() },
    });

    // 4. Impact & Action Verbs (20 pts — excludes Skills/Education \item blocks!)
    let bullets = extract_achievement_bullets(tex_source);
    let bullet_count = bullets.len();
    let mut strong_verb_bullets = 0usize;
    let mut quantified_bullets = 0usize;
    let mut weak_reported = 0usize;
    let mut long_bullets = 0usize;
    let mut verb_counts: BTreeMap<String, usize> = BTreeMap::new();

    for b in &bullets {
        let low = b.plain.to_ascii_lowercase();
        if let Some(first) = low.split_whitespace().next() {
            let clean = first.trim_matches(|c: char| !c.is_ascii_alphabetic());
            if STRONG_VERBS.binary_search(&clean).is_ok() {
                strong_verb_bullets += 1;
                *verb_counts.entry(clean.to_string()).or_insert(0) += 1;
            }
        }
        if WEAK_OPENERS.iter().any(|w| low.starts_with(w)) && weak_reported < 3 {
            weak_reported += 1;
            let snip: String = b.plain.chars().take(48).collect();
            issues.push(AtsIssue {
                severity: AtsSeverity::Medium,
                title: "Weak passive bullet opener".into(),
                detail: format!("Rewrite \"{snip}\" to start with an action verb (e.g., Built, Reduced, Automated)."),
                points_hint: "+2 pts",
                line: Some(b.line),
            });
        }
        if is_quantified_bullet(&b.plain) {
            quantified_bullets += 1;
        }
        if b.words > 42 {
            long_bullets += 1;
            if long_bullets <= 2 {
                issues.push(AtsIssue {
                    severity: AtsSeverity::Low,
                    title: "Overly long bullet point".into(),
                    detail: format!("Bullet is {} words. Trim to 1–2 concise lines (12–30 words).", b.words),
                    points_hint: "+1 pt",
                    line: Some(b.line),
                });
            }
        }
    }
    if let Some((verb, cnt)) = verb_counts.into_iter().find(|(_, c)| *c >= 3) {
        issues.push(AtsIssue {
            severity: AtsSeverity::Low,
            title: format!("Repeated action verb '{verb}'"),
            detail: format!("'{verb}' starts {cnt} bullets. Vary openers (Engineered, Optimized, Shipped, Automated)."),
            points_hint: "polish",
            line: None,
        });
    }

    let verb_pts = if bullet_count == 0 {
        0
    } else {
        let ratio = strong_verb_bullets as f32 / bullet_count as f32;
        ((ratio / 0.65).min(1.0) * 10.0).round() as u32
    };
    let quant_pts = if bullet_count == 0 {
        0
    } else {
        ((quantified_bullets as f32 / 4.0).min(1.0) * 10.0).round() as u32
    };
    let impact_score = verb_pts + quant_pts;
    if bullet_count == 0 {
        issues.push(AtsIssue {
            severity: AtsSeverity::High,
            title: "No achievement bullets found".into(),
            detail: "Add \\item or \\resumeItem{...} bullets inside Experience and Projects.".into(),
            points_hint: "+10 pts",
            line: None,
        });
    } else if quantified_bullets < 3 {
        issues.push(AtsIssue {
            severity: AtsSeverity::Medium,
            title: "Few quantified achievements".into(),
            detail: format!("Only {quantified_bullets} of {bullet_count} bullets show measurable impact (%, ms, users, cost, etc.)."),
            points_hint: "+5 pts",
            line: bullets.first().map(|b| b.line),
        });
    }
    categories.push(AtsCategory {
        name: "Impact",
        score: impact_score,
        max_score: 20,
        summary: format!("{strong_verb_bullets}/{bullet_count} verbs · {quantified_bullets} metrics"),
    });

    // 5. Content Polish & Consistency (12 pts)
    let mut polish_score = match word_count {
        280..=780 => 12u32,
        190..=1050 => 9u32,
        1..=189 => 4u32,
        0 => 0u32,
        _ => 7u32,
    };
    if word_count > 0 && word_count < 190 {
        issues.push(AtsIssue {
            severity: AtsSeverity::Medium,
            title: "Resume looks thin".into(),
            detail: format!("Only {word_count} words detected. Aim for 300–750 words for a crisp 1-page resume."),
            points_hint: "+4 pts",
            line: None,
        });
    } else if word_count > 1050 {
        issues.push(AtsIssue {
            severity: AtsSeverity::Low,
            title: "Resume is wordy".into(),
            detail: format!("{word_count} words detected. Trim filler to stay concise (300–750w for 1 page)."),
            points_hint: "+3 pts",
            line: None,
        });
    }
    if long_bullets > 0 {
        polish_score = polish_score.saturating_sub(long_bullets.min(2) as u32);
    }
    if let Some((ln, pron)) = has_first_person_pronouns(&bullets) {
        polish_score = polish_score.saturating_sub(2);
        issues.push(AtsIssue {
            severity: AtsSeverity::Medium,
            title: format!("First-person pronoun '{pron}' in bullet"),
            detail: "Global MNC recruiters expect pronoun-free phrasing (e.g., \"Built X\" instead of \"I built X\").".into(),
            points_hint: "+2 pts",
            line: Some(ln),
        });
    }
    if let Some(pages) = pdf_pages {
        if pages > 2 {
            polish_score = polish_score.saturating_sub(3);
            issues.push(AtsIssue {
                severity: AtsSeverity::Medium,
                title: "More than 2 PDF pages".into(),
                detail: format!("Compiled PDF has {pages} pages. Keep student/early-career resumes to 1 page (max 2 for senior)."),
                points_hint: "+3 pts",
                line: None,
            });
        }
    }
    // Real MNC recruiter cross-check: Summary tech claims missing from Technical Skills section!
    let summary_raw = extract_section_body(tex_source, "summary");
    let skills_raw = extract_section_body(tex_source, "skills");
    if !summary_raw.is_empty() && !skills_raw.is_empty() {
        let sum_low = summary_raw.to_ascii_lowercase();
        let skl_low = skills_raw.to_ascii_lowercase();
        let mut unclaimed = Vec::new();
        for &(needle, display) in CORE_TECH_FOR_XCHECK {
            if sum_low.contains(needle) && !skl_low.contains(needle) {
                // Skip exact word-boundary false hits like "java" inside "javascript"
                let sum_toks: HashSet<String> = tokenize_keywords(&sum_low).into_iter().collect();
                if needle.contains(' ') || needle.contains('.') || needle.contains('+') || needle.contains('#') || sum_toks.contains(needle) {
                    unclaimed.push(display);
                }
            }
        }
        if !unclaimed.is_empty() {
            issues.push(AtsIssue {
                severity: AtsSeverity::Medium,
                title: "Summary mentions unlisted skills".into(),
                detail: format!(
                    "Mentioned in Summary but missing from Technical Skills: {}. Add them to Skills or align your Summary.",
                    unclaimed.join(", ")
                ),
                points_hint: "consistency",
                line: find_first_line(tex_source, unclaimed[0]),
            });
        }
    }
    categories.push(AtsCategory {
        name: "Polish",
        score: polish_score,
        max_score: 12,
        summary: match pdf_pages {
            Some(p) => format!("{word_count}w · {p}p PDF"),
            None => format!("{word_count} words"),
        },
    });

    // 6. Optional Job Description Keyword Match (15 pts)
    let jd_keywords = if jd_text.trim().is_empty() {
        Vec::new()
    } else {
        extract_jd_keywords(jd_text)
    };
    let mut matched_keywords = Vec::new();
    let mut missing_keywords = Vec::new();
    let (final_score, jd_match_pct) = if jd_keywords.is_empty() {
        let base_raw = contact_score + sec_score + fmt_score + impact_score + polish_score;
        let scaled = ((base_raw as f32 / 85.0) * 100.0).round().clamp(0.0, 100.0) as u32;
        (scaled, None)
    } else {
        for kw in &jd_keywords {
            if text_contains_keyword(&plain_tokens, &plain_lower, kw) {
                matched_keywords.push(kw.clone());
            } else {
                missing_keywords.push(kw.clone());
            }
        }
        let pct = ((matched_keywords.len() as f32 / jd_keywords.len() as f32) * 100.0).round() as u32;
        let jd_pts = ((matched_keywords.len() as f32 / jd_keywords.len() as f32) * 15.0).round() as u32;
        if !missing_keywords.is_empty() {
            let preview = missing_keywords.iter().take(6).cloned().collect::<Vec<_>>().join(", ");
            issues.push(AtsIssue {
                severity: if pct < 50 { AtsSeverity::High } else { AtsSeverity::Medium },
                title: "Missing Job Description keywords".into(),
                detail: format!("Consider naturally adding: {preview}"),
                points_hint: "up to +15 pts",
                line: None,
            });
        }
        categories.push(AtsCategory {
            name: "JD Match",
            score: jd_pts,
            max_score: 15,
            summary: format!("{}/{} keywords ({pct}%)", matched_keywords.len(), jd_keywords.len()),
        });
        let total = (contact_score + sec_score + fmt_score + impact_score + polish_score + jd_pts).min(100);
        (total, Some(pct))
    };

    issues.sort_by_key(|i| match i.severity {
        AtsSeverity::High => 0,
        AtsSeverity::Medium => 1,
        AtsSeverity::Low => 2,
    });

    let (grade, verdict) = match final_score {
        90..=100 => ("A", "Enterprise ATS-ready — strong polish"),
        80..=89 => ("B+", "Solid resume — minor tweaks to polish"),
        70..=79 => ("B", "Good foundation — address top warnings"),
        55..=69 => ("C", "Needs work — missing key ATS signals"),
        _ => ("D", "High rejection risk — fix critical items"),
    };

    let elapsed_us = started.elapsed().as_micros() as u64;

    AtsReport {
        score: final_score,
        grade,
        verdict,
        word_count,
        bullet_count,
        strong_verb_bullets,
        quantified_bullets,
        pdf_pages,
        pdf_has_unicode_map,
        pdf_has_text_stream,
        has_date_ranges,
        elapsed_us,
        categories,
        issues,
        sections_found: section_titles,
        sections_missing,
        matched_keywords,
        missing_keywords,
        jd_match_pct,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STRONG_RESUME: &str = r#"
\documentclass[10pt,a4paper]{article}
\usepackage[margin=16mm]{geometry}
\usepackage{enumitem,hyperref}
\begin{document}
{\LARGE \textbf{Asha Rao}}\\
Bengaluru, India | \href{mailto:asha.rao@example.com}{asha.rao@example.com} | +91 98765 43210 | \href{https://linkedin.com/in/asharao}{LinkedIn} | \href{https://github.com/asharao}{GitHub}

\section*{Summary}
Backend engineer with hands-on experience in Rust, PostgreSQL, Docker, and Kubernetes.

\section*{Education}
\textbf{National Institute of Technology} \hfill 2022--2026\\
B.Tech in Computer Science and Engineering, CGPA 8.9/10

\section*{Experience}
\textbf{Software Engineering Intern, Acme Cloud} \hfill May 2025 -- Aug 2025
\begin{itemize}
  \item Built a distributed Rust log aggregator processing 120k events/sec and cutting p99 latency by 42\%.
  \item Automated CI/CD deployment pipelines using Docker and Kubernetes, saving 6 hours per week for 14 engineers.
  \item Implemented PostgreSQL indexing and query caching that reduced API response times from 380ms to 75ms.
\end{itemize}

\section*{Projects}
\textbf{Setlo — Local-First LaTeX Editor}
\begin{itemize}
  \item Engineered a pure-Rust desktop editor using egui and hayro PDF rendering with under 200 MB RAM usage.
  \item Designed an automated diagnostic rule engine covering 34 compiler errors and improving first-try compile rates by 65\%.
  \item Deployed automated release builds on GitHub Actions serving over 500 student downloads in 2 months.
\end{itemize}

\section*{Skills}
Rust, Python, TypeScript, SQL, PostgreSQL, Docker, Kubernetes, AWS, Git, Linux, CI/CD, Distributed Systems, REST APIs, Automated Testing, System Design, Performance Profiling, Technical Documentation, Agile Collaboration.
\end{document}
"#;

    #[test]
    fn binary_search_tables_are_strictly_sorted() {
        assert!(STRONG_VERBS.windows(2).all(|w| w[0] < w[1]), "STRONG_VERBS must be strictly sorted");
        assert!(STOPWORDS.windows(2).all(|w| w[0] < w[1]), "STOPWORDS must be strictly sorted");
    }

    #[test]
    fn inspects_real_compressed_tectonic_pdf_accurately() {
        let path = std::env::temp_dir().join("setlo-diag-demo").join("main.pdf");
        if !path.is_file() {
            return;
        }
        let bytes = fs::read(&path).expect("read real tectonic pdf");
        let audit = inspect_pdf_bytes(&bytes);
        assert!(audit.pages >= 1, "Expected >=1 page on real Tectonic PDF, got {}", audit.pages);
        assert!(audit.has_text_layer, "Expected real Tectonic PDF to have selectable text layer");
        assert!(audit.standard_paper, "Expected standard A4/Letter paper size");
    }

    #[test]
    fn strong_single_column_resume_scores_high_and_excludes_skills_bullets() {
        let rep = analyze_resume_ats(STRONG_RESUME, None, "");
        assert!(rep.score >= 88, "Expected high score, got {}", rep.score);
        assert!(rep.sections_missing.is_empty());
        assert_eq!(rep.bullet_count, 6);
        assert_eq!(rep.strong_verb_bullets, 6);
        assert!(rep.elapsed_us < 15_000, "Expected fast scan, took {} us", rep.elapsed_us);
    }

    #[test]
    fn flags_summary_vs_skills_mismatch_multiple_emails_and_pronouns() {
        let tex = r#"
\documentclass{article}
\begin{document}
a@gmail.com | b@univ.edu | 555-123-4567 | Kolkata, India
\section{Summary}
Experience in Java, Node.js, and SAP HANA.
\section{Education}
Univ 2022--2026
\section{Technical Skills}
\begin{itemize}
  \item Python, C++, SQL
\end{itemize}
\section{Projects}
\begin{itemize}
  \item Built an app where I improved latency by 25\%.
\end{itemize}
\end{document}
"#;
        let rep = analyze_resume_ats(tex, None, "");
        assert_eq!(rep.bullet_count, 1, "Skills \\item must not be counted as an achievement bullet");
        assert!(rep.issues.iter().any(|i| i.title.contains("Multiple emails")));
        assert!(rep.issues.iter().any(|i| i.title.contains("Summary mentions unlisted skills")));
        assert!(rep.issues.iter().any(|i| i.title.contains("First-person pronoun")));
    }

    #[test]
    fn parses_jakes_resume_macro_bullets_and_href_labels() {
        let jakes = r#"
\documentclass{article}
\begin{document}
\href{https://linkedin.com/in/dev}{LinkedIn} | dev@example.com | 555-123-4567 | \href{https://github.com/dev}{GitHub} | Austin, USA
\textbf{EDUCATION}
MIT 2022--2026
\textbf{EXPERIENCE}
\resumeItem{Built low-latency services serving 50k requests/sec with 99.9\% uptime.}
\resumeItem{Optimized SQL queries reducing p95 latency by 38\% across 12 tables.}
\textbf{PROJECTS}
\resumeItem{Shipped open-source CLI tool downloaded 3000+ times.}
\textbf{SKILLS}
Rust, Python, SQL, Docker
\end{document}
"#;
        let rep = analyze_resume_ats(jakes, None, "");
        assert_eq!(rep.bullet_count, 3);
        assert_eq!(rep.strong_verb_bullets, 3);
        assert_eq!(rep.quantified_bullets, 3);
        let plain = latex_to_plain_text(jakes);
        assert!(plain.contains("LinkedIn"));
        assert!(!plain.contains("https://linkedin.com"));
    }

    #[test]
    fn detects_layout_traps_and_matches_jd_phrases() {
        let weak = r#"
\documentclass[twocolumn]{article}
\usepackage{fontawesome5,graphicx}
\begin{document}
\includegraphics{photo.jpg}
\begin{itemize}
  \item Responsible for helping the team with website tasks.
\end{itemize}
\end{document}
"#;
        let rep = analyze_resume_ats(weak, None, "");
        assert!(rep.score < 50);
        assert!(rep.issues.iter().any(|i| i.title.contains("Multi-column")));
        assert!(rep.issues.iter().any(|i| i.title.contains("Embedded image")));
        assert!(rep.issues.iter().any(|i| i.title.contains("Weak passive")));

        let jd = "Seeking engineer skilled in SAP HANA, Distributed Systems, CI/CD, Docker, and Terraform.";
        let jrep = analyze_resume_ats(STRONG_RESUME, None, jd);
        assert!(jrep.matched_keywords.iter().any(|k| k == "distributed systems"));
        assert!(jrep.missing_keywords.iter().any(|k| k == "sap hana"));
        assert!(jrep.missing_keywords.iter().any(|k| k == "terraform"));
    }
}
