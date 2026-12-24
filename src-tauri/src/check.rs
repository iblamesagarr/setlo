use crate::compile::CompileState;
use crate::project::{should_ignore_dir, ProjectState};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager, State};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum CheckStatus {
    Pass,
    Warn,
    Fail,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PaperSizeTarget {
    Any,
    A4,
    Letter,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CheckProfile {
    pub id: String,
    pub name: String,
    pub max_pages: u32,
    pub paper_size: PaperSizeTarget,
    pub min_margin_mm: f64,
    pub min_image_dpi: u32,
    pub max_overfull_pt: f64,
    pub warn_unused_figures: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CheckItem {
    pub id: String,
    pub label: String,
    pub status: CheckStatus,
    pub summary: String,
    pub details: Vec<String>,
    pub file: Option<String>,
    pub line: Option<u32>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CheckReport {
    pub profile_name: String,
    pub pass_count: usize,
    pub warn_count: usize,
    pub fail_count: usize,
    pub items: Vec<CheckItem>,
}

pub fn builtin_profiles() -> Vec<CheckProfile> {
    vec![
        CheckProfile {
            id: "college_report".to_string(),
            name: "College project report".to_string(),
            max_pages: 60,
            paper_size: PaperSizeTarget::A4,
            min_margin_mm: 20.0,
            min_image_dpi: 150,
            max_overfull_pt: 5.0,
            warn_unused_figures: true,
        },
        CheckProfile {
            id: "conference_paper".to_string(),
            name: "Conference paper".to_string(),
            max_pages: 8,
            paper_size: PaperSizeTarget::Letter,
            min_margin_mm: 15.0,
            min_image_dpi: 300,
            max_overfull_pt: 2.0,
            warn_unused_figures: true,
        },
        CheckProfile {
            id: "resume".to_string(),
            name: "One-page resume".to_string(),
            max_pages: 1,
            paper_size: PaperSizeTarget::Letter,
            min_margin_mm: 10.0,
            min_image_dpi: 150,
            max_overfull_pt: 2.0,
            warn_unused_figures: false,
        },
        CheckProfile {
            id: "ieee_conf".to_string(),
            name: "IEEE conference paper".to_string(),
            max_pages: 6,
            paper_size: PaperSizeTarget::Letter,
            min_margin_mm: 15.8,
            min_image_dpi: 300,
            max_overfull_pt: 1.5,
            warn_unused_figures: true,
        },
        CheckProfile {
            id: "acm_sig".to_string(),
            name: "ACM SIG proceedings".to_string(),
            max_pages: 10,
            paper_size: PaperSizeTarget::Letter,
            min_margin_mm: 19.0,
            min_image_dpi: 300,
            max_overfull_pt: 2.0,
            warn_unused_figures: true,
        },
        CheckProfile {
            id: "springer_lncs".to_string(),
            name: "Springer LNCS".to_string(),
            max_pages: 15,
            paper_size: PaperSizeTarget::A4,
            min_margin_mm: 22.0,
            min_image_dpi: 300,
            max_overfull_pt: 2.0,
            warn_unused_figures: true,
        },
        CheckProfile {
            id: "university_thesis".to_string(),
            name: "University thesis".to_string(),
            max_pages: 150,
            paper_size: PaperSizeTarget::A4,
            min_margin_mm: 25.0,
            min_image_dpi: 200,
            max_overfull_pt: 5.0,
            warn_unused_figures: true,
        },
    ]
}

fn custom_profiles_path(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|err| format!("Could not locate app data directory: {err}"))?;
    fs::create_dir_all(&base)
        .map_err(|err| format!("Could not create app data directory: {err}"))?;
    Ok(base.join("check_profiles.json"))
}

fn load_custom_profiles(path: &Path) -> Vec<CheckProfile> {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<CheckProfile>>(&s).ok())
        .unwrap_or_default()
}

pub fn check_orphaned_tex_files(tex_files: &[(String, String)]) -> CheckItem {
    let mut included = HashSet::new();
    for (root_path, content) in tex_files {
        let root_parent = Path::new(root_path).parent();
        for (arg, _) in extract_braced_args(content, &["\\input", "\\include", "\\subfile"]) {
            let norm = arg.replace('\\', "/");
            let no_ext = norm.strip_suffix(".tex").unwrap_or(&norm).to_ascii_lowercase();
            included.insert(no_ext.clone());
            if let Some(parent) = root_parent.filter(|p| !p.as_os_str().is_empty()) {
                let joined = format!(
                    "{}/{}",
                    parent.to_string_lossy().replace('\\', "/"),
                    no_ext
                )
                .to_ascii_lowercase();
                included.insert(joined);
            }
        }
    }

    let mut orphans = Vec::new();
    for (path, content) in tex_files {
        let clean = strip_tex_comments(content);
        if clean.contains("\\documentclass") {
            continue;
        }
        let no_ext = path.strip_suffix(".tex").unwrap_or(path).to_ascii_lowercase();
        let file_stem = Path::new(&no_ext)
            .file_name()
            .map(|n| n.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if !included.contains(&no_ext) && !included.contains(&file_stem) {
            orphans.push(path.clone());
        }
    }

    if orphans.is_empty() {
        CheckItem {
            id: "orphaned_tex".to_string(),
            label: "Orphaned .tex files".to_string(),
            status: CheckStatus::Pass,
            summary: "Every chapter/fragment .tex file is included by a root document.".to_string(),
            details: Vec::new(),
            file: None,
            line: None,
        }
    } else {
        let first = orphans[0].clone();
        CheckItem {
            id: "orphaned_tex".to_string(),
            label: "Orphaned .tex files".to_string(),
            status: CheckStatus::Warn,
            summary: format!("{} .tex fragment(s) are never \\input{{}}ed.", orphans.len()),
            details: orphans.into_iter().take(8).collect(),
            file: Some(first),
            line: Some(1),
        }
    }
}

pub fn check_unused_packages(tex_files: &[(String, String)]) -> CheckItem {
    let probes: &[(&str, &[&str])] = &[
        ("booktabs", &["\\toprule", "\\midrule", "\\bottomrule", "\\cmidrule"]),
        ("multirow", &["\\multirow"]),
        ("subcaption", &["\\begin{subfigure}", "\\subcaption"]),
        ("listings", &["\\begin{lstlisting}", "\\lstinputlisting", "\\lstinline"]),
        ("minted", &["\\begin{minted}", "\\mintinline", "\\inputminted"]),
        ("wrapfig", &["\\begin{wrapfigure}", "\\begin{wraptable}"]),
        ("siunitx", &["\\SI", "\\qty", "\\num", "\\ang", "\\unit", "S["]),
        ("longtable", &["\\begin{longtable}"]),
    ];

    let all_clean: String = tex_files
        .iter()
        .map(|(_, c)| strip_tex_comments(c))
        .collect::<Vec<_>>()
        .join("\n");

    let mut unused = Vec::new();
    for (path, content) in tex_files {
        for (idx, raw) in content.lines().enumerate() {
            let line = strip_tex_comments(raw);
            let Some(use_pos) = line.find("\\usepackage") else {
                continue;
            };
            let rest = &line[use_pos + "\\usepackage".len()..];
            let after_opt = if let Some(opt_rest) = rest.trim_start().strip_prefix('[') {
                opt_rest
                    .find(']')
                    .map(|c| &opt_rest[c + 1..])
                    .unwrap_or(rest)
            } else {
                rest
            };
            if let Some(open_rest) = after_opt.trim_start().strip_prefix('{') {
                if let Some(close) = open_rest.find('}') {
                    for pkg in open_rest[..close].split(',') {
                        let pkg_name = pkg.trim();
                        if let Some((_, markers)) = probes.iter().find(|(p, _)| *p == pkg_name) {
                            if !markers.iter().any(|m| all_clean.contains(m)) {
                                unused.push((pkg_name.to_string(), path.clone(), (idx + 1) as u32));
                            }
                        }
                    }
                }
            }
        }
    }

    if unused.is_empty() {
        CheckItem {
            id: "unused_packages".to_string(),
            label: "Unused packages".to_string(),
            status: CheckStatus::Pass,
            summary: "No obviously unused optional packages detected.".to_string(),
            details: Vec::new(),
            file: None,
            line: None,
        }
    } else {
        let first = unused[0].clone();
        CheckItem {
            id: "unused_packages".to_string(),
            label: "Unused packages".to_string(),
            status: CheckStatus::Warn,
            summary: format!("{} package(s) appear unused and may slow compiling.", unused.len()),
            details: unused
                .into_iter()
                .take(8)
                .map(|(p, f, l)| format!("{p} ({f}:{l})"))
                .collect(),
            file: Some(first.1),
            line: Some(first.2),
        }
    }
}

fn strip_tex_comments(source: &str) -> String {
    source
        .lines()
        .map(|line| {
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
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn extract_braced_args(text: &str, commands: &[&str]) -> Vec<(String, u32)> {
    let mut out = Vec::new();
    for (line_idx, raw_line) in text.lines().enumerate() {
        let line = strip_tex_comments(raw_line);
        for cmd in commands {
            let mut search_from = 0;
            while let Some(pos) = line[search_from..].find(cmd) {
                let abs_pos = search_from + pos + cmd.len();
                let rest = &line[abs_pos..];
                // Ensure command boundary (avoid matching \ref inside \reference)
                if let Some(first) = rest.chars().next() {
                    if first.is_ascii_alphabetic() {
                        search_from = abs_pos;
                        continue;
                    }
                }
                let trimmed = rest.trim_start();
                let after_opt = if trimmed.starts_with('[') {
                    // Skip one optional [...] block
                    trimmed
                        .find(']')
                        .map(|close| trimmed[close + 1..].trim_start())
                        .unwrap_or(trimmed)
                } else {
                    trimmed
                };
                if let Some(after_open) = after_opt.strip_prefix('{') {
                    if let Some(close) = after_open.find('}') {
                        let arg = after_open[..close].trim().to_string();
                        if !arg.is_empty() {
                            out.push((arg, (line_idx + 1) as u32));
                        }
                    }
                }
                search_from = abs_pos;
            }
        }
    }
    out
}

fn extract_includegraphics_with_width(text: &str) -> Vec<(String, Option<f64>, u32)> {
    let mut out = Vec::new();
    for (line_idx, raw_line) in text.lines().enumerate() {
        let line = strip_tex_comments(raw_line);
        let cmd = "\\includegraphics";
        let mut search_from = 0;
        while let Some(pos) = line[search_from..].find(cmd) {
            let abs_pos = search_from + pos + cmd.len();
            let rest = line[abs_pos..].trim_start();
            let mut width_inches: Option<f64> = None;
            let after_opt = if let Some(opt_rest) = rest.strip_prefix('[') {
                if let Some(close) = opt_rest.find(']') {
                    let opts = &opt_rest[..close];
                    if let Some(w_pos) = opts.find("width=") {
                        let val_str = &opts[w_pos + 6..];
                        let val_tok: String = val_str
                            .chars()
                            .take_while(|c| !matches!(c, ',' | ']' | ' '))
                            .collect();
                        width_inches = parse_width_estimate_inches(&val_tok);
                    }
                    opt_rest[close + 1..].trim_start()
                } else {
                    rest
                }
            } else {
                rest
            };
            if let Some(after_open) = after_opt.strip_prefix('{') {
                if let Some(close) = after_open.find('}') {
                    let path = after_open[..close].trim().replace('\\', "/");
                    if !path.is_empty() {
                        out.push((path, width_inches, (line_idx + 1) as u32));
                    }
                }
            }
            search_from = abs_pos;
        }
    }
    out
}

fn parse_width_estimate_inches(token: &str) -> Option<f64> {
    if let Some(frac) = token.strip_suffix("\\linewidth").or_else(|| token.strip_suffix("\\textwidth")) {
        let k = if frac.trim().is_empty() { 1.0 } else { frac.trim().parse::<f64>().ok()? };
        return Some((k * 6.5).max(0.5));
    }
    if let Some(frac) = token.strip_suffix("\\columnwidth") {
        let k = if frac.trim().is_empty() { 1.0 } else { frac.trim().parse::<f64>().ok()? };
        return Some((k * 3.25).max(0.5));
    }
    parse_length_to_mm(token).map(|mm| (mm / 25.4).max(0.5))
}

pub fn parse_length_to_mm(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    let split = trimmed
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))
        .unwrap_or(trimmed.len());
    let num: f64 = trimmed[..split].parse().ok()?;
    let unit = trimmed[split..].trim().to_ascii_lowercase();
    match unit.as_str() {
        "mm" => Some(num),
        "cm" => Some(num * 10.0),
        "in" => Some(num * 25.4),
        "pt" => Some(num * 25.4 / 72.27),
        "bp" => Some(num * 25.4 / 72.0),
        _ => None,
    }
}

pub fn check_undefined_references(tex_files: &[(String, String)]) -> CheckItem {
    let mut labels = HashSet::new();
    let mut refs = Vec::new();
    for (path, content) in tex_files {
        for (lbl, _) in extract_braced_args(content, &["\\label"]) {
            labels.insert(lbl);
        }
        for (target, line) in extract_braced_args(
            content,
            &["\\ref", "\\eqref", "\\pageref", "\\autoref", "\\cref", "\\Cref"],
        ) {
            for part in target.split(',') {
                let key = part.trim();
                if !key.is_empty() {
                    refs.push((key.to_string(), path.clone(), line));
                }
            }
        }
    }

    let missing: Vec<(String, String, u32)> = refs
        .into_iter()
        .filter(|(k, _, _)| !labels.contains(k))
        .collect();

    if missing.is_empty() {
        CheckItem {
            id: "undefined_references".to_string(),
            label: "References".to_string(),
            status: CheckStatus::Pass,
            summary: format!("All cross-references match a \\label ({} labels found).", labels.len()),
            details: Vec::new(),
            file: None,
            line: None,
        }
    } else {
        let first = &missing[0];
        let details = missing
            .iter()
            .take(8)
            .map(|(k, p, l)| format!("Missing \\label{{{k}}} referenced at {p}:{l}"))
            .collect();
        CheckItem {
            id: "undefined_references".to_string(),
            label: "References".to_string(),
            status: CheckStatus::Fail,
            summary: format!("{} undefined reference(s) found.", missing.len()),
            details,
            file: Some(first.1.clone()),
            line: Some(first.2),
        }
    }
}

pub fn check_undefined_citations(
    tex_files: &[(String, String)],
    bib_files: &[(String, String)],
) -> CheckItem {
    let mut keys = HashSet::new();
    for (_, bib) in bib_files {
        for line in bib.lines() {
            let t = line.trim();
            if let Some(after_at) = t.strip_prefix('@') {
                if let Some(brace) = after_at.find('{') {
                    let entry_type = after_at[..brace].trim().to_ascii_lowercase();
                    if matches!(entry_type.as_str(), "comment" | "preamble" | "string") {
                        continue;
                    }
                    let rest = &after_at[brace + 1..];
                    if let Some(comma) = rest.find(',') {
                        let key = rest[..comma].trim();
                        if !key.is_empty() {
                            keys.insert(key.to_string());
                        }
                    }
                }
            }
        }
    }

    let mut missing = Vec::new();
    for (path, content) in tex_files {
        for (raw, line) in extract_braced_args(
            content,
            &["\\cite", "\\citep", "\\citet", "\\parencite", "\\textcite", "\\autocite"],
        ) {
            for part in raw.split(',') {
                let k = part.trim();
                if !k.is_empty() && !keys.contains(k) {
                    missing.push((k.to_string(), path.clone(), line));
                }
            }
        }
    }

    if missing.is_empty() {
        CheckItem {
            id: "undefined_citations".to_string(),
            label: "Citations".to_string(),
            status: CheckStatus::Pass,
            summary: format!("All citations match .bib entries ({} entries).", keys.len()),
            details: Vec::new(),
            file: None,
            line: None,
        }
    } else {
        let first = &missing[0];
        let details = missing
            .iter()
            .take(8)
            .map(|(k, p, l)| format!("Unknown citation `{k}` at {p}:{l}"))
            .collect();
        CheckItem {
            id: "undefined_citations".to_string(),
            label: "Citations".to_string(),
            status: CheckStatus::Fail,
            summary: format!("{} undefined citation(s) found.", missing.len()),
            details,
            file: Some(first.1.clone()),
            line: Some(first.2),
        }
    }
}

pub fn check_overfull_boxes(raw_log: &str, max_overfull_pt: f64) -> CheckItem {
    let mut worst_pt: f64 = 0.0;
    let mut hits = Vec::new();
    for line in raw_log.lines() {
        if let Some(pos) = line.find("Overfull \\hbox (") {
            let rest = &line[pos + "Overfull \\hbox (".len()..];
            if let Some(end) = rest.find("pt too wide)") {
                if let Ok(pt) = rest[..end].trim().parse::<f64>() {
                    if pt > worst_pt {
                        worst_pt = pt;
                    }
                    if pt > max_overfull_pt {
                        hits.push(format!("{pt:.1} pt too wide: {}", line.trim()));
                    }
                }
            }
        }
    }

    if hits.is_empty() {
        CheckItem {
            id: "overfull_boxes".to_string(),
            label: "Overfull boxes".to_string(),
            status: CheckStatus::Pass,
            summary: if worst_pt > 0.0 {
                format!("Worst overflow is {worst_pt:.1} pt (limit {max_overfull_pt:.1} pt).")
            } else {
                "No overfull horizontal boxes reported.".to_string()
            },
            details: Vec::new(),
            file: None,
            line: None,
        }
    } else {
        CheckItem {
            id: "overfull_boxes".to_string(),
            label: "Overfull boxes".to_string(),
            status: if worst_pt >= max_overfull_pt * 3.0 {
                CheckStatus::Fail
            } else {
                CheckStatus::Warn
            },
            summary: format!(
                "{} box(es) exceed {max_overfull_pt:.1} pt (worst: {worst_pt:.1} pt).",
                hits.len()
            ),
            details: hits.into_iter().take(6).collect(),
            file: None,
            line: None,
        }
    }
}

fn resolve_figure_exists(ref_path: &str, existing_files: &HashSet<String>) -> Option<String> {
    let norm = ref_path.replace('\\', "/").trim_start_matches("./").to_string();
    if existing_files.contains(&norm) {
        return Some(norm);
    }
    for ext in ["png", "jpg", "jpeg", "pdf"] {
        let candidate = format!("{norm}.{ext}");
        if existing_files.contains(&candidate) {
            return Some(candidate);
        }
    }
    None
}

pub fn check_missing_and_unused_figures(
    tex_files: &[(String, String)],
    image_files: &[String],
    warn_unused: bool,
) -> (CheckItem, CheckItem) {
    let file_set: HashSet<String> = image_files.iter().cloned().collect();
    let mut used = HashSet::new();
    let mut missing = Vec::new();

    for (path, content) in tex_files {
        for (fig_ref, _, line) in extract_includegraphics_with_width(content) {
            if let Some(found) = resolve_figure_exists(&fig_ref, &file_set) {
                used.insert(found);
            } else {
                missing.push((fig_ref, path.clone(), line));
            }
        }
    }

    let missing_item = if missing.is_empty() {
        CheckItem {
            id: "missing_figures".to_string(),
            label: "Missing figures".to_string(),
            status: CheckStatus::Pass,
            summary: format!("All referenced figures exist ({} used).", used.len()),
            details: Vec::new(),
            file: None,
            line: None,
        }
    } else {
        let first = &missing[0];
        CheckItem {
            id: "missing_figures".to_string(),
            label: "Missing figures".to_string(),
            status: CheckStatus::Fail,
            summary: format!("{} referenced figure(s) are missing.", missing.len()),
            details: missing
                .iter()
                .take(8)
                .map(|(f, p, l)| format!("Missing `{f}` referenced at {p}:{l}"))
                .collect(),
            file: Some(first.1.clone()),
            line: Some(first.2),
        }
    };

    let unused: Vec<&String> = image_files.iter().filter(|f| !used.contains(*f)).collect();
    let unused_item = if unused.is_empty() || !warn_unused {
        CheckItem {
            id: "unused_figures".to_string(),
            label: "Unused figures".to_string(),
            status: CheckStatus::Pass,
            summary: if unused.is_empty() {
                "Every image file in the project is referenced.".to_string()
            } else {
                format!("{} unused image(s) ignored by profile.", unused.len())
            },
            details: Vec::new(),
            file: None,
            line: None,
        }
    } else {
        CheckItem {
            id: "unused_figures".to_string(),
            label: "Unused figures".to_string(),
            status: CheckStatus::Warn,
            summary: format!("{} image file(s) are not included in any .tex file.", unused.len()),
            details: unused.into_iter().take(8).cloned().collect(),
            file: None,
            line: None,
        }
    };

    (missing_item, unused_item)
}

pub fn parse_image_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    // PNG IHDR header
    if bytes.len() >= 24 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" && &bytes[12..16] == b"IHDR" {
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        return if w > 0 && h > 0 { Some((w, h)) } else { None };
    }
    // JPEG SOF0 / SOF2 marker scan
    if bytes.len() >= 4 && bytes[0] == 0xff && bytes[1] == 0xd8 {
        let mut i = 2usize;
        while i + 9 < bytes.len() {
            if bytes[i] != 0xff {
                i += 1;
                continue;
            }
            let marker = bytes[i + 1];
            i += 2;
            if marker == 0xd8 || marker == 0xd9 {
                continue;
            }
            if i + 2 > bytes.len() {
                break;
            }
            let seg_len = u16::from_be_bytes([bytes[i], bytes[i + 1]]) as usize;
            if matches!(marker, 0xc0 | 0xc1 | 0xc2) && i + 7 < bytes.len() {
                let h = u16::from_be_bytes([bytes[i + 3], bytes[i + 4]]) as u32;
                let w = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
                return if w > 0 && h > 0 { Some((w, h)) } else { None };
            }
            if seg_len < 2 {
                break;
            }
            i += seg_len;
        }
    }
    None
}

pub fn check_low_res_images(
    images: &[(String, u32, u32, f64)], // (path, px_width, px_height, printed_width_in)
    min_dpi: u32,
) -> CheckItem {
    let mut low = Vec::new();
    for (path, w, h, printed_in) in images {
        let dpi = (*w as f64) / printed_in.max(0.5);
        if dpi < min_dpi as f64 {
            low.push((
                path.clone(),
                format!("{path}: {w}x{h} px (~{dpi:.0} DPI at {printed_in:.1} in wide; need {min_dpi} DPI)"),
            ));
        }
    }

    if low.is_empty() {
        CheckItem {
            id: "image_resolution".to_string(),
            label: "Image resolution".to_string(),
            status: CheckStatus::Pass,
            summary: if images.is_empty() {
                "No raster images to check.".to_string()
            } else {
                format!("All {} raster image(s) meet {min_dpi} DPI.", images.len())
            },
            details: Vec::new(),
            file: None,
            line: None,
        }
    } else {
        let first_file = low[0].0.clone();
        CheckItem {
            id: "image_resolution".to_string(),
            label: "Image resolution".to_string(),
            status: CheckStatus::Warn,
            summary: format!("{} image(s) look below {min_dpi} DPI.", low.len()),
            details: low.into_iter().map(|(_, d)| d).collect(),
            file: Some(first_file),
            line: None,
        }
    }
}

pub fn check_unembedded_fonts(pdf_bytes: Option<&[u8]>) -> CheckItem {
    let Some(bytes) = pdf_bytes else {
        return CheckItem {
            id: "embedded_fonts".to_string(),
            label: "Embedded fonts".to_string(),
            status: CheckStatus::Warn,
            summary: "Compile the document to inspect embedded fonts.".to_string(),
            details: Vec::new(),
            file: None,
            line: None,
        };
    };

    let text = String::from_utf8_lossy(bytes);
    let mut unembedded = Vec::new();
    let mut total_descriptors = 0usize;

    let mut search_from = 0;
    while let Some(pos) = text[search_from..].find("/FontDescriptor") {
        let abs = search_from + pos;
        search_from = abs + "/FontDescriptor".len();
        let slice_end = (abs + 600).min(text.len());
        let window = &text[abs..slice_end];
        if !window.contains("/FontName") {
            continue;
        }
        total_descriptors += 1;
        let has_font_file = window.contains("/FontFile")
            || window.contains("/FontFile2")
            || window.contains("/FontFile3");
        if !has_font_file {
            let name = window
                .find("/FontName")
                .and_then(|p| {
                    let rest = &window[p + "/FontName".len()..].trim_start();
                    let after_slash = rest.strip_prefix('/')?;
                    let tok: String = after_slash
                        .chars()
                        .take_while(|c| !c.is_whitespace() && *c != '/' && *c != '>')
                        .collect();
                    Some(tok)
                })
                .unwrap_or_else(|| "Unknown".to_string());
            unembedded.push(name);
        }
    }

    if unembedded.is_empty() {
        CheckItem {
            id: "embedded_fonts".to_string(),
            label: "Embedded fonts".to_string(),
            status: CheckStatus::Pass,
            summary: if total_descriptors > 0 {
                format!("All {total_descriptors} inspected font descriptor(s) are embedded.")
            } else {
                "No unembedded font descriptors detected.".to_string()
            },
            details: Vec::new(),
            file: None,
            line: None,
        }
    } else {
        CheckItem {
            id: "embedded_fonts".to_string(),
            label: "Embedded fonts".to_string(),
            status: CheckStatus::Fail,
            summary: format!("{} font(s) appear unembedded.", unembedded.len()),
            details: unembedded,
            file: None,
            line: None,
        }
    }
}

pub fn count_pdf_pages(pdf_bytes: &[u8]) -> u32 {
    let text = String::from_utf8_lossy(pdf_bytes);
    let mut count = 0u32;
    let mut search_from = 0;
    while let Some(pos) = text[search_from..].find("/Type") {
        let abs = search_from + pos + "/Type".len();
        search_from = abs;
        let rest = text[abs..].trim_start();
        if let Some(after_page) = rest.strip_prefix("/Page") {
            let next = after_page.chars().next();
            if !matches!(next, Some('s') | Some('L') | Some('M') | Some('N')) {
                count += 1;
            }
        }
    }
    count
}

pub fn extract_pdf_media_box(pdf_bytes: &[u8]) -> Option<(f64, f64)> {
    let text = String::from_utf8_lossy(pdf_bytes);
    let pos = text.find("/MediaBox")?;
    let rest = text[pos + "/MediaBox".len()..].trim_start();
    let inner = rest.strip_prefix('[')?;
    let close = inner.find(']')?;
    let nums: Vec<f64> = inner[..close]
        .split_whitespace()
        .filter_map(|t| t.parse::<f64>().ok())
        .collect();
    if nums.len() >= 4 {
        Some(((nums[2] - nums[0]).abs(), (nums[3] - nums[1]).abs()))
    } else {
        None
    }
}

pub fn check_page_limit(pdf_bytes: Option<&[u8]>, max_pages: u32) -> CheckItem {
    let Some(bytes) = pdf_bytes else {
        return CheckItem {
            id: "page_limit".to_string(),
            label: "Page limit".to_string(),
            status: CheckStatus::Warn,
            summary: "Compile the document to verify page count.".to_string(),
            details: Vec::new(),
            file: None,
            line: None,
        };
    };
    let pages = count_pdf_pages(bytes);
    if pages == 0 {
        return CheckItem {
            id: "page_limit".to_string(),
            label: "Page limit".to_string(),
            status: CheckStatus::Warn,
            summary: "Could not read page count from PDF bytes.".to_string(),
            details: Vec::new(),
            file: None,
            line: None,
        };
    }
    if pages <= max_pages {
        CheckItem {
            id: "page_limit".to_string(),
            label: "Page limit".to_string(),
            status: CheckStatus::Pass,
            summary: format!("{pages} page(s) (limit: {max_pages})."),
            details: Vec::new(),
            file: None,
            line: None,
        }
    } else {
        CheckItem {
            id: "page_limit".to_string(),
            label: "Page limit".to_string(),
            status: CheckStatus::Fail,
            summary: format!("{pages} page(s) exceeds the {max_pages}-page limit."),
            details: Vec::new(),
            file: None,
            line: None,
        }
    }
}

pub fn check_paper_size(pdf_bytes: Option<&[u8]>, target: PaperSizeTarget) -> CheckItem {
    let Some(bytes) = pdf_bytes else {
        return CheckItem {
            id: "paper_size".to_string(),
            label: "Paper size".to_string(),
            status: CheckStatus::Warn,
            summary: "Compile the document to verify paper size.".to_string(),
            details: Vec::new(),
            file: None,
            line: None,
        };
    };
    let Some((w, h)) = extract_pdf_media_box(bytes) else {
        return CheckItem {
            id: "paper_size".to_string(),
            label: "Paper size".to_string(),
            status: CheckStatus::Warn,
            summary: "Could not detect /MediaBox dimensions from PDF.".to_string(),
            details: Vec::new(),
            file: None,
            line: None,
        };
    };
    let is_a4 = (w - 595.28).abs() < 4.0 && (h - 841.89).abs() < 4.0;
    let is_letter = (w - 612.0).abs() < 4.0 && (h - 792.0).abs() < 4.0;
    let detected = if is_a4 {
        "A4"
    } else if is_letter {
        "US Letter"
    } else {
        "Custom"
    };

    let matches = match target {
        PaperSizeTarget::Any => true,
        PaperSizeTarget::A4 => is_a4,
        PaperSizeTarget::Letter => is_letter,
    };

    if matches {
        CheckItem {
            id: "paper_size".to_string(),
            label: "Paper size".to_string(),
            status: CheckStatus::Pass,
            summary: format!("{detected} ({w:.0}×{h:.0} pt)."),
            details: Vec::new(),
            file: None,
            line: None,
        }
    } else {
        let expected = match target {
            PaperSizeTarget::A4 => "A4",
            PaperSizeTarget::Letter => "US Letter",
            PaperSizeTarget::Any => "Any",
        };
        CheckItem {
            id: "paper_size".to_string(),
            label: "Paper size".to_string(),
            status: CheckStatus::Fail,
            summary: format!("Detected {detected} ({w:.0}×{h:.0} pt); profile expects {expected}."),
            details: Vec::new(),
            file: None,
            line: None,
        }
    }
}

pub fn check_margins(tex_files: &[(String, String)], min_margin_mm: f64) -> CheckItem {
    let mut found: Option<(f64, String, u32)> = None;
    for (path, content) in tex_files {
        for (idx, raw_line) in content.lines().enumerate() {
            let line = strip_tex_comments(raw_line);
            if line.contains("\\usepackage") && line.contains("geometry") {
                if let (Some(open), Some(close)) = (line.find('['), line.find(']')) {
                    if close > open {
                        let opts = &line[open + 1..close];
                        let mut min_val: Option<f64> = None;
                        for part in opts.split(',') {
                            let kv = part.trim();
                            for key in ["margin=", "left=", "right=", "top=", "bottom="] {
                                if let Some(val) = kv.strip_prefix(key) {
                                    if let Some(mm) = parse_length_to_mm(val) {
                                        min_val = Some(min_val.map_or(mm, |prev| prev.min(mm)));
                                    }
                                }
                            }
                        }
                        if let Some(mm) = min_val {
                            found = Some((mm, path.clone(), (idx + 1) as u32));
                        }
                    }
                }
            } else if found.is_none() && line.contains("\\usepackage") && line.contains("{fullpage}") {
                found = Some((25.4, path.clone(), (idx + 1) as u32));
            }
        }
    }

    match found {
        Some((mm, file, line)) if mm + 0.05 >= min_margin_mm => CheckItem {
            id: "margins".to_string(),
            label: "Margins".to_string(),
            status: CheckStatus::Pass,
            summary: format!("Smallest declared margin is {mm:.1} mm (min {min_margin_mm:.1} mm)."),
            details: Vec::new(),
            file: Some(file),
            line: Some(line),
        },
        Some((mm, file, line)) => CheckItem {
            id: "margins".to_string(),
            label: "Margins".to_string(),
            status: CheckStatus::Fail,
            summary: format!("Margin {mm:.1} mm is smaller than profile minimum {min_margin_mm:.1} mm."),
            details: Vec::new(),
            file: Some(file),
            line: Some(line),
        },
        None => CheckItem {
            id: "margins".to_string(),
            label: "Margins".to_string(),
            status: CheckStatus::Warn,
            summary: "No explicit geometry/fullpage margin found; using LaTeX class defaults.".to_string(),
            details: Vec::new(),
            file: None,
            line: None,
        },
    }
}

fn collect_project_files(root: &Path, current: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if ft.is_dir() {
            if !should_ignore_dir(&name) {
                collect_project_files(root, &path, out);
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
pub fn default_check_profiles() -> Vec<CheckProfile> {
    builtin_profiles()
}

#[tauri::command]
pub fn load_check_profiles(app: AppHandle) -> Result<Vec<CheckProfile>, String> {
    let mut merged = builtin_profiles();
    let path = custom_profiles_path(&app)?;
    for custom in load_custom_profiles(&path) {
        if let Some(existing) = merged.iter_mut().find(|p| p.id == custom.id) {
            *existing = custom;
        } else {
            merged.push(custom);
        }
    }
    Ok(merged)
}

#[tauri::command]
pub fn save_custom_check_profile(
    profile: CheckProfile,
    app: AppHandle,
) -> Result<Vec<CheckProfile>, String> {
    let path = custom_profiles_path(&app)?;
    let mut custom = load_custom_profiles(&path);
    if let Some(existing) = custom.iter_mut().find(|p| p.id == profile.id) {
        *existing = profile;
    } else {
        custom.push(profile);
    }
    let json = serde_json::to_string_pretty(&custom)
        .map_err(|err| format!("Could not serialize check profiles: {err}"))?;
    fs::write(&path, json).map_err(|err| format!("Could not save check profiles: {err}"))?;
    load_check_profiles(app)
}

#[tauri::command]
pub fn run_submission_check(
    profile: CheckProfile,
    project_state: State<'_, ProjectState>,
    compile_state: State<'_, CompileState>,
) -> Result<CheckReport, String> {
    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;

    let mut all_paths = Vec::new();
    collect_project_files(&root, &root, &mut all_paths);

    let mut tex_files = Vec::new();
    let mut bib_files = Vec::new();
    let mut image_paths = Vec::new();

    for path in all_paths {
        let Some(rel) = rel_posix(&root, &path) else {
            continue;
        };
        let lower = rel.to_ascii_lowercase();
        if lower.ends_with(".tex") {
            if let Ok(content) = fs::read_to_string(&path) {
                tex_files.push((rel, content));
            }
        } else if lower.ends_with(".bib") {
            if let Ok(content) = fs::read_to_string(&path) {
                bib_files.push((rel, content));
            }
        } else if lower.ends_with(".png")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".pdf")
        {
            image_paths.push(rel);
        }
    }

    let pdf_bytes = compile_state.get_last_pdf();
    let raw_log = compile_state.get_last_log();

    let mut width_map = std::collections::HashMap::new();
    for (_, content) in &tex_files {
        for (fig_ref, width_opt, _) in extract_includegraphics_with_width(content) {
            if let Some(w) = width_opt {
                width_map.insert(fig_ref, w);
            }
        }
    }

    let mut raster_info = Vec::new();
    for img_rel in &image_paths {
        let lower = img_rel.to_ascii_lowercase();
        if !lower.ends_with(".png") && !lower.ends_with(".jpg") && !lower.ends_with(".jpeg") {
            continue;
        }
        let full = root.join(img_rel);
        if let Ok(bytes) = fs::read(&full) {
            if let Some((w, h)) = parse_image_dimensions(&bytes) {
                let stem_key = img_rel
                    .rsplit_once('.')
                    .map(|(s, _)| s)
                    .unwrap_or(img_rel.as_str());
                let printed_in = width_map
                    .get(img_rel)
                    .or_else(|| width_map.get(stem_key))
                    .copied()
                    .unwrap_or(5.0);
                raster_info.push((img_rel.clone(), w, h, printed_in));
            }
        }
    }

    let (missing_fig, unused_fig) =
        check_missing_and_unused_figures(&tex_files, &image_paths, profile.warn_unused_figures);

    let items = vec![
        check_undefined_references(&tex_files),
        check_undefined_citations(&tex_files, &bib_files),
        check_overfull_boxes(&raw_log, profile.max_overfull_pt),
        missing_fig,
        unused_fig,
        check_low_res_images(&raster_info, profile.min_image_dpi),
        check_unembedded_fonts(pdf_bytes.as_deref()),
        check_page_limit(pdf_bytes.as_deref(), profile.max_pages),
        check_paper_size(pdf_bytes.as_deref(), profile.paper_size),
        check_margins(&tex_files, profile.min_margin_mm),
        check_orphaned_tex_files(&tex_files),
        check_unused_packages(&tex_files),
    ];

    let pass_count = items.iter().filter(|i| i.status == CheckStatus::Pass).count();
    let warn_count = items.iter().filter(|i| i.status == CheckStatus::Warn).count();
    let fail_count = items.iter().filter(|i| i.status == CheckStatus::Fail).count();

    Ok(CheckReport {
        profile_name: profile.name,
        pass_count,
        warn_count,
        fail_count,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_pdf(page_count: u32, media_box: &str, font_descriptor: &str) -> Vec<u8> {
        let mut s = format!("%PDF-1.4\n1 0 obj << /Type /Pages /Count {page_count} >> endobj\n");
        for i in 0..page_count {
            s.push_str(&format!(
                "{} 0 obj << /Type /Page /MediaBox [{media_box}] >> endobj\n",
                i + 2
            ));
        }
        s.push_str(font_descriptor);
        s.into_bytes()
    }

    #[test]
    fn references_pass_and_fail() {
        let ok = vec![("main.tex".to_string(), "\\label{sec:a} See \\ref{sec:a}.".to_string())];
        assert_eq!(check_undefined_references(&ok).status, CheckStatus::Pass);

        let bad = vec![("main.tex".to_string(), "See \\ref{sec:missing}.".to_string())];
        assert_eq!(check_undefined_references(&bad).status, CheckStatus::Fail);
    }

    #[test]
    fn citations_pass_and_fail() {
        let bibs = vec![("refs.bib".to_string(), "@article{knuth84, title={LP}}".to_string())];
        let ok = vec![("main.tex".to_string(), "Cite \\cite{knuth84}.".to_string())];
        assert_eq!(check_undefined_citations(&ok, &bibs).status, CheckStatus::Pass);

        let bad = vec![("main.tex".to_string(), "Cite \\citep{ghost99}.".to_string())];
        assert_eq!(check_undefined_citations(&bad, &bibs).status, CheckStatus::Fail);
    }

    #[test]
    fn overfull_boxes_pass_and_warn() {
        assert_eq!(check_overfull_boxes("Clean log", 2.0).status, CheckStatus::Pass);
        assert_eq!(
            check_overfull_boxes("Overfull \\hbox (4.5pt too wide) in paragraph", 2.0).status,
            CheckStatus::Warn
        );
    }

    #[test]
    fn figures_missing_and_unused_pass_and_fail() {
        let tex_ok = vec![("main.tex".to_string(), "\\includegraphics{figs/a}".to_string())];
        let imgs_ok = vec!["figs/a.png".to_string()];
        let (m, u) = check_missing_and_unused_figures(&tex_ok, &imgs_ok, true);
        assert_eq!(m.status, CheckStatus::Pass);
        assert_eq!(u.status, CheckStatus::Pass);

        let tex_bad = vec![("main.tex".to_string(), "\\includegraphics{figs/missing.png}".to_string())];
        let imgs_bad = vec!["figs/unused.png".to_string()];
        let (m2, u2) = check_missing_and_unused_figures(&tex_bad, &imgs_bad, true);
        assert_eq!(m2.status, CheckStatus::Fail);
        assert_eq!(u2.status, CheckStatus::Warn);
    }

    #[test]
    fn image_resolution_pass_and_fail() {
        let hi = vec![("hi.png".to_string(), 1800, 1200, 5.0)]; // 360 DPI
        assert_eq!(check_low_res_images(&hi, 300).status, CheckStatus::Pass);

        let lo = vec![("lo.png".to_string(), 400, 300, 5.0)]; // 80 DPI
        assert_eq!(check_low_res_images(&lo, 150).status, CheckStatus::Warn);
    }

    #[test]
    fn parses_png_header_dimensions() {
        let mut png = Vec::from(&b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR"[..]);
        png.extend_from_slice(&800u32.to_be_bytes());
        png.extend_from_slice(&600u32.to_be_bytes());
        assert_eq!(parse_image_dimensions(&png), Some((800, 600)));
    }

    #[test]
    fn unembedded_fonts_pass_and_fail() {
        let embedded = fake_pdf(
            1,
            "0 0 612 792",
            "<< /Type /FontDescriptor /FontName /LMRoman10 /FontFile3 10 0 R >>",
        );
        assert_eq!(check_unembedded_fonts(Some(&embedded)).status, CheckStatus::Pass);

        let unembedded = fake_pdf(
            1,
            "0 0 612 792",
            "<< /Type /FontDescriptor /FontName /Helvetica >>",
        );
        assert_eq!(check_unembedded_fonts(Some(&unembedded)).status, CheckStatus::Fail);
    }

    #[test]
    fn page_limit_pass_and_fail() {
        let two_pg = fake_pdf(2, "0 0 612 792", "");
        assert_eq!(check_page_limit(Some(&two_pg), 4).status, CheckStatus::Pass);
        assert_eq!(check_page_limit(Some(&two_pg), 1).status, CheckStatus::Fail);
    }

    #[test]
    fn paper_size_pass_and_fail() {
        let letter = fake_pdf(1, "0 0 612 792", "");
        assert_eq!(check_paper_size(Some(&letter), PaperSizeTarget::Letter).status, CheckStatus::Pass);
        assert_eq!(check_paper_size(Some(&letter), PaperSizeTarget::A4).status, CheckStatus::Fail);
    }

    #[test]
    fn margins_pass_and_fail() {
        let ok = vec![("main.tex".to_string(), "\\usepackage[margin=1in]{geometry}\n".to_string())];
        assert_eq!(check_margins(&ok, 20.0).status, CheckStatus::Pass);

        let tight = vec![("main.tex".to_string(), "\\usepackage[left=8mm,right=10mm]{geometry}\n".to_string())];
        assert_eq!(check_margins(&tight, 15.0).status, CheckStatus::Fail);
    }

    #[test]
    fn orphaned_tex_and_unused_packages_pass_and_warn() {
        let good = vec![
            ("main.tex".to_string(), "\\documentclass{article}\\usepackage{booktabs}\\begin{document}\\input{ch1}\\toprule\\end{document}".to_string()),
            ("ch1.tex".to_string(), "Hello".to_string()),
        ];
        assert_eq!(check_orphaned_tex_files(&good).status, CheckStatus::Pass);
        assert_eq!(check_unused_packages(&good).status, CheckStatus::Pass);

        let bad = vec![
            ("main.tex".to_string(), "\\documentclass{article}\\usepackage{booktabs}\\begin{document}Hi\\end{document}".to_string()),
            ("orphan.tex".to_string(), "Unreferenced chapter".to_string()),
        ];
        assert_eq!(check_orphaned_tex_files(&bad).status, CheckStatus::Warn);
        assert_eq!(check_unused_packages(&bad).status, CheckStatus::Warn);
    }
}
