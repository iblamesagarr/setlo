use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::project::should_ignore_dir;

const MAX_STAGE_FILE_BYTES: u64 = 30 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatResult {
    pub content: String,
    pub notes: Vec<String>,
}

/// Decodes raw bytes into UTF-8, stripping a leading UTF-8 BOM or falling back
/// to Windows-1252 / Latin-1 for legacy .tex files.
pub fn decode_tex_bytes(bytes: &[u8]) -> (String, Vec<String>) {
    let mut notes = Vec::new();
    let mut slice = bytes;
    if slice.starts_with(&[0xEF, 0xBB, 0xBF]) {
        slice = &slice[3..];
        notes.push("Stripped UTF-8 BOM".to_string());
    }
    if let Ok(utf8) = std::str::from_utf8(slice) {
        return (utf8.to_string(), notes);
    }

    // Fallback: decode CP1252 smart punctuation + Latin-1 bytes cleanly to UTF-8.
    let mut out = String::with_capacity(slice.len() + 16);
    for &b in slice {
        let ch = match b {
            0x80 => '\u{20AC}', // €
            0x85 => '\u{2026}', // …
            0x91 => '\u{2018}', // ‘
            0x92 => '\u{2019}', // ’
            0x93 => '\u{201C}', // “
            0x94 => '\u{201D}', // ”
            0x95 => '\u{2022}', // •
            0x96 => '\u{2013}', // –
            0x97 => '\u{2014}', // —
            0x99 => '\u{2122}', // ™
            0xA0 => ' ',
            other => other as char,
        };
        out.push(ch);
    }
    notes.push("Converted legacy Windows-1252/Latin-1 encoding to UTF-8".to_string());
    (out, notes)
}

