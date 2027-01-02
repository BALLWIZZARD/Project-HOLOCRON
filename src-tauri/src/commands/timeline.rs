use crate::engines::timeline::TimelineEngine;
use crate::models::timeline::{
    Timeline, TimelineEvent, TimelineEventType, TimelineGroupBy, TimelineSortMode,
};
use crate::storage::sqlite::SqliteStorage;
use std::sync::Arc;
use tauri::State;

fn parse_sort_mode(v: Option<String>) -> TimelineSortMode {
    v.as_deref()
        .and_then(TimelineSortMode::parse)
        .unwrap_or_default()
}
fn parse_group_by(v: Option<String>) -> TimelineGroupBy {
    v.as_deref()
        .and_then(TimelineGroupBy::parse)
        .unwrap_or_default()
}
fn parse_event_type(s: &str) -> Option<TimelineEventType> {
    match s.trim() {
        "FileCreated" | "file-created" => Some(TimelineEventType::FileCreated),
        "FileModified" | "file-modified" => Some(TimelineEventType::FileModified),
        "FileAccessed" | "file-accessed" => Some(TimelineEventType::FileAccessed),
        "EvidenceCollected" | "evidence-collected" => Some(TimelineEventType::EvidenceCollected),
        "EvidenceHashed" | "evidence-hashed" => Some(TimelineEventType::EvidenceHashed),
        "EvidenceSigned" | "evidence-signed" => Some(TimelineEventType::EvidenceSigned),
        "EvidenceRedacted" | "evidence-redacted" => Some(TimelineEventType::EvidenceRedacted),
        "ManifestCreated" | "manifest-created" => Some(TimelineEventType::ManifestCreated),
        "CustodyTransfer" | "custody-transfer" => Some(TimelineEventType::CustodyTransfer),
        "AnalysisPerformed" | "analysis-performed" => Some(TimelineEventType::AnalysisPerformed),
        "ExportGenerated" | "export-generated" => Some(TimelineEventType::ExportGenerated),
        "Custom" | "custom" => Some(TimelineEventType::Custom),
        _ => None,
    }
}
fn parse_filter_date(v: &Option<String>) -> Result<Option<chrono::DateTime<chrono::Utc>>, String> {
    match v {
        Some(s) if !s.trim().is_empty() => TimelineEngine::parse_flexible_datetime(s)
            .ok_or_else(|| format!("Invalid date filter: {s}"))
            .map(Some),
        _ => Ok(None),
    }
}

#[tauri::command]
pub async fn get_timeline(
    project_id: String,
    sort_mode: Option<String>,
    group_by: Option<String>,
    storage: State<'_, Arc<SqliteStorage>>,
    timeline_engine: State<'_, Arc<TimelineEngine>>,
) -> Result<Timeline, String> {
    let evidence = storage
        .list_evidence(&project_id)
        .map_err(|e| e.to_string())?;
    Ok(timeline_engine.build_timeline_sorted(
        project_id,
        &evidence,
        parse_sort_mode(sort_mode),
        parse_group_by(group_by),
    ))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn get_timeline_events(
    project_id: String,
    start: Option<String>,
    end: Option<String>,
    event_types: Option<Vec<String>>,
    evidence_ids: Option<Vec<String>>,
    sort_mode: Option<String>,
    group_by: Option<String>,
    storage: State<'_, Arc<SqliteStorage>>,
    timeline_engine: State<'_, Arc<TimelineEngine>>,
) -> Result<Vec<TimelineEvent>, String> {
    let timeline =
        get_timeline(project_id, sort_mode, group_by, storage, timeline_engine.clone()).await?;
    let types = event_types.map(|v| {
        v.iter()
            .filter_map(|s| parse_event_type(s))
            .collect::<Vec<_>>()
    });
    let filtered = timeline_engine.filter_timeline(
        &timeline,
        parse_filter_date(&start)?,
        parse_filter_date(&end)?,
        types,
        evidence_ids,
    );
    Ok(filtered.events)
}

#[tauri::command]
pub async fn add_timeline_annotation(
    project_id: String,
    timestamp: String,
    title: String,
    description: Option<String>,
    metadata: Option<serde_json::Value>,
    storage: State<'_, Arc<SqliteStorage>>,
    timeline_engine: State<'_, Arc<TimelineEngine>>,
) -> Result<TimelineEvent, String> {
    let dt = TimelineEngine::parse_flexible_datetime(&timestamp)
        .ok_or_else(|| format!("Invalid timestamp: {timestamp}"))?;
    let mut timeline =
        get_timeline(project_id.clone(), None, None, storage, timeline_engine.clone()).await?;
    Ok(timeline_engine.add_annotation(
        &mut timeline,
        project_id,
        dt,
        title,
        description,
        metadata.unwrap_or(serde_json::json!({})),
    ))
}

#[tauri::command]
pub async fn remove_timeline_annotation(
    _event_id: String,
    _storage: State<'_, Arc<SqliteStorage>>,
) -> Result<(), String> {
    // Annotations are session-scoped (not persisted); nothing stored to remove.
    Ok(())
}

#[tauri::command]
pub async fn merge_timelines(
    project_ids: Vec<String>,
    storage: State<'_, Arc<SqliteStorage>>,
    timeline_engine: State<'_, Arc<TimelineEngine>>,
) -> Result<Timeline, String> {
    let mut timelines = Vec::new();
    for pid in project_ids {
        let evidence = storage.list_evidence(&pid).map_err(|e| e.to_string())?;
        timelines.push(timeline_engine.build_timeline(pid, &evidence));
    }
    Ok(timeline_engine.merge_timelines(timelines))
}

#[tauri::command]
pub async fn export_timeline(
    project_id: String,
    format: String,
    storage: State<'_, Arc<SqliteStorage>>,
    timeline_engine: State<'_, Arc<TimelineEngine>>,
) -> Result<String, String> {
    let timeline = get_timeline(project_id, None, None, storage, timeline_engine.clone()).await?;
    match format.to_lowercase().as_str() {
        "json" => timeline_engine
            .export_timeline_json(&timeline)
            .map_err(|e| e.to_string()),
        "csv" => timeline_engine
            .export_timeline_csv(&timeline)
            .map_err(|e| e.to_string()),
        _ => Err("Unsupported format".to_string()),
    }
}
