use crate::engines::gaps::GapEngine;
use crate::engines::timeline::TimelineEngine;
use crate::models::gap::{GapReport, ReadinessAssessment};
use crate::storage::sqlite::SqliteStorage;
use std::path::Path;
use std::sync::Arc;
use tauri::State;

fn orphan_ids(evidence: &[crate::models::evidence::EvidenceItem]) -> Vec<String> {
    evidence
        .iter()
        .filter(|e| e.stored_path.trim().is_empty() || !Path::new(&e.stored_path).exists())
        .map(|e| e.id.clone())
        .collect()
}

fn build_report(
    project_id: String,
    threshold: Option<f64>,
    storage: &Arc<SqliteStorage>,
    timeline_engine: &Arc<TimelineEngine>,
) -> Result<GapReport, String> {
    let evidence = storage
        .list_evidence(&project_id)
        .map_err(|e| e.to_string())?;
    let orphans = orphan_ids(&evidence);
    let timeline = timeline_engine.build_timeline(project_id.clone(), &evidence);
    let engine = match threshold {
        Some(t) => GapEngine::new().with_temporal_threshold(t),
        None => GapEngine::new(),
    };
    Ok(engine.detect_gaps_with_orphans(project_id, &timeline, &evidence, &orphans))
}

#[tauri::command]
pub async fn detect_gaps(
    project_id: String,
    temporal_threshold_hours: Option<f64>,
    storage: State<'_, Arc<SqliteStorage>>,
    timeline_engine: State<'_, Arc<TimelineEngine>>,
    _gap_engine: State<'_, Arc<GapEngine>>,
) -> Result<GapReport, String> {
    let report = build_report(project_id, temporal_threshold_hours, &storage, &timeline_engine)?;
    storage
        .create_gap_report(&report)
        .map_err(|e| e.to_string())?;
    Ok(report)
}

#[tauri::command]
pub async fn get_readiness(
    project_id: String,
    temporal_threshold_hours: Option<f64>,
    storage: State<'_, Arc<SqliteStorage>>,
    timeline_engine: State<'_, Arc<TimelineEngine>>,
) -> Result<ReadinessAssessment, String> {
    // Fresh assessment from current evidence (does not persist a new report).
    let report = build_report(project_id, temporal_threshold_hours, &storage, &timeline_engine)?;
    let mut assessment = report.readiness();
    // Recompute check counts/explanation from the engine for a faithful breakdown.
    let evidence = storage
        .list_evidence(&report.project_id)
        .map_err(|e| e.to_string())?;
    let orphans = orphan_ids(&evidence);
    assessment = GapEngine::new().assess_readiness(&evidence, &orphans, &report.gaps);
    Ok(assessment)
}

#[tauri::command]
pub async fn get_gap_report(
    project_id: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<Option<GapReport>, String> {
    storage
        .get_latest_gap_report(&project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn resolve_gap(
    gap_id: String,
    resolved_by: String,
    _resolution: String,
    storage: State<'_, Arc<SqliteStorage>>,
) -> Result<bool, String> {
    storage
        .resolve_gap(&gap_id, &resolved_by)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_gap_types() -> Result<Vec<String>, String> {
    Ok(vec![
        "Temporal".into(),
        "Sequence".into(),
        "HashChain".into(),
        "Custody".into(),
        "Metadata".into(),
        "Redundancy".into(),
        "MissingDescription".into(),
        "MissingCategory".into(),
        "DuplicateHash".into(),
        "OrphanFile".into(),
        "MissingProofChain".into(),
        "MissingProof".into(),
        "UnverifiedEvidence".into(),
    ])
}