fn strip_comment(line: &str) -> &str {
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

pub fn has_documentclass(source: &str) -> bool {
    let cleaned: String = source
        .lines()
        .map(strip_comment)
        .collect::<Vec<_>>()
        .join("\n");
    let mut search_from = 0;
    while let Some(rel_pos) = cleaned[search_from..].find("\\documentclass") {
        let start = search_from + rel_pos + "\\documentclass".len();
        let rest = cleaned[start..].trim_start();
        if rest.starts_with('[') || rest.starts_with('{') {
            return true;
        }
        search_from = start;
    }
    false
}

fn has_begin_document(source: &str) -> bool {
    source
        .lines()
        .any(|raw| strip_comment(raw).contains("\\begin{document}"))
}

fn extract_loaded_packages(source: &str) -> HashSet<String> {
    let mut loaded = HashSet::new();
    for raw in source.lines() {
        let line = strip_comment(raw);
        let Some(pos) = line.find("\\usepackage") else {
            continue;
        };
        let rest = line[pos + "\\usepackage".len()..].trim_start();
        let after_opt = if let Some(opt_rest) = rest.strip_prefix('[') {
            opt_rest
                .find(']')
                .map(|c| opt_rest[c + 1..].trim_start())
                .unwrap_or(rest)
        } else {
            rest
        };
        if let Some(after_open) = after_opt.strip_prefix('{') {
            if let Some(close) = after_open.find('}') {
                for pkg in after_open[..close].split(',') {
                    let clean = pkg.trim().to_ascii_lowercase();
                    if !clean.is_empty() {
                        loaded.insert(clean);
                    }
                }
            }
        }
    }
    loaded
}

fn detect_missing_packages(source: &str, log: &str) -> Vec<&'static str> {
    let loaded = extract_loaded_packages(source);
    let clean_src: String = source
        .lines()
        .map(strip_comment)
        .collect::<Vec<_>>()
        .join("\n");

    let rules: &[(&str, &str, &[&str])] = &[
        ("multirow", "multirow", &["\\multirow"]),
        ("booktabs", "booktabs", &["\\toprule", "\\midrule", "\\bottomrule", "\\cmidrule"]),
        ("graphicx", "graphicx", &["\\includegraphics"]),
        ("tabularx", "tabularx", &["\\begin{tabularx}"]),
        ("longtable", "longtable", &["\\begin{longtable}"]),
        ("wrapfig", "wrapfig", &["\\begin{wrapfigure}", "\\begin{wraptable}"]),
        ("subcaption", "subcaption", &["\\begin{subfigure}", "\\subcaption"]),
        ("adjustbox", "adjustbox", &["\\begin{adjustbox}", "\\adjustbox"]),
        ("listings", "listings", &["\\begin{lstlisting}", "\\lstinline"]),
        ("tikz", "tikz", &["\\begin{tikzpicture}", "\\tikz"]),
        ("hyperref", "hyperref", &["\\href{", "\\url{"]),
        ("xcolor", "xcolor", &["\\textcolor{", "\\colorbox{", "\\definecolor{", "\\rowcolor{"]),
        ("amssymb", "amssymb", &["\\mathbb{", "\\checkmark"]),
        ("amsmath", "amsmath", &["\\begin{align}", "\\begin{align*}", "\\begin{gather}", "\\text{"]),
        ("siunitx", "siunitx", &["\\SI{", "\\qty{", "\\num{"]),
        ("placeins", "placeins", &["\\FloatBarrier"]),
        ("ulem", "ulem", &["\\sout{", "\\uline{"]),
        ("lipsum", "lipsum", &["\\lipsum"]),
        ("blindtext", "blindtext", &["\\blindtext"]),
        ("fontawesome5", "fontawesome5", &["\\faGithub", "\\faLinkedin", "\\faEnvelope", "\\faPhone"]),
        ("verbatim", "verbatim", &["\\begin{comment}"]),
        ("enumitem", "enumitem", &["\\setlist"]),
        ("titlesec", "titlesec", &["\\titleformat", "\\titlespacing"]),
        ("fancyhdr", "fancyhdr", &["\\fancyhf", "\\fancyhead", "\\fancyfoot"]),
        ("algorithm", "algorithm", &["\\begin{algorithm}"]),
        ("algpseudocode", "algpseudocode", &["\\begin{algorithmic}"]),
        ("algorithm2e", "algorithm2e", &["\\SetKw"]),
        ("float", "float", &["[H]"]),
    ];

    let mut needed = Vec::new();
    for (pkg, check_name, markers) in rules {
        if loaded.contains(*check_name) {
            continue;
        }
        // Special case: xcolor covers color too
        if *pkg == "xcolor" && loaded.contains("color") && !clean_src.contains("\\rowcolor") {
            continue;
        }
        // Don't double-inject xcolor without [table] if \rowcolor is used
        let matched_in_src = markers.iter().any(|m| clean_src.contains(m));
        let matched_in_log = markers.iter().any(|m| log.contains(m));
        if matched_in_src || matched_in_log {
            if *pkg == "xcolor" && clean_src.contains("\\rowcolor") {
                needed.push("[table]xcolor");
            } else {
                needed.push(*pkg);
            }
        }
    }
    needed
}

fn format_usepackage(spec: &str) -> String {
    if let Some(pkg) = spec.strip_prefix("[table]") {
        format!("\\usepackage[table]{{{pkg}}}")
    } else {
        format!("\\usepackage{{{spec}}}")
    }
}

