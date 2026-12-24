use crate::project::{read_utf8_file, should_ignore_dir, write_utf8_atomic, ProjectState};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::State;

fn build_http_agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .build();
    ureq::Agent::new_with_config(config)
}

fn fetch_text_url(url: &str, accept: &str) -> Result<String, String> {
    let agent = build_http_agent();
    let mut resp = agent
        .get(url)
        .header("Accept", accept)
        .header("User-Agent", "Setlo/0.1 (local-first LaTeX editor)")
        .call()
        .map_err(|err| format!("Network request failed: {err}"))?;
    resp.body_mut()
        .read_to_string()
        .map_err(|err| format!("Could not read response body: {err}"))
}

fn extract_xml_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = xml.find(&open)?;
    let gt = xml[start..].find('>')? + start + 1;
    let end = xml[gt..].find(&close)? + gt;
    Some(
        xml[gt..end]
            .replace('\n', " ")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
    )
}

fn extract_xml_authors(xml: &str) -> Vec<String> {
    let mut authors = Vec::new();
    let mut from = 0;
    while let Some(pos) = xml[from..].find("<author>") {
        let start = from + pos + "<author>".len();
        let Some(end_rel) = xml[start..].find("</author>") else {
            break;
        };
        let block = &xml[start..start + end_rel];
        if let Some(name) = extract_xml_tag(block, "name") {
            if !name.is_empty() {
                authors.push(name);
            }
        }
        from = start + end_rel + "</author>".len();
    }
    authors
}

fn normalize_bib_key(author: &str, year: &str, title: &str, fallback: &str) -> String {
    let stop = ["the", "a", "an", "on", "of", "in", "for", "and", "to", "with"];
    let first_author = author
        .split(" and ")
        .next()
        .unwrap_or("")
        .trim();
    let surname = if first_author.contains(',') {
        first_author.split(',').next().unwrap_or("")
    } else {
        first_author.split_whitespace().last().unwrap_or("")
    };
    let clean_author: String = surname
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_lowercase();
    let clean_year: String = year.chars().filter(|c| c.is_ascii_digit()).take(4).collect();
    let keyword = title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(|w| w.to_ascii_lowercase())
        .find(|w| w.len() >= 3 && !stop.contains(&w.as_str()))
        .unwrap_or_default();

    let built = format!("{clean_author}{clean_year}{keyword}");
    if built.len() >= 3 {
        built
    } else {
        fallback.to_string()
    }
}

