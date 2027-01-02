use crate::engines::dossier::{DossierEngine, DossierPackageData, DossierPreviewImage};
use crate::engines::gaps::GapEngine;
use crate::engines::manifest::ManifestEngine;
use crate::engines::seal::SealEngine;
use crate::engines::timeline::TimelineEngine;
use crate::models::dossier::{DossierExport, DossierFormat, DossierPackageResult, DossierTemplate};
use crate::models::manifest::ManifestFormat;
use crate::models::seal::{CreateSealRequest, SealMode};
use crate::storage::sqlite::SqliteStorage;
use crate::utils::paths::get_app_data_dir;
use base64::{engine::general_purpose, Engine as _};
use std::sync::Arc;
use tauri::State;

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn create_dossier(
    project_id: String,
    name: String,
    template_id: String,
    format: String,
    created_by: String,
    output_path: String,
    evidence_ids: Vec<String>,
    storage: State<'_, Arc<SqliteStorage>>,
    dossier_engine: State<'_, Arc<DossierEngine>>,
) -> Result<DossierExport, String> {
    let fmt = format.parse::<DossierFormat>().map_err(|e| e.to_string())?;
    let dossier = dossier_engine.create_dossier(
        project_id,
        name,
        template_id,
        fmt,
        created_by,
        output_path,
        evidence_ids,
    );
    storage
        .create_dossier(&dossier)
        .map_err(|e| e.to_string())?;
    Ok(dossier)
}