/// Inserts a single-line compatibility snippet right after `\documentclass[...]{...}`
/// without adding any newline so line numbers remain 1:1 with the user's file.
fn inject_after_documentclass(source: &str, injection: &str) -> (String, bool) {
    let eol = if source.contains("\r\n") { "\r\n" } else { "\n" };
    let mut injected = false;
    let mut out = Vec::new();
    for line in source.lines() {
        if !injected {
            let clean = strip_comment(line);
            if let Some(dc_pos) = clean.find("\\documentclass") {
                let after_dc = &line[dc_pos + "\\documentclass".len()..];
                let mut offset = dc_pos + "\\documentclass".len();
                let mut rest = after_dc;
                if let Some(opt_ws) = rest.find(|c: char| !c.is_whitespace()) {
                    offset += opt_ws;
                    rest = &rest[opt_ws..];
                }
                if rest.starts_with('[') {
                    if let Some(close_opt) = rest.find(']') {
                        offset += close_opt + 1;
                        rest = &rest[close_opt + 1..];
                    }
                }
                if let Some(arg_ws) = rest.find(|c: char| !c.is_whitespace()) {
                    offset += arg_ws;
                    rest = &rest[arg_ws..];
                }
                if rest.starts_with('{') {
                    if let Some(close_arg) = rest.find('}') {
                        let insert_at = offset + close_arg + 1;
                        let mut updated = String::with_capacity(line.len() + injection.len());
                        updated.push_str(&line[..insert_at]);
                        updated.push_str(injection);
                        updated.push_str(&line[insert_at..]);
                        out.push(updated);
                        injected = true;
                        continue;
                    }
                }
            }
        }
        out.push(line.to_string());
    }
    let mut joined = out.join(eol);
    if source.ends_with('\n') {
        joined.push_str(eol);
    }
    (joined, injected)
}