pub fn format_bibtex_source(source: &str) -> String {
    let entries = parse_bib_entries(source, "");
    if entries.is_empty() {
        return source.to_string();
    }
    let preferred = [
        "author", "title", "booktitle", "journal", "year", "volume", "number", "pages",
        "publisher", "doi", "url", "isbn", "eprint", "archiveprefix", "primaryclass",
    ];
    let mut used_keys: HashSet<String> = HashSet::new();
    let mut formatted_blocks = Vec::with_capacity(entries.len());

    for entry in entries {
        let mut key = normalize_bib_key(&entry.author, &entry.year, &entry.title, &entry.key);
        if used_keys.contains(&key) {
            let mut suffix = 'b';
            while used_keys.contains(&format!("{key}{suffix}")) && suffix <= 'z' {
                suffix = (suffix as u8 + 1) as char;
            }
            key = format!("{key}{suffix}");
        }
        used_keys.insert(key.clone());

        let mut field_map: HashMap<String, String> = HashMap::new();
        if let Some(body_start) = entry.raw.find(',') {
            let body = &entry.raw[body_start + 1..];
            let trimmed_body = body.trim().trim_end_matches('}').trim();
            for line in trimmed_body.lines() {
                if let Some((k, v)) = line.split_once('=') {
                    let fk = k.trim().to_ascii_lowercase();
                    let fv = v.trim().trim_end_matches(',').trim();
                    if !fk.is_empty() && !fv.is_empty() {
                        field_map.insert(fk, fv.to_string());
                    }
                }
            }
        }

        let mut lines = vec![format!("@{}{{{},", entry.entry_type.to_ascii_lowercase(), key)];
        for field in preferred {
            if let Some(val) = field_map.remove(field) {
                lines.push(format!("  {field:<13} = {val},"));
            }
        }
        let mut extras: Vec<_> = field_map.into_iter().collect();
        extras.sort_by(|a, b| a.0.cmp(&b.0));
        for (k, v) in extras {
            lines.push(format!("  {k:<13} = {v},"));
        }
        let has_fields = lines.len() > 1;
        if has_fields {
            if let Some(last) = lines.last_mut() {
                if last.ends_with(',') {
                    last.pop();
                }
            }
        }
        lines.push("}".to_string());
        formatted_blocks.push(lines.join("\n"));
    }

    format!("{}\n", formatted_blocks.join("\n\n"))
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BibEntry {
    pub key: String,
    pub entry_type: String,
    pub title: String,
    pub author: String,
    pub year: String,
    pub doi: String,
    pub file: String,
    pub raw: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateGroup {
    pub reason: String,
    pub keys: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceAudit {
    pub bib_files: Vec<String>,
    pub entries: Vec<BibEntry>,
    pub duplicates: Vec<DuplicateGroup>,
    pub unused_keys: Vec<String>,
    pub missing_keys: Vec<String>,
}

pub fn normalize_and_validate_doi(raw: &str) -> Result<String, String> {
    let mut s = raw.trim().to_string();
    for prefix in [
        "https://doi.org/",
        "http://doi.org/",
        "https://dx.doi.org/",
        "http://dx.doi.org/",
        "doi:",
        "DOI:",
    ] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim().to_string();
            break;
        }
    }

    if s.is_empty() || s.len() > 200 {
        return Err("DOI must be between 1 and 200 characters.".to_string());
    }
    if s.starts_with('-') || s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("DOI contains invalid characters or whitespace.".to_string());
    }

    let Some((prefix, suffix)) = s.split_once('/') else {
        return Err("DOI must look like 10.1234/example.".to_string());
    };
    let Some(reg) = prefix.strip_prefix("10.") else {
        return Err("DOI must start with 10.".to_string());
    };
    if reg.len() < 4 || !reg.chars().all(|c| c.is_ascii_digit() || c == '.') || suffix.is_empty() {
        return Err("DOI format is invalid (expected 10.<digits>/<suffix>).".to_string());
    }

    Ok(s)
}

fn extract_field(block: &str, field_name: &str) -> String {
    let lower = block.to_ascii_lowercase();
    let needle = field_name.to_ascii_lowercase();
    let mut search = 0usize;
    while let Some(pos) = lower[search..].find(&needle) {
        let abs = search + pos;
        search = abs + needle.len();
        let before_ok = abs == 0
            || !lower.as_bytes()[abs - 1].is_ascii_alphanumeric()
                && lower.as_bytes()[abs - 1] != b'_';
        if !before_ok {
            continue;
        }
        let rest = block[search..].trim_start();
        let Some(after_eq) = rest.strip_prefix('=') else {
            continue;
        };
        let val_start = after_eq.trim_start();
        if let Some(braced) = val_start.strip_prefix('{') {
            let mut depth = 1usize;
            let mut end = braced.len();
            for (i, ch) in braced.char_indices() {
                if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    depth -= 1;
                    if depth == 0 {
                        end = i;
                        break;
                    }
                }
            }
            return braced[..end].split_whitespace().collect::<Vec<_>>().join(" ");
        }
        if let Some(quoted) = val_start.strip_prefix('"') {
            if let Some(end) = quoted.find('"') {
                return quoted[..end].split_whitespace().collect::<Vec<_>>().join(" ");
            }
        }
        let bare: String = val_start
            .chars()
            .take_while(|c| !matches!(c, ',' | '\n' | '\r' | '}'))
            .collect();
        return bare.trim().to_string();
    }
    String::new()
}

pub fn parse_bib_entries(source: &str, file_name: &str) -> Vec<BibEntry> {
    let mut entries = Vec::new();
    let bytes = source.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] != b'@' {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        let type_start = i;
        while i < bytes.len() && (bytes[i] as char).is_ascii_alphabetic() {
            i += 1;
        }
        let entry_type = source[type_start..i].to_ascii_lowercase();
        if entry_type.is_empty() {
            continue;
        }
        while i < bytes.len() && (bytes[i] as char).is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'{' {
            continue;
        }
        let body_start = i + 1;
        let mut depth = 1usize;
        i += 1;
        while i < bytes.len() && depth > 0 {
            if bytes[i] == b'{' {
                depth += 1;
            } else if bytes[i] == b'}' {
                depth -= 1;
            }
            i += 1;
        }
        let block_end = i;
        if matches!(entry_type.as_str(), "comment" | "preamble" | "string") {
            continue;
        }
        let inner = &source[body_start..block_end.saturating_sub(1)];
        let Some((key_raw, fields_raw)) = inner.split_once(',') else {
            continue;
        };
        let key = key_raw.trim().to_string();
        if key.is_empty() {
            continue;
        }
        let raw = source[start..block_end].trim().to_string();

        entries.push(BibEntry {
            key,
            entry_type,
            title: extract_field(fields_raw, "title"),
            author: extract_field(fields_raw, "author"),
            year: extract_field(fields_raw, "year"),
            doi: extract_field(fields_raw, "doi"),
            file: file_name.to_string(),
            raw,
        });
    }

    entries
}

