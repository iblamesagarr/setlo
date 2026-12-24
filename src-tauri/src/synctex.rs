use crate::compile::CompileState;
use crate::project::{resolve_within_root, ProjectState};
use flate2::read::GzDecoder;
use serde::Serialize;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri::State;

const SP_PER_BP: f64 = 65_781.76;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BackwardJumpResult {
    pub file: String,
    pub line: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ForwardJumpResult {
    pub page: u32,
    pub x_pt: f64,
    pub y_pt: f64,
    pub width_pt: f64,
    pub height_pt: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RecordKind {
    Box,
    Leaf,
}

#[derive(Debug, Clone)]
struct SynctexRecord {
    kind: RecordKind,
    page: u32,
    tag: u32,
    line: u32,
    x_pt: f64,
    y_pt: f64,
    width_pt: f64,
    height_pt: f64,
}

#[derive(Debug, Clone)]
pub struct SynctexData {
    inputs: HashMap<u32, String>,
    records: Vec<SynctexRecord>,
}

fn parse_pair_u32(s: &str) -> Option<(u32, u32)> {
    let (a, b) = s.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn parse_pair_f64(s: &str) -> Option<(f64, f64)> {
    let (a, b) = s.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn parse_triple_f64(s: &str) -> Option<(f64, f64, f64)> {
    let mut parts = s.split(',');
    let a = parts.next()?.trim().parse().ok()?;
    let b = parts.next()?.trim().parse().ok()?;
    let c = parts.next()?.trim().parse().ok()?;
    Some((a, b, c))
}

pub fn parse_synctex(raw: &str) -> SynctexData {
    let mut inputs = HashMap::new();
    let mut records = Vec::new();

    let mut magnification = 1000.0_f64;
    let mut unit = 1.0_f64;
    let mut x_offset_raw = 0.0_f64;
    let mut y_offset_raw = 0.0_f64;
    let mut in_content = false;
    let mut current_page: u32 = 0;

    let mut factor = (unit * (magnification / 1000.0)) / SP_PER_BP;

    for line in raw.lines() {
        if !in_content {
            if let Some(rest) = line.strip_prefix("Input:") {
                if let Some((tag_str, path_str)) = rest.split_once(':') {
                    if let Ok(tag) = tag_str.trim().parse::<u32>() {
                        let p = path_str.trim();
                        if !p.is_empty() {
                            inputs.insert(tag, p.to_string());
                        }
                    }
                }
            } else if let Some(val) = line.strip_prefix("Magnification:") {
                if let Ok(m) = val.trim().parse::<f64>() {
                    magnification = m;
                }
            } else if let Some(val) = line.strip_prefix("Unit:") {
                if let Ok(u) = val.trim().parse::<f64>() {
                    unit = u;
                }
            } else if let Some(val) = line.strip_prefix("X Offset:") {
                if let Ok(x) = val.trim().parse::<f64>() {
                    x_offset_raw = x;
                }
            } else if let Some(val) = line.strip_prefix("Y Offset:") {
                if let Ok(y) = val.trim().parse::<f64>() {
                    y_offset_raw = y;
                }
            } else if line.starts_with("Content:") {
                factor = (unit * (magnification / 1000.0)) / SP_PER_BP;
                in_content = true;
            }
            continue;
        }

        if line.starts_with("Postamble:") {
            break;
        }
        if let Some(pg) = line.strip_prefix('{') {
            if let Ok(p) = pg.trim().parse::<u32>() {
                current_page = p;
            }
            continue;
        }
        if current_page == 0 || line.len() < 4 {
            continue;
        }

        let first = line.as_bytes()[0] as char;
        let kind = match first {
            '(' | 'h' | '[' | 'v' => RecordKind::Box,
            'g' | 'k' | 'x' | '$' | 'r' => RecordKind::Leaf,
            _ => continue,
        };

        let body = &line[1..];
        let mut sections = body.split(':');
        let Some(tag_line_s) = sections.next() else {
            continue;
        };
        let Some(xy_s) = sections.next() else {
            continue;
        };
        let Some((tag, src_line)) = parse_pair_u32(tag_line_s) else {
            continue;
        };
        if src_line == 0 || !inputs.contains_key(&tag) {
            continue;
        }
        let Some((x_raw, y_raw)) = parse_pair_f64(xy_s) else {
            continue;
        };

        let (w_raw, h_raw, d_raw) = if let Some(dim_s) = sections.next() {
            if let Some(t) = parse_triple_f64(dim_s) {
                t
            } else if let Ok(single_w) = dim_s.trim().parse::<f64>() {
                (single_w, 10.0 * SP_PER_BP, 2.0 * SP_PER_BP)
            } else {
                (0.0, 0.0, 0.0)
            }
        } else {
            (0.0, 0.0, 0.0)
        };

        let x_pt = (x_raw + x_offset_raw) * factor;
        let y_baseline_pt = (y_raw + y_offset_raw) * factor;
        let width_pt = (w_raw * factor).max(0.0);
        let h_pt = (h_raw * factor).max(0.0);
        let d_pt = (d_raw * factor).max(0.0);
        let top_pt = (y_baseline_pt - h_pt).max(0.0);
        let height_pt = (h_pt + d_pt).max(0.0);

        records.push(SynctexRecord {
            kind,
            page: current_page,
            tag,
            line: src_line,
            x_pt,
            y_pt: top_pt,
            width_pt,
            height_pt,
        });
    }

    SynctexData { inputs, records }
}

pub fn load_synctex_gz(path: &Path) -> Result<SynctexData, String> {
    let bytes = fs::read(path).map_err(|err| format!("Could not read SyncTeX file: {err}"))?;
    let mut decoder = GzDecoder::new(&bytes[..]);
    let mut text = String::new();
    decoder
        .read_to_string(&mut text)
        .map_err(|err| format!("Could not decompress SyncTeX file: {err}"))?;
    Ok(parse_synctex(&text))
}

fn to_project_relative(canonical_root: &Path, input_path: &str) -> Option<String> {
    let cleaned = input_path.replace('\\', "/");
    let candidate = PathBuf::from(&cleaned);
    let resolved = if candidate.is_absolute() {
        fs::canonicalize(&candidate).ok()?
    } else {
        fs::canonicalize(canonical_root.join(&candidate)).ok()?
    };
    if !resolved.starts_with(canonical_root) {
        return None;
    }
    let rel = resolved.strip_prefix(canonical_root).ok()?;
    let parts: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

pub fn backward_lookup(
    data: &SynctexData,
    canonical_root: &Path,
    page: u32,
    x_pt: f64,
    y_pt: f64,
) -> Option<BackwardJumpResult> {
    let mut best_enclosing: Option<(f64, u32, u32)> = None;
    let mut best_nearest: Option<(f64, u32, u32)> = None;

    for rec in &data.records {
        if rec.page != page {
            continue;
        }
        if !data.inputs.contains_key(&rec.tag) {
            continue;
        }

        // Ignore huge page-sized containers during backward hit testing.
        if rec.width_pt > 520.0 && rec.height_pt > 360.0 {
            continue;
        }

        if rec.kind == RecordKind::Box && rec.width_pt > 1.0 && rec.height_pt > 1.0 {
            let inside_x = x_pt >= rec.x_pt - 2.0 && x_pt <= rec.x_pt + rec.width_pt + 2.0;
            let inside_y = y_pt >= rec.y_pt - 2.0 && y_pt <= rec.y_pt + rec.height_pt + 2.0;
            if inside_x && inside_y {
                let area = rec.width_pt * rec.height_pt;
                if best_enclosing.is_none_or(|(best_area, _, _)| area < best_area) {
                    best_enclosing = Some((area, rec.tag, rec.line));
                }
            }
        }

        let center_y = rec.y_pt + rec.height_pt * 0.5;
        let dx = if rec.width_pt > 0.0 && x_pt >= rec.x_pt && x_pt <= rec.x_pt + rec.width_pt {
            0.0
        } else {
            (x_pt - rec.x_pt).abs()
        };
        let dy = (y_pt - center_y).abs();
        // Weight vertical line proximity heavily so clicking anywhere along a line hits it cleanly.
        let dist = dy * 4.0 + dx * 0.5;
        if best_nearest.is_none_or(|(best_dist, _, _)| dist < best_dist) {
            best_nearest = Some((dist, rec.tag, rec.line));
        }
    }

    let (_, tag, line) = best_enclosing.or(best_nearest)?;
    let raw_file = data.inputs.get(&tag)?;
    let rel_file = to_project_relative(canonical_root, raw_file)?;

    Some(BackwardJumpResult {
        file: rel_file,
        line,
    })
}

pub fn forward_lookup(
    data: &SynctexData,
    canonical_root: &Path,
    target_rel_path: &str,
    target_line: u32,
) -> Option<ForwardJumpResult> {
    let target_canonical = resolve_within_root(canonical_root, target_rel_path).ok()?;

    let mut matching_tags = Vec::new();
    for (tag, raw_path) in &data.inputs {
        let cleaned = raw_path.replace('\\', "/");
        let candidate = PathBuf::from(&cleaned);
        let resolved = if candidate.is_absolute() {
            fs::canonicalize(&candidate).ok()
        } else {
            fs::canonicalize(canonical_root.join(&candidate)).ok()
        };
        if resolved.as_deref() == Some(target_canonical.as_path()) {
            matching_tags.push(*tag);
        }
    }

    if matching_tags.is_empty() {
        return None;
    }

    let mut best: Option<(u32, f64, &SynctexRecord)> = None;
    for rec in &data.records {
        if !matching_tags.contains(&rec.tag) {
            continue;
        }
        // Skip full-page outer boxes so the highlight lands cleanly on the text line.
        if rec.width_pt > 520.0 && rec.height_pt > 360.0 {
            continue;
        }
        let line_diff = rec.line.abs_diff(target_line);
        if line_diff > 15 {
            continue;
        }
        let shape_penalty = match rec.kind {
            RecordKind::Box if rec.height_pt > 2.0 && rec.height_pt < 90.0 && rec.width_pt > 20.0 => 0.0,
            RecordKind::Box => 20.0,
            RecordKind::Leaf => 10.0,
        };
        let score = (line_diff, shape_penalty);
        if best.is_none_or(|(bd, bp, _)| score < (bd, bp)) {
            best = Some((line_diff, shape_penalty, rec));
        }
    }

    let (_, _, rec) = best?;
    let width = if rec.width_pt > 12.0 {
        rec.width_pt
    } else {
        220.0
    };
    let height = if rec.height_pt > 6.0 && rec.height_pt < 100.0 {
        rec.height_pt
    } else {
        14.0
    };

    Some(ForwardJumpResult {
        page: rec.page,
        x_pt: rec.x_pt.max(0.0),
        y_pt: rec.y_pt.max(0.0),
        width_pt: width,
        height_pt: height,
    })
}

#[tauri::command]
pub fn synctex_backward(
    page: u32,
    x_pt: f64,
    y_pt: f64,
    project_state: State<'_, ProjectState>,
    compile_state: State<'_, CompileState>,
) -> Result<Option<BackwardJumpResult>, String> {
    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;
    let Some(synctex_path) = compile_state.get_last_synctex() else {
        return Ok(None);
    };
    let data = load_synctex_gz(&synctex_path)?;
    Ok(backward_lookup(&data, &root, page, x_pt, y_pt))
}

#[tauri::command]
pub fn synctex_forward(
    rel_file: String,
    line: u32,
    project_state: State<'_, ProjectState>,
    compile_state: State<'_, CompileState>,
) -> Result<Option<ForwardJumpResult>, String> {
    let root = project_state
        .0
        .lock()
        .map_err(|_| "Project state lock failed.".to_string())?
        .clone()
        .ok_or_else(|| "No project folder is open.".to_string())?;
    let Some(synctex_path) = compile_state.get_last_synctex() else {
        return Ok(None);
    };
    let data = load_synctex_gz(&synctex_path)?;
    Ok(forward_lookup(&data, &root, &rel_file, line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_project() -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "setlo_synctex_test_{}_{stamp}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join("main.tex"), "\\section{Hi}\nHello world.\n").expect("write");
        fs::canonicalize(dir).expect("canon")
    }

    fn sample_synctex(main_path: &Path) -> String {
        let main_display = main_path
            .to_string_lossy()
            .strip_prefix(r"\\?\")
            .unwrap_or(&main_path.to_string_lossy())
            .to_string();
        format!(
            "SyncTeX Version:1\n\
             Input:1:{main_display}\n\
             Input:2:\n\
             Output:pdf\n\
             Magnification:1000\n\
             Unit:1\n\
             X Offset:0\n\
             Y Offset:0\n\
             Content:\n\
             {{1\n\
             [1,20:4736287,47362868:30785865,42626581,0\n\
             (1,18:4736287,5562037:30785865,825750,353898\n\
             g1,18:6211318,5562037\n\
             )\n\
             (1,20:4736287,7164704:30785865,505921,147829\n\
             g1,20:6774325,7164704\n\
             )\n\
             ]\n\
             }}1\n\
             Postamble:\n"
        )
    }

    #[test]
    fn parses_real_tectonic_synctex_and_jumps_both_ways() {
        let root = make_temp_project();
        let main_tex = root.join("main.tex");
        let parsed = parse_synctex(&sample_synctex(&main_tex));

        assert_eq!(parsed.inputs.len(), 1);
        assert!(parsed.records.len() >= 4);

        // Click near the first line (y ~ 80 bp, x ~ 100 bp)
        let back1 = backward_lookup(&parsed, &root, 1, 100.0, 80.0).expect("jump line 18");
        assert_eq!(back1.file, "main.tex");
        assert_eq!(back1.line, 18);

        // Click near the second line (y ~ 107 bp, x ~ 100 bp)
        let back2 = backward_lookup(&parsed, &root, 1, 100.0, 107.0).expect("jump line 20");
        assert_eq!(back2.line, 20);

        // Forward lookup line 20 returns page 1 near x=72bp, y~101bp
        let fwd = forward_lookup(&parsed, &root, "main.tex", 20).expect("fwd jump");
        assert_eq!(fwd.page, 1);
        assert!((fwd.x_pt - 72.0).abs() < 1.0);
        assert!(fwd.y_pt > 95.0 && fwd.y_pt < 115.0);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn refuses_synctex_paths_outside_project_root() {
        let root = make_temp_project();
        let outside = std::env::temp_dir().join("outside_secret.tex");
        fs::write(&outside, "secret").expect("write outside");

        let raw = format!(
            "SyncTeX Version:1\nInput:1:{}\nMagnification:1000\nUnit:1\nX Offset:0\nY Offset:0\nContent:\n{{1\n(1,5:4736287,5562037:30785865,825750,353898\n}}1\n",
            outside.to_string_lossy()
        );
        let parsed = parse_synctex(&raw);
        assert!(backward_lookup(&parsed, &root, 1, 100.0, 80.0).is_none());

        let _ = fs::remove_file(&outside);
        let _ = fs::remove_dir_all(&root);
    }
}