/// Applies non-destructive XeTeX/Tectonic compatibility transforms to a `.tex` file.
/// Never alters line counts (so SyncTeX and Error Coach line numbers stay aligned).
pub fn prepare_compat_tex(raw_bytes: &[u8], first_pass_log: &str, is_entry: bool) -> CompatResult {
    let (decoded, mut notes) = decode_tex_bytes(raw_bytes);
    let eol = if decoded.contains("\r\n") { "\r\n" } else { "\n" };

    // 1. Neutralize pdfTeX-only packages on the same line so Unicode dashes/quotes work natively.
    let mut lines_out = Vec::new();
    let mut neutralized_pkg = false;
    for line in decoded.lines() {
        let trimmed = line.trim();
        let is_pdftex_pkg = !trimmed.starts_with('%')
            && (trimmed.contains("\\usepackage{cmap}")
                || (trimmed.contains("\\usepackage") && trimmed.contains("{inputenc}"))
                || (trimmed.contains("\\usepackage[T1]{fontenc}")
                    || trimmed.contains("\\usepackage[OT1]{fontenc}")));
        if is_pdftex_pkg {
            neutralized_pkg = true;
            lines_out.push(format!("% [setlo-compat] {line}"));
        } else {
            lines_out.push(line.to_string());
        }
    }
    if neutralized_pkg {
        notes.push("Disabled pdfTeX-only encoding package (cmap/inputenc/T1 fontenc) for native XeTeX Unicode".to_string());
    }

    let mut content = lines_out.join(eol);
    if decoded.ends_with('\n') {
        content.push_str(eol);
    }

    if !is_entry {
        return CompatResult { content, notes };
    }

    // 2. Wrap bare chapter/snippet fragments (or add missing \documentclass when \begin{document} exists).
    if !has_documentclass(&content) {
        if has_begin_document(&content) {
            let prefix = "\\documentclass[11pt]{article} ";
            notes.push("Added temporary article \\documentclass because \\documentclass was missing or commented out".to_string());
            return CompatResult {
                content: format!("{prefix}{content}"),
                notes,
            };
        }
        let prefix = "\\documentclass[11pt]{article}\\usepackage[margin=22mm]{geometry}\\usepackage{amsmath,amssymb,graphicx,booktabs,hyperref,xcolor,tabularx,multirow,enumitem}\\begin{document} ";
        let suffix = format!("{eol}\\end{{document}}{eol}");
        notes.push("Wrapped fragment (no \\documentclass) in a temporary article document".to_string());
        return CompatResult {
            content: format!("{prefix}{content}{suffix}"),
            notes,
        };
    }

    // 3. Prepend single-line pdfTeX primitive compatibility shim (zero added newlines).
    let needs_pdftex_shim = content.contains("glyphtounicode")
        || content.contains("\\pdfgentounicode")
        || content.contains("\\pdfglyphtounicode")
        || content.contains("\\pdfoutput")
        || content.contains("\\pdfcompresslevel")
        || content.contains("\\pdfobjcompresslevel")
        || content.contains("\\pdfminorversion")
        || content.contains("\\pdfinclusioncopyfonts")
        || content.contains("\\pdfimageresolution")
        || content.contains("\\pdfpagewidth")
        || content.contains("\\pdfpageheight")
        || content.contains("\\pdfinfo")
        || content.contains("\\pdfcatalog")
        || content.contains("\\DeclareUnicodeCharacter")
        || first_pass_log.contains("\\pdfglyphtounicode")
        || first_pass_log.contains("\\pdfgentounicode")
        || first_pass_log.contains("\\pdfoutput");

    if needs_pdftex_shim {
        let shim = concat!(
            "\\providecommand{\\pdfglyphtounicode}[2]{}",
            "\\providecommand{\\pdfinfo}[1]{}",
            "\\providecommand{\\pdfcatalog}[1]{}",
            "\\providecommand{\\pdfmapfile}[1]{}",
            "\\providecommand{\\pdfsavepos}{}",
            "\\providecommand{\\DeclareUnicodeCharacter}[2]{}",
            "\\expandafter\\ifx\\csname pdfgentounicode\\endcsname\\relax\\newcount\\pdfgentounicode\\fi",
            "\\expandafter\\ifx\\csname pdfoutput\\endcsname\\relax\\newcount\\pdfoutput\\fi",
            "\\expandafter\\ifx\\csname pdfcompresslevel\\endcsname\\relax\\newcount\\pdfcompresslevel\\fi",
            "\\expandafter\\ifx\\csname pdfobjcompresslevel\\endcsname\\relax\\newcount\\pdfobjcompresslevel\\fi",
            "\\expandafter\\ifx\\csname pdfminorversion\\endcsname\\relax\\newcount\\pdfminorversion\\fi",
            "\\expandafter\\ifx\\csname pdfinclusioncopyfonts\\endcsname\\relax\\newcount\\pdfinclusioncopyfonts\\fi",
            "\\expandafter\\ifx\\csname pdfimageresolution\\endcsname\\relax\\newcount\\pdfimageresolution\\fi",
            "\\expandafter\\ifx\\csname pdfsuppresswarningpagegroup\\endcsname\\relax\\newcount\\pdfsuppresswarningpagegroup\\fi",
            "\\expandafter\\ifx\\csname pdfdraftmode\\endcsname\\relax\\newcount\\pdfdraftmode\\fi",
            "\\expandafter\\ifx\\csname pdfpagewidth\\endcsname\\relax\\newdimen\\pdfpagewidth\\fi",
            "\\expandafter\\ifx\\csname pdfpageheight\\endcsname\\relax\\newdimen\\pdfpageheight\\fi",
            "\\expandafter\\ifx\\csname pdfhorigin\\endcsname\\relax\\newdimen\\pdfhorigin\\fi",
            "\\expandafter\\ifx\\csname pdfvorigin\\endcsname\\relax\\newdimen\\pdfvorigin\\fi",
            "\\expandafter\\ifx\\csname pdflastxpos\\endcsname\\relax\\newcount\\pdflastxpos\\fi",
            "\\expandafter\\ifx\\csname pdflastypos\\endcsname\\relax\\newcount\\pdflastypos\\fi",
        );
        content = format!("{shim}{content}");
        notes.push("Shimmed pdfTeX-only primitives for Tectonic (XeTeX)".to_string());
    }

    // 4. Inject missing common packages and float fallbacks on the \documentclass line (zero newlines).
    let mut injections = Vec::new();
    let missing_pkgs = detect_missing_packages(&content, first_pass_log);
    if !missing_pkgs.is_empty() {
        for pkg in &missing_pkgs {
            injections.push(format_usepackage(pkg));
        }
        notes.push(format!(
            "Auto-loaded missing package(s): {}",
            missing_pkgs.join(", ")
        ));
    }

    if first_pass_log.contains("Environment figure undefined") {
        injections.push(
            "\\makeatletter\\@ifundefined{figure}{\\newenvironment{figure}[1][]{\\par\\begin{center}}{\\end{center}\\par}\\providecommand{\\caption}[2][]{#2}}{}\\makeatother"
                .to_string(),
        );
        notes.push("Defined fallback figure environment for custom class".to_string());
    }
    if first_pass_log.contains("Environment table undefined") {
        injections.push(
            "\\makeatletter\\@ifundefined{table}{\\newenvironment{table}[1][]{\\par\\begin{center}}{\\end{center}\\par}\\providecommand{\\caption}[2][]{#2}}{}\\makeatother"
                .to_string(),
        );
        notes.push("Defined fallback table environment for custom class".to_string());
    }

    if !injections.is_empty() {
        let joined = injections.join("");
        let (updated, ok) = inject_after_documentclass(&content, &joined);
        if ok {
            content = updated;
        }
    }

    CompatResult { content, notes }
}