fn strip_tex_comments(source: &str) -> String {
    source
        .lines()
        .map(|line| {
            let b = line.as_bytes();
            for i in 0..b.len() {
                if b[i] == b'%' {
                    let mut slashes = 0usize;
                    let mut j = i;
                    while j > 0 && b[j - 1] == b'\\' {
                        slashes += 1;
                        j -= 1;
                    }
                    if slashes % 2 == 0 {
                        return &line[..i];
                    }
                }
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn scan_cited_keys(tex_sources: &[String]) -> HashSet<String> {
    let mut cited = HashSet::new();
    let cite_cmds = [
        "\\parencite",
        "\\textcite",
        "\\autocite",
        "\\citep",
        "\\citet",
        "\\cite",
    ];
    for src in tex_sources {
        let clean = strip_tex_comments(src);
        for cmd in cite_cmds {
            let mut from = 0usize;
            while let Some(pos) = clean[from..].find(cmd) {
                let abs = from + pos + cmd.len();
                from = abs;
                let rest = &clean[abs..];
                if rest.chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
                    continue;
                }
                let mut t = rest.trim_start();
                while t.starts_with('[') {
                    if let Some(close) = t.find(']') {
                        t = t[close + 1..].trim_start();
                    } else {
                        break;
                    }
                }
                if let Some(after_open) = t.strip_prefix('{') {
                    if let Some(close) = after_open.find('}') {
                        for part in after_open[..close].split(',') {
                            let k = part.trim();
                            if !k.is_empty() {
                                cited.insert(k.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    cited
}

pub fn analyze_references(
    tex_sources: &[String],
    bib_files: &[(String, String)],
) -> ReferenceAudit {
    let mut entries = Vec::new();
    let mut names = Vec::new();
    for (name, content) in bib_files {
        names.push(name.clone());
        entries.extend(parse_bib_entries(content, name));
    }

    let mut by_key: HashMap<String, Vec<String>> = HashMap::new();
    let mut by_doi: HashMap<String, Vec<String>> = HashMap::new();
    let mut by_title_year: HashMap<String, Vec<String>> = HashMap::new();

    for e in &entries {
        by_key
            .entry(e.key.clone())
            .or_default()
            .push(e.key.clone());
        if !e.doi.is_empty() {
            let norm_doi = e.doi.trim().to_ascii_lowercase();
            by_doi.entry(norm_doi).or_default().push(e.key.clone());
        }
        if !e.title.is_empty() {
            let norm_title: String = e
                .title
                .to_ascii_lowercase()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect();
            if norm_title.len() >= 8 {
                let sig = format!("{norm_title}|{}", e.year.trim());
                by_title_year.entry(sig).or_default().push(e.key.clone());
            }
        }
    }

    let mut duplicates = Vec::new();
    let mut seen_dups = HashSet::new();
    for (reason_prefix, map) in [
        ("Duplicate key", by_key),
        ("Matching DOI", by_doi),
        ("Matching title and year", by_title_year),
    ] {
        for (sig, keys) in map {
            if keys.len() > 1 {
                let id = format!("{reason_prefix}:{}", keys.join(","));
                if seen_dups.insert(id) {
                    duplicates.push(DuplicateGroup {
                        reason: format!("{reason_prefix} ({sig})"),
                        keys,
                    });
                }
            }
        }
    }

    let cited = scan_cited_keys(tex_sources);
    let known: HashSet<String> = entries.iter().map(|e| e.key.clone()).collect();

    let mut unused_keys: Vec<String> = known.difference(&cited).cloned().collect();
    unused_keys.sort();
    let mut missing_keys: Vec<String> = cited.difference(&known).cloned().collect();
    missing_keys.sort();

    ReferenceAudit {
        bib_files: names,
        entries,
        duplicates,
        unused_keys,
        missing_keys,
    }
}

fn collect_files(root: &Path, current: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(current) else {
        return;
    };
    for entry in rd.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if ft.is_dir() {
            if !should_ignore_dir(&name) {
                collect_files(root, &path, out);
            }
        } else if ft.is_file() {
            out.push(path);
        }
    }
}

fn rel_posix(root: &Path, path: &Path) -> Option<String> {
    let rel = path.strip_prefix(root).ok()?;
    Some(
        rel.components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/"),
    )
}

#[tauri::command]
pub fn audit_references(state: State<'_, ProjectState>) -> Result<ReferenceAudit, String> {
    let root = state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;

    let mut files = Vec::new();
    collect_files(&root, &root, &mut files);

    let mut tex_sources = Vec::new();
    let mut bib_files = Vec::new();
    for path in files {
        let Some(rel) = rel_posix(&root, &path) else {
            continue;
        };
        let lower = rel.to_ascii_lowercase();
        if lower.ends_with(".tex") {
            if let Ok(c) = fs::read_to_string(&path) {
                tex_sources.push(c);
            }
        } else if lower.ends_with(".bib") {
            if let Ok(c) = fs::read_to_string(&path) {
                bib_files.push((rel, c));
            }
        }
    }
    bib_files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(analyze_references(&tex_sources, &bib_files))
}

#[tauri::command]
pub fn lookup_doi_bibtex(doi: String) -> Result<String, String> {
    let clean = normalize_and_validate_doi(&doi)?;
    let url = format!("https://doi.org/{clean}");
    let bib = fetch_text_url(&url, "application/x-bibtex")?;
    let trimmed = bib.trim().to_string();
    if !trimmed.starts_with('@') {
        return Err("DOI endpoint did not return a valid BibTeX entry.".to_string());
    }
    Ok(trimmed)
}

#[tauri::command]
pub fn lookup_arxiv_bibtex(arxiv_id: String) -> Result<String, String> {
    let clean = arxiv_id
        .trim()
        .trim_start_matches("arXiv:")
        .trim_start_matches("arxiv:")
        .trim_start_matches("https://arxiv.org/abs/")
        .trim_start_matches("http://arxiv.org/abs/")
        .to_string();
    if clean.is_empty()
        || !clean
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '/' | '-' | '_'))
    {
        return Err("Enter a valid arXiv ID (for example: 2301.00001).".to_string());
    }
    let url = format!("https://export.arxiv.org/api/query?id_list={clean}");
    let xml = fetch_text_url(&url, "application/atom+xml")?;
    let entry_pos = xml
        .find("<entry>")
        .ok_or_else(|| format!("No arXiv entry found for '{clean}'."))?;
    let entry_xml = &xml[entry_pos..];
    let title = extract_xml_tag(entry_xml, "title")
        .ok_or_else(|| "arXiv entry did not include a title.".to_string())?;
    let authors = extract_xml_authors(entry_xml);
    let author_str = authors.join(" and ");
    let year = extract_xml_tag(entry_xml, "published")
        .map(|s| s.chars().take(4).collect::<String>())
        .unwrap_or_default();
    let key = normalize_bib_key(&author_str, &year, &title, &format!("arxiv{clean}"));
    Ok(format!(
        "@article{{{key},\n  author        = {{{author_str}}},\n  title         = {{{title}}},\n  year          = {{{year}}},\n  eprint        = {{{clean}}},\n  archivePrefix = {{arXiv}}\n}}"
    ))
}

#[tauri::command]
pub fn lookup_isbn_bibtex(isbn: String) -> Result<String, String> {
    let clean: String = isbn
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == 'X' || *c == 'x')
        .collect();
    if clean.len() != 10 && clean.len() != 13 {
        return Err("Enter a valid 10- or 13-digit ISBN.".to_string());
    }
    let url = format!("https://openlibrary.org/isbn/{clean}.json");
    let raw_json = fetch_text_url(&url, "application/json")?;
    let val: serde_json::Value = serde_json::from_str(&raw_json)
        .map_err(|err| format!("Could not parse OpenLibrary metadata: {err}"))?;
    let title = val
        .get("title")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Book metadata did not contain a title.".to_string())?;
    let publisher = val
        .get("publishers")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_str())
        .unwrap_or("Unknown Publisher");
    let year = val
        .get("publish_date")
        .and_then(|v| v.as_str())
        .and_then(|s| s.split(|c: char| !c.is_ascii_digit()).find(|tok| tok.len() == 4))
        .unwrap_or("");
    let key = normalize_bib_key("", year, title, &format!("isbn{clean}"));
    Ok(format!(
        "@book{{{key},\n  title     = {{{title}}},\n  publisher = {{{publisher}}},\n  year      = {{{year}}},\n  isbn      = {{{clean}}}\n}}"
    ))
}

#[tauri::command]
pub fn format_bib_file(
    bib_file: String,
    state: State<'_, ProjectState>,
) -> Result<String, String> {
    let root = state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;
    let target = if bib_file.trim().is_empty() {
        "refs.bib".to_string()
    } else {
        bib_file.trim().to_string()
    };
    let loaded = read_utf8_file(&root, &target)?;
    let formatted = format_bibtex_source(&loaded.content);
    write_utf8_atomic(&root, &target, &formatted)?;
    Ok(target)
}

#[tauri::command]
pub fn append_bib_entry(
    bib_file: String,
    entry_bibtex: String,
    state: State<'_, ProjectState>,
) -> Result<String, String> {
    let root = state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;

    let target_name = if bib_file.trim().is_empty() {
        "refs.bib".to_string()
    } else {
        bib_file.trim().to_string()
    };

    let parsed_new = parse_bib_entries(&entry_bibtex, &target_name);
    if parsed_new.is_empty() {
        return Err("Entry does not look like valid BibTeX (@type{key, ...}).".to_string());
    }
    let new_key = parsed_new[0].key.clone();

    let existing = match read_utf8_file(&root, &target_name) {
        Ok(fc) => fc.content,
        Err(_) => String::new(),
    };

    let existing_entries = parse_bib_entries(&existing, &target_name);
    if existing_entries.iter().any(|e| e.key == new_key) {
        return Err(format!(
            "Citation key '{new_key}' already exists in {target_name}."
        ));
    }

    let trimmed_entry = entry_bibtex.trim();
    let updated = if existing.trim().is_empty() {
        format!("{trimmed_entry}\n")
    } else {
        format!("{}\n\n{trimmed_entry}\n", existing.trim_end())
    };

    write_utf8_atomic(&root, &target_name, &updated)?;
    Ok(new_key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_normalizes_dois() {
        assert_eq!(
            normalize_and_validate_doi("https://doi.org/10.1145/12345.67890").unwrap(),
            "10.1145/12345.67890"
        );
        assert_eq!(
            normalize_and_validate_doi("doi: 10.1000/xyz123").unwrap(),
            "10.1000/xyz123"
        );
        assert!(normalize_and_validate_doi("--output /tmp/bad").is_err());
        assert!(normalize_and_validate_doi("not-a-doi").is_err());
        assert!(normalize_and_validate_doi("10.1234/has space").is_err());
    }

    #[test]
    fn parses_bibtex_and_detects_duplicates_unused_and_missing() {
        let bib = r#"
@article{knuth1984,
  title = {Literate Programming},
  author = {Knuth, Donald E.},
  year = {1984},
  doi = {10.1093/comjnl/27.2.97}
}
@article{knuth_dup,
  title = {Literate Programming},
  author = {Donald Knuth},
  year = {1984},
  doi = {10.1093/COMJNL/27.2.97}
}
@book{unused2020,
  title = {Never Cited Book},
  year = {2020}
}
"#;
        let tex = vec!["See \\cite{knuth1984} and \\citep{missing2025}. % \\cite{unused2020}".to_string()];
        let audit = analyze_references(&tex, &[("refs.bib".to_string(), bib.to_string())]);
        assert_eq!(audit.entries.len(), 3);
        assert!(!audit.duplicates.is_empty());
        assert!(audit.unused_keys.contains(&"unused2020".to_string()));
        assert_eq!(audit.missing_keys, vec!["missing2025".to_string()]);
    }

    #[test]
    fn formats_bibtex_and_normalizes_keys() {
        let messy = "@article{x1,\n  year={2024},\n  title={Fast Proofing Desk},\n  author={Doe, Jane}\n}\n";
        let out = format_bibtex_source(messy);
        assert!(out.contains("@article{doe2024fast,"));
        assert!(out.contains("author"));
        assert!(out.contains("title"));
    }
}
