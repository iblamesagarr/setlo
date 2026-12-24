pub mod ai_fix;
pub mod check;
pub mod compat;
pub mod compile;
pub mod history;
pub mod logparse;
pub mod platform;
pub mod project;
pub mod refs;
pub mod settings;
pub mod synctex;

pub fn app_name() -> &'static str {
    "Setlo"
}

#[tauri::command]
fn get_system_accent_color() -> platform::SystemAccent {
    platform::read_system_accent_color()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(project::ProjectState::default())
        .manage(compile::CompileState::default())
        .invoke_handler(tauri::generate_handler![
            get_system_accent_color,
            project::open_project,
            project::list_project_tree,
            project::read_project_file,
            project::write_project_file,
            project::create_project_file,
            project::create_project_folder,
            project::rename_project_file,
            project::rename_project_entry,
            project::delete_project_file,
            project::delete_project_folder,
            project::import_project_asset,
            project::import_asset_bytes,
            project::import_zip_project,
            project::read_project_image,
            project::search_project,
            project::replace_in_project,
            project::detect_root_tex,
            project::get_file_mtimes,
            project::export_project_zip,
            project::export_submission_bundle,
            compile::detect_compilers,
            compile::inspect_tectonic_cache,
            compile::compile_project,
            compile::cancel_compile,
            compile::read_last_pdf,
            compile::export_pdf,
            synctex::synctex_backward,
            synctex::synctex_forward,
            logparse::parse_compile_log,
            check::default_check_profiles,
            check::load_check_profiles,
            check::save_custom_check_profile,
            check::run_submission_check,
            refs::audit_references,
            refs::lookup_doi_bibtex,
            refs::lookup_arxiv_bibtex,
            refs::lookup_isbn_bibtex,
            refs::format_bib_file,
            refs::append_bib_entry,
            history::list_snapshots,
            history::compare_snapshots,
            history::restore_snapshot,
            history::read_snapshot_pdf,
            settings::load_app_settings,
            settings::record_recent_project,
            settings::save_last_session,
            settings::load_project_settings,
            settings::save_project_settings,
            settings::save_recovery_draft,
            settings::load_recovery_drafts,
            settings::clear_recovery_draft,
            ai_fix::ai_get_config,
            ai_fix::ai_save_config,
            ai_fix::ai_clear_api_key,
            ai_fix::ai_test_connection,
            ai_fix::ai_suggest_fix,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Setlo");
}

#[cfg(test)]
mod tests {
    use super::app_name;

    #[test]
    fn returns_app_name() {
        assert_eq!(app_name(), "Setlo");
    }
}