fn link_or_copy(src: &Path, dst: &Path) -> Result<(), String> {
    if dst.exists() {
        let _ = fs::remove_file(dst);
    }
    if fs::hard_link(src, dst).is_ok() {
        return Ok(());
    }
    fs::copy(src, dst)
        .map(|_| ())
        .map_err(|err| format!("Could not stage file '{}': {err}", src.display()))
}

fn stage_dir_recursive(
    root: &Path,
    current: &Path,
    stage_root: &Path,
    entry_rel: &str,
    first_pass_log: &str,
    collected_notes: &mut Vec<String>,
) -> Result<(), String> {
    let Ok(rd) = fs::read_dir(current) else {
        // Skip unreadable OS folders/junctions (e.g. Windows "My Music" inside Documents).
        return Ok(());
    };
    for entry in rd.flatten() {
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let src_path = entry.path();
        let Ok(rel) = src_path.strip_prefix(root) else {
            continue;
        };
        let dst_path = stage_root.join(rel);
        if ft.is_dir() {
            if should_ignore_dir(&name) {
                continue;
            }
            fs::create_dir_all(&dst_path)
                .map_err(|err| format!("Could not create stage folder: {err}"))?;
            stage_dir_recursive(
                root,
                &src_path,
                stage_root,
                entry_rel,
                first_pass_log,
                collected_notes,
            )?;
        } else if ft.is_file() {
            let Ok(meta) = entry.metadata() else { continue };
            if meta.len() > MAX_STAGE_FILE_BYTES {
                continue;
            }
            let rel_posix = rel
                .components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".tex") {
                let is_entry = rel_posix.eq_ignore_ascii_case(entry_rel);
                let raw = fs::read(&src_path)
                    .map_err(|err| format!("Could not read '{rel_posix}' for staging: {err}"))?;
                let res = prepare_compat_tex(&raw, first_pass_log, is_entry);
                if is_entry || !res.notes.is_empty() {
                    for note in res.notes {
                        if !collected_notes.contains(&note) {
                            collected_notes.push(note);
                        }
                    }
                    fs::write(&dst_path, res.content)
                        .map_err(|err| format!("Could not write staged '{rel_posix}': {err}"))?;
                } else {
                    link_or_copy(&src_path, &dst_path)?;
                }
            } else {
                link_or_copy(&src_path, &dst_path)?;
            }
        }
    }
    Ok(())
}