#[tauri::command]
pub async fn get_dossier(
    id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Option<DossierExport>, String> {
    storage.get_dossier(&id).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn list_dossiers(
    project_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Vec<DossierExport>, String> {
    storage
        .list_dossiers(&project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_dossier(
    _id: String,
    _storage: State<'_, Arc<SqliteStorage>>,
) -> Result<(), String> {
    // Would need to implement delete
    Ok(())
}

#[tauri::command]
pub async fn export_dossier(
    dossier_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
    dossier_engine: State<'_, Arc<DossierEngine>>,
) -> Result<(), String> {
    let dossier = storage
        .get_dossier(&dossier_id)
        .map_err(|e| e.to_string())?
        .ok_or("Dossier not found")?;
    let mut dossier = dossier;

    let evidence = storage
        .list_evidence(&dossier.project_id)
        .map_err(|e| e.to_string())?;
    let filtered_evidence: Vec<_> = evidence
        .into_iter()
        .filter(|e| dossier.evidence_ids.contains(&e.id))
        .collect();

    let manifest = if let Some(manifest_id) = &dossier.manifest_id {
        storage
            .get_manifest(manifest_id)
            .map_err(|e| e.to_string())?
    } else {
        None
    };

    let templates = dossier_engine.get_default_templates();
    let template = templates
        .iter()
        .find(|t| t.id == dossier.template_id)
        .ok_or("Template not found")?;

    dossier_engine
        .export_dossier(&mut dossier, &filtered_evidence, manifest.as_ref(), template)
        .map_err(|e| e.to_string())?;

    // Update dossier with output path
    storage
        .create_dossier(&dossier)
        .map_err(|e| e.to_string())?;

    Ok(())
}

#[tauri::command]
pub async fn get_templates() -> Result<Vec<DossierTemplate>, String> {
    let engine = DossierEngine::new();
    Ok(engine.get_default_templates())
}

#[tauri::command]
pub async fn create_template(template: DossierTemplate) -> Result<DossierTemplate, String> {
    Ok(template)
}

#[tauri::command]
pub async fn update_template(template: DossierTemplate) -> Result<DossierTemplate, String> {
    Ok(template)
}

#[tauri::command]
pub async fn delete_template(_id: String) -> Result<(), String> {
    Ok(())
}

const MAX_PREVIEW_BYTES: u64 = 1_500_000;

/// Generate the full dossier package — ProjectHolocron_Dossier.html (printable,
/// embedded preview images), ProjectHolocron_Dossier.pdf (printable text rendition)
/// and manifest.json (sealed when a seal mode is selected) — into the chosen
/// output directory (default: app-data ProjectHolocron/Export). Everything is
/// generated locally from stored evidence; no file is uploaded or modified.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn export_dossier_package(
    project_id: String,
    dossier_name: Option<String>,
    output_dir: Option<String>,
    seal_mode: Option<String>,
    seal_passphrase: Option<String>,
    created_by: Option<String>,
    storage: State<'_, Arc<SqliteStorage>>,
    timeline_engine: State<'_, Arc<TimelineEngine>>,
    seal_engine: State<'_, Arc<SealEngine>>,
) -> Result<DossierPackageResult, String> {
    let created_by = created_by
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "user".to_string());
    let project = storage
        .get_project(&project_id)
        .map_err(|e| e.to_string())?
        .ok_or("Project not found")?;
    let dossier_name = dossier_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("{} Dossier", project.name));

    let mut evidence = storage
        .list_evidence(&project_id)
        .map_err(|e| e.to_string())?;
    evidence.sort_by_key(|a| a.created_at);

    let timeline = timeline_engine.build_timeline(project_id.clone(), &evidence);
    let orphan_ids: Vec<String> = evidence
        .iter()
        .filter(|e| !std::path::Path::new(&e.stored_path).exists())
        .map(|e| e.id.clone())
        .collect();
    let gap_report = GapEngine::new().detect_gaps_with_orphans(
        project_id.clone(),
        &timeline,
        &evidence,
        &orphan_ids,
    );

    // Manifest over current evidence (persisted so the seal engine can read it).
    let manifest_engine = ManifestEngine::new();
    let mut manifest = manifest_engine.create_manifest(
        project_id.clone(),
        dossier_name.clone(),
        created_by.clone(),
        ManifestFormat::Json,
    );
    for e in &evidence {
        manifest_engine.add_entry(
            &mut manifest,
            e.id.clone(),
            e.name.clone(),
            e.hash_records.clone(),
            e.metadata.clone(),
            e.chain_of_custody.clone(),
        );
    }
    manifest_engine.finalize_manifest(&mut manifest, &created_by);
    storage
        .create_manifest(&manifest)
        .map_err(|e| e.to_string())?;

    // Seal (unless explicitly "none").
    let mode_str = seal_mode
        .as_deref()
        .unwrap_or("standard-sha256")
        .trim()
        .to_lowercase();
    let (seal, manifest_json) = if mode_str == "none" {
        let json = manifest_engine
            .export_manifest(&manifest, ManifestFormat::Json)
            .map_err(|e| e.to_string())?;
        (None, json)
    } else {
        let mode = if mode_str == "hmac-sha256" || mode_str == "hmacsha256" {
            SealMode::HmacSha256
        } else {
            SealMode::StandardSha256
        };
        if mode == SealMode::HmacSha256
            && seal_passphrase
                .as_deref()
                .map(|s| s.is_empty())
                .unwrap_or(true)
        {
            return Err("A passphrase is required for HMAC-SHA256 sealing".to_string());
        }
        let resp = seal_engine
            .create_seal(CreateSealRequest {
                project_id: project_id.clone(),
                manifest_id: manifest.id.clone(),
                mode,
                passphrase: seal_passphrase,
                sealed_by: created_by.clone(),
            })
            .map_err(|e| e.to_string())?;
        (Some(resp.seal), resp.sealed_manifest_json)
    };
    let manifest_hash = crate::engines::hashing::HashingEngine::new()
        .compute_hash_bytes(manifest_json.as_bytes(), crate::models::hash::HashAlgorithm::Blake3)
        .map_err(|e| e.to_string())?;

    // Preview images (embedded in HTML; capped to keep dossiers usable).
    let mut previews = Vec::new();
    for e in evidence
        .iter()
        .filter(|e| e.mime_type.starts_with("image/"))
    {
        let (data_url, omitted) = match std::fs::read(&e.stored_path) {
            Ok(bytes) if (bytes.len() as u64) <= MAX_PREVIEW_BYTES => (
                Some(format!(
                    "data:{};base64,{}",
                    e.mime_type,
                    general_purpose::STANDARD.encode(&bytes)
                )),
                None,
            ),
            Ok(_) => (None, Some("file larger than 1.5 MB — omitted from HTML".to_string())),
            Err(_) => (None, Some("stored file missing".to_string())),
        };
        previews.push(DossierPreviewImage {
            evidence_id: e.id.clone(),
            name: e.name.clone(),
            mime_type: e.mime_type.clone(),
            data_url,
            omitted_reason: omitted,
        });
    }

    let mut redactions = Vec::new();
    for e in &evidence {
        if let Ok(records) = storage.get_redactions(&e.id) {
            redactions.extend(records);
        }
    }

    let data = DossierPackageData {
        project: project.clone(),
        dossier_name: dossier_name.clone(),
        generated_at: chrono::Utc::now(),
        created_by: created_by.clone(),
        evidence: evidence.clone(),
        manifest: manifest.clone(),
        manifest_hash: manifest_hash.clone(),
        seal: seal.clone(),
        timeline,
        gap_report,
        previews,
        redactions,
    };

    let out_dir = match output_dir.filter(|s| !s.trim().is_empty()) {
        Some(d) => std::path::PathBuf::from(d),
        None => get_app_data_dir()
            .ok_or("Failed to resolve app data directory")?
            .join("Export"),
    };
    std::fs::create_dir_all(&out_dir).map_err(|e| e.to_string())?;
    let html_path = out_dir.join("ProjectHolocron_Dossier.html");
    let pdf_path = out_dir.join("ProjectHolocron_Dossier.pdf");
    let manifest_path = out_dir.join("manifest.json");

    std::fs::write(&html_path, DossierEngine::render_html(&data)).map_err(|e| e.to_string())?;
    std::fs::write(&pdf_path, DossierEngine::render_pdf(&data)).map_err(|e| e.to_string())?;
    std::fs::write(&manifest_path, &manifest_json).map_err(|e| e.to_string())?;

    // Persist a dossier record pointing at the HTML artifact.
    let mut record = DossierExport::new(
        project_id.clone(),
        dossier_name,
        "package".to_string(),
        DossierFormat::Html,
        created_by,
        html_path.to_string_lossy().to_string(),
        evidence.iter().map(|e| e.id.clone()).collect(),
    );
    record.manifest_id = Some(manifest.id.clone());
    record.gap_report_id = Some(data.gap_report.id.clone());
    let _ = storage.create_dossier(&record);

    Ok(DossierPackageResult {
        dossier_id: record.id,
        project_id,
        manifest_id: manifest.id,
        output_dir: out_dir.to_string_lossy().to_string(),
        html_path: html_path.to_string_lossy().to_string(),
        pdf_path: pdf_path.to_string_lossy().to_string(),
        manifest_path: manifest_path.to_string_lossy().to_string(),
        seal_type: match &seal {
            None => "Unsealed".to_string(),
            Some(s) => s.mode.as_str().to_string(),
        },
        seal_id: seal.as_ref().map(|s| s.seal_id.clone()),
        manifest_hash,
        evidence_count: evidence.len(),
        readiness_score: data.gap_report.readiness_score,
        readiness_level: data.gap_report.readiness_level.as_str().to_string(),
        gap_count: data.gap_report.summary.unresolved,
        generated_at: data.generated_at,
    })
}
