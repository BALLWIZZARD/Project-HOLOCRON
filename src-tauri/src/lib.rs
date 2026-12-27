pub mod commands;
pub mod crypto;
pub mod engines;
pub mod models;
pub mod storage;
pub mod utils;

use std::sync::Arc;

use commands::{
    dossier, evidence, gaps, hashing, manifest, redaction, seal, signing, timeline, verification,
};
use crypto::keys::KeyManager;
use engines::{
    dossier::DossierEngine, gaps::GapEngine, hashing::HashingEngine, hmac::HmacEngine,
    manifest::ManifestEngine, redaction::RedactionEngine, seal::SealEngine,
    timeline::TimelineEngine, verification::VerificationEngine,
};
use models::Project;
use storage::sqlite::SqliteStorage;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    // One-time migration of pre-rebrand user data (see utils::paths).
    utils::paths::migrate_legacy_data_dir();

    let storage = Arc::new(
        SqliteStorage::new().unwrap_or_else(|e| panic!("Failed to initialize storage: {e}")),
    );

    let hashing_engine = Arc::new(HashingEngine::new());
    let hmac_engine = Arc::new(HmacEngine::new());
    let manifest_engine = Arc::new(ManifestEngine::new());
    let verification_engine = Arc::new(VerificationEngine::new());
    let timeline_engine = Arc::new(TimelineEngine::new());
    let gap_engine = Arc::new(GapEngine::new());
    let redaction_engine = Arc::new(RedactionEngine::new());
    let dossier_engine = Arc::new(DossierEngine::new());
    let key_manager = Arc::new(
        KeyManager::new(storage.clone())
            .unwrap_or_else(|e| panic!("Failed to initialize key manager: {e}")),
    );
    let seal_engine = Arc::new(SealEngine::new(key_manager.clone(), storage.clone()));

    tauri::Builder::default()
        // Only the native dialog plugin is used by the frontend; everything else
        // runs through local Rust commands (offline, no localhost server).
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(storage)
        .manage(hashing_engine)
        .manage(hmac_engine)
        .manage(manifest_engine)
        .manage(verification_engine)
        .manage(timeline_engine)
        .manage(gap_engine)
        .manage(redaction_engine)
        .manage(dossier_engine)
        .manage(seal_engine)
        .manage(key_manager)
        .invoke_handler(tauri::generate_handler![
            // Evidence commands
            evidence::list_evidence,
            evidence::get_evidence,
            evidence::add_evidence,
            evidence::add_evidence_from_base64,
            evidence::add_evidence_note,
            // Retained for compatibility; frontend uses compute_hash/compute_hash_bytes.
            evidence::compute_hash_for_evidence,
            evidence::remove_evidence,
            evidence::update_evidence_metadata,
            evidence::get_evidence_preview,
            evidence::extract_metadata,
            // Hashing commands
            hashing::compute_hash,
            hashing::compute_hash_bytes,
            hashing::compute_hashes_batch,
            hashing::verify_hash,
            hashing::get_hash_algorithms,
            // Signing commands
            signing::generate_key,
            signing::import_key,
            signing::export_key,
            signing::list_keys,
            signing::delete_key,
            signing::sign_evidence,
            signing::sign_manifest,
            signing::verify_signature,
            signing::get_signing_algorithms,
            // Manifest commands
            manifest::create_manifest,
            manifest::get_manifest,
            manifest::list_manifests,
            manifest::update_manifest,
            manifest::delete_manifest,
            manifest::export_manifest,
            manifest::import_manifest,
            manifest::get_manifest_formats,
            // Verification commands
            verification::verify_evidence,
            verification::verify_manifest,
            verification::verify_project,
            verification::get_verification_report,
            verification::list_trust_anchors,
            verification::add_trust_anchor,
            verification::remove_trust_anchor,
            // Timeline commands
            timeline::get_timeline,
            timeline::get_timeline_events,
            timeline::add_timeline_annotation,
            timeline::remove_timeline_annotation,
            timeline::merge_timelines,
            timeline::export_timeline,
            // Gap commands
            gaps::detect_gaps,
            gaps::get_readiness,
            gaps::get_gap_report,
            gaps::resolve_gap,
            gaps::get_gap_types,
            // Redaction commands
            redaction::detect_pii,
            redaction::apply_redaction,
            redaction::preview_redaction,
            redaction::get_redaction_rules,
            redaction::create_redaction_rule,
            redaction::update_redaction_rule,
            redaction::delete_redaction_rule,
            redaction::get_redaction_log,
            redaction::apply_image_redaction,
            // Dossier commands
            dossier::create_dossier,
            dossier::get_dossier,
            dossier::list_dossiers,
            dossier::delete_dossier,
            dossier::export_dossier,
            dossier::export_dossier_package,
            dossier::get_templates,
            dossier::create_template,
            dossier::update_template,
            dossier::delete_template,
            // Seal commands
            seal::create_seal,
            seal::verify_seal,
            seal::export_sealed_dossier,
            seal::verify_sealed_dossier,
            // Project commands
            evidence::create_project,
            evidence::get_project,
            evidence::list_projects,
            evidence::delete_project,
            evidence::set_active_project,
            evidence::get_active_project,
        ])
        .setup(|app| {
            use tauri::Manager;
            let storage = app.state::<Arc<SqliteStorage>>();
            storage
                .initialize()
                .map_err(|e| format!("Failed to initialize database: {e}"))?;

            let projects = storage
                .list_projects()
                .map_err(|e| format!("Failed to list projects: {e}"))?;
            if projects.is_empty() {
                let project = Project::new("Default Project".to_string());
                storage
                    .create_project(&project)
                    .map_err(|e| format!("Failed to create default project: {e}"))?;
                storage
                    .set_active_project(&project.id)
                    .map_err(|e| format!("Failed to set active project: {e}"))?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_basic() {
        assert!(true);
    }
}