/// Builds a spotless temporary staging copy of `root` inside `out_dir/compat-stage`
/// with non-destructive XeTeX/Tectonic shims applied. Never touches the user's folder.
pub fn build_compat_stage(
    root: &Path,
    out_dir: &Path,
    entry_rel: &str,
    first_pass_log: &str,
) -> Result<(PathBuf, Vec<String>), String> {
    let stage_root = out_dir.join("compat-stage");
    if stage_root.exists() {
        let _ = fs::remove_dir_all(&stage_root);
    }
    fs::create_dir_all(&stage_root)
        .map_err(|err| format!("Could not create compatibility staging folder: {err}"))?;

    let mut notes = Vec::new();
    stage_dir_recursive(root, root, &stage_root, entry_rel, first_pass_log, &mut notes)?;
    Ok((stage_root, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_utf8_bom_and_decodes_cp1252_dashes() {
        let bom_bytes = b"\xEF\xBB\xBF\\documentclass{article}";
        let (text, notes) = decode_tex_bytes(bom_bytes);
        assert_eq!(text, "\\documentclass{article}");
        assert!(notes.iter().any(|n| n.contains("BOM")));

        let cp1252 = b"A \x97 B \x93hi\x94";
        let (decoded, notes2) = decode_tex_bytes(cp1252);
        assert_eq!(decoded, "A — B “hi”");
        assert!(notes2.iter().any(|n| n.contains("Windows-1252")));
    }

    #[test]
    fn shims_pdftex_primitives_and_missing_packages_without_shifting_lines() {
        let raw = concat!(
            "\\documentclass[11pt]{article}\n",
            "\\usepackage[T1]{fontenc}\n",
            "\\input{glyphtounicode}\n",
            "\\pdfgentounicode=1\n",
            "\\begin{document}\n",
            "\\multirow{2}{*}{Hi} — ok\n",
            "\\end{document}\n"
        );
        let res = prepare_compat_tex(raw.as_bytes(), "! Undefined control sequence \\multirow", true);
        assert_eq!(res.content.lines().count(), raw.lines().count());
        assert!(res.content.contains("\\pdfglyphtounicode"));
        assert!(res.content.contains("\\usepackage{multirow}"));
        assert!(res.content.contains("% [setlo-compat] \\usepackage[T1]{fontenc}"));
        assert!(!res.notes.is_empty());
    }

    #[test]
    fn wraps_standalone_fragment_without_documentclass() {
        let raw = "\\section{Chapter}\nHello world.";
        let res = prepare_compat_tex(raw.as_bytes(), "", true);
        assert!(res.content.contains("\\documentclass[11pt]{article}"));
        assert!(res.content.contains("\\end{document}"));
    }

    #[test]
    fn injects_figure_fallback_when_custom_class_lacks_figure() {
        let raw = "\\documentclass{res}\n\\begin{document}\n\\begin{figure}Hi\\end{figure}\n\\end{document}\n";
        let res = prepare_compat_tex(raw.as_bytes(), "! LaTeX Error: Environment figure undefined.", true);
        assert!(res.content.contains("\\newenvironment{figure}"));
        assert_eq!(res.content.lines().count(), raw.lines().count());
    }

    #[test]
    fn detects_real_documentclass_not_bare_word_mention() {
        assert!(!has_documentclass("See the \\documentclass macro.\n\\begin{figure}[htbp]\\end{figure}"));
        assert!(has_documentclass("\\documentclass{article}"));
        assert!(has_documentclass("\\documentclass[\n  12pt,\n  a4paper\n]{report}"));
    }

    #[test]
    fn prepends_preamble_without_duplicate_begin_document_when_documentclass_commented() {
        let raw = "% \\documentclass{report}\n\\begin{document}\nHello\\end{document}\n";
        let res = prepare_compat_tex(raw.as_bytes(), "", true);
        assert!(res.content.starts_with("\\documentclass[11pt]{article}"));
        assert_eq!(res.content.matches("\\begin{document}").count(), 1);
        assert_eq!(res.content.matches("\\end{document}").count(), 1);
        assert_eq!(res.content.lines().count(), raw.lines().count());
    }
}
