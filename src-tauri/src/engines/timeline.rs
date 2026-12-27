use crate::models::evidence::EvidenceItem;
use crate::models::{
    Timeline, TimelineEvent, TimelineEventType, TimelineGroup, TimelineGroupBy, TimelineSortMode,
    TimestampSource,
};
use chrono::{DateTime, Datelike, NaiveDateTime, Utc};
use std::collections::{HashMap, HashSet};

pub struct TimelineEngine;

impl TimelineEngine {
    pub fn new() -> Self {
        Self
    }

    pub fn build_timeline(&self, project_id: String, evidence: &[EvidenceItem]) -> Timeline {
        self.build_timeline_sorted(
            project_id,
            evidence,
            TimelineSortMode::Chronological,
            TimelineGroupBy::Day,
        )
    }

    pub fn build_timeline_sorted(
        &self,
        project_id: String,
        evidence: &[EvidenceItem],
        sort_mode: TimelineSortMode,
        group_by: TimelineGroupBy,
    ) -> Timeline {
        let mut events = Vec::new();
        for item in evidence {
            events.extend(self.extract_events_from_evidence(item));
        }
        let primary: HashMap<String, DateTime<Utc>> = evidence
            .iter()
            .map(|e| (e.id.clone(), Self::primary_timestamp(e, sort_mode)))
            .collect();
        Self::sort_events(&mut events, sort_mode, &primary);
        let groups = Self::build_groups(&events, group_by);
        let time_range = match (events.first(), events.last()) {
            (Some(f), Some(l)) => Some((f.timestamp, l.timestamp)),
            _ => None,
        };
        Timeline {
            project_id,
            events,
            generated_at: Utc::now(),
            time_range,
            sort_mode,
            group_by,
            groups,
        }
    }

    fn sort_events(
        events: &mut [TimelineEvent],
        sort_mode: TimelineSortMode,
        primary: &HashMap<String, DateTime<Utc>>,
    ) {
        if sort_mode == TimelineSortMode::Chronological {
            events.sort_by(|a, b| {
                a.timestamp
                    .cmp(&b.timestamp)
                    .then_with(|| a.title.cmp(&b.title))
            });
            return;
        }
        events.sort_by(|a, b| {
            let pa = a
                .evidence_id
                .as_ref()
                .and_then(|id| primary.get(id))
                .copied()
                .unwrap_or(a.timestamp);
            let pb = b
                .evidence_id
                .as_ref()
                .and_then(|id| primary.get(id))
                .copied()
                .unwrap_or(b.timestamp);
            pa.cmp(&pb)
                .then_with(|| a.timestamp.cmp(&b.timestamp))
                .then_with(|| a.title.cmp(&b.title))
        });
    }

    pub fn primary_timestamp(evidence: &EvidenceItem, mode: TimelineSortMode) -> DateTime<Utc> {
        match mode {
            TimelineSortMode::Creation | TimelineSortMode::Chronological => evidence.created_at,
            TimelineSortMode::Capture => {
                Self::capture_timestamp(evidence).unwrap_or(evidence.created_at)
            }
            TimelineSortMode::DocumentDate => Self::document_timestamp(evidence)
                .or_else(|| Self::capture_timestamp(evidence))
                .unwrap_or(evidence.created_at),
        }
    }

    fn capture_timestamp(evidence: &EvidenceItem) -> Option<DateTime<Utc>> {
        let exif = evidence.metadata.exif.as_ref()?;
        for key in [
            "DateTimeOriginal",
            "DateTimeDigitized",
            "CreateDate",
            "CreationDate",
            "datetimeoriginal",
            "created",
        ] {
            if let Some(v) = exif.get(key) {
                if let Some(dt) = Self::parse_flexible_datetime_value(v) {
                    return Some(dt);
                }
            }
        }
        // EXIF maps may nest fields (e.g. tag values); scan string values for datetime-like keys.
        for (k, v) in exif {
            if k.to_lowercase().contains("date") || k.to_lowercase().contains("time") {
                if let Some(dt) = Self::parse_flexible_datetime_value(v) {
                    return Some(dt);
                }
            }
        }
        None
    }

    fn document_timestamp(evidence: &EvidenceItem) -> Option<DateTime<Utc>> {
        if let Some(doc) = &evidence.metadata.document {
            if let Some(d) = doc.created_date {
                return Some(d);
            }
            if let Some(d) = doc.modified_date {
                return Some(d);
            }
        }
        if let Some(v) = evidence
            .metadata
            .custom
            .get("document_date")
            .or_else(|| evidence.metadata.custom.get("documentDate"))
        {
            if let Some(dt) = Self::parse_flexible_datetime_value(v) {
                return Some(dt);
            }
        }
        None
    }

    fn parse_flexible_datetime_value(v: &serde_json::Value) -> Option<DateTime<Utc>> {
        let s = v.as_str()?;
        Self::parse_flexible_datetime(s)
    }

    pub fn parse_flexible_datetime(s: &str) -> Option<DateTime<Utc>> {
        let s = s.trim().trim_matches('\0');
        if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
            return Some(dt.with_timezone(&Utc));
        }
        for fmt in [
            "%Y:%m:%d %H:%M:%S",
            "%Y-%m-%d %H:%M:%S",
            "%Y-%m-%dT%H:%M:%S",
            "%Y:%m:%d %H:%M",
            "%Y-%m-%d",
        ] {
            if fmt.contains('H') {
                if let Ok(n) = NaiveDateTime::parse_from_str(s, fmt) {
                    return Some(n.and_utc());
                }
            } else if let Ok(d) = chrono::NaiveDate::parse_from_str(s, fmt) {
                return Some(d.and_hms_opt(0, 0, 0)?.and_utc());
            }
        }
        None
    }

    fn build_groups(events: &[TimelineEvent], group_by: TimelineGroupBy) -> Vec<TimelineGroup> {
        let mut order: Vec<String> = Vec::new();
        let mut map: HashMap<String, Vec<TimelineEvent>> = HashMap::new();
        for ev in events {
            let label = match group_by {
                TimelineGroupBy::Day => ev.timestamp.format("%Y-%m-%d").to_string(),
                TimelineGroupBy::Week => {
                    let y = ev.timestamp.year();
                    let w = ev.timestamp.iso_week().week();
                    format!("{}-W{:02}", y, w)
                }
                TimelineGroupBy::Month => ev.timestamp.format("%Y-%m").to_string(),
                TimelineGroupBy::EventType => format!("{:?}", ev.event_type),
                TimelineGroupBy::Evidence => ev.evidence_name.clone().unwrap_or_else(|| {
                    ev.evidence_id
                        .clone()
                        .unwrap_or_else(|| "Project".to_string())
                }),
                TimelineGroupBy::Source => format!("{:?}", ev.timestamp_source),
            };
            if !map.contains_key(&label) {
                order.push(label.clone());
            }
            map.entry(label).or_default().push(ev.clone());
        }
        order
            .into_iter()
            .map(|label| {
                let evs = map.remove(&label).unwrap_or_default();
                let start = evs.first().map(|e| e.timestamp);
                let end = evs.last().map(|e| e.timestamp);
                let mut seen = HashSet::new();
                let mut evidence_ids = Vec::new();
                let mut event_ids = Vec::new();
                for e in &evs {
                    event_ids.push(e.id.clone());
                    if let Some(id) = &e.evidence_id {
                        if seen.insert(id.clone()) {
                            evidence_ids.push(id.clone());
                        }
                    }
                }
                TimelineGroup { label, start, end, event_ids, evidence_ids, events: evs }
            })
            .collect()
    }

    fn extract_events_from_evidence(&self, evidence: &EvidenceItem) -> Vec<TimelineEvent> {
        let mut events = Vec::new();
        let push = |events: &mut Vec<TimelineEvent>,
                    ts: DateTime<Utc>,
                    src: TimestampSource,
                    ty: TimelineEventType,
                    title: String,
                    desc: Option<String>,
                    meta: serde_json::Value,
                    conf: f64| {
            events.push(
                TimelineEvent::new(
                    evidence.project_id.clone(),
                    ts,
                    src,
                    Some(evidence.id.clone()),
                    ty,
                    title,
                    desc,
                    meta,
                    conf,
                )
                .with_evidence_name(Some(evidence.name.clone())),
            );
        };

        push(
            &mut events,
            evidence.created_at,
            TimestampSource::FilesystemCreated,
            TimelineEventType::FileCreated,
            format!("File created: {}", evidence.name),
            Some(format!("Original path: {}", evidence.original_path)),
            serde_json::json!({"size": evidence.size, "mime_type": evidence.mime_type}),
            0.9,
        );

        if evidence.modified_at != evidence.created_at {
            push(
                &mut events,
                evidence.modified_at,
                TimestampSource::FilesystemModified,
                TimelineEventType::FileModified,
                format!("File modified: {}", evidence.name),
                None,
                serde_json::json!({}),
                0.8,
            );
        }
        if evidence.accessed_at != evidence.created_at
            && evidence.accessed_at != evidence.modified_at
        {
            push(
                &mut events,
                evidence.accessed_at,
                TimestampSource::FilesystemAccessed,
                TimelineEventType::FileAccessed,
                format!("File accessed: {}", evidence.name),
                None,
                serde_json::json!({}),
                0.6,
            );
        }

        // Capture time (EXIF)
        if let Some(exif) = &evidence.metadata.exif {
            for (key, src, label) in [
                ("DateTimeOriginal", TimestampSource::ExifDateTimeOriginal, "Photo taken (EXIF)"),
                ("DateTimeDigitized", TimestampSource::ExifDateTimeDigitized, "Digitized (EXIF)"),
                ("CreateDate", TimestampSource::ExifDateTimeOriginal, "Created (EXIF)"),
            ] {
                if let Some(v) = exif.get(key) {
                    if let Some(dt) = Self::parse_flexible_datetime_value(v) {
                        if dt != evidence.created_at {
                            push(
                                &mut events,
                                dt,
                                src,
                                TimelineEventType::FileCreated,
                                label.to_string(),
                                Some(format!("{} from EXIF {}", label, key)),
                                serde_json::json!({"exif_key": key}),
                                0.7,
                            );
                        }
                    }
                }
            }
        }

        // Document dates
        if let Some(doc) = &evidence.metadata.document {
            if let Some(d) = doc.created_date {
                push(
                    &mut events,
                    d,
                    TimestampSource::DocumentCreated,
                    TimelineEventType::FileCreated,
                    format!("Document created: {}", evidence.name),
                    doc.title.clone().or_else(|| doc.subject.clone()),
                    serde_json::json!({"author": doc.author, "page_count": doc.page_count}),
                    0.85,
                );
            }
            if let Some(d) = doc.modified_date {
                if Some(d) != doc.created_date && d != evidence.modified_at {
                    push(
                        &mut events,
                        d,
                        TimestampSource::DocumentModified,
                        TimelineEventType::FileModified,
                        format!("Document modified: {}", evidence.name),
                        None,
                        serde_json::json!({}),
                        0.8,
                    );
                }
            }
        }
        if let Some(v) = evidence
            .metadata
            .custom
            .get("document_date")
            .or_else(|| evidence.metadata.custom.get("documentDate"))
        {
            if let Some(dt) = Self::parse_flexible_datetime_value(v) {
                push(
                    &mut events,
                    dt,
                    TimestampSource::DocumentCreated,
                    TimelineEventType::FileCreated,
                    format!("Document date: {}", evidence.name),
                    None,
                    serde_json::json!({"source": "custom.document_date"}),
                    0.75,
                );
            }
        }
        if let Some(v) = evidence
            .metadata
            .custom
            .get("capture_time")
            .or_else(|| evidence.metadata.custom.get("captureTime"))
        {
            if let Some(dt) = Self::parse_flexible_datetime_value(v) {
                push(
                    &mut events,
                    dt,
                    TimestampSource::ExifDateTimeOriginal,
                    TimelineEventType::FileCreated,
                    format!("Captured: {}", evidence.name),
                    None,
                    serde_json::json!({"source": "custom.capture_time"}),
                    0.75,
                );
            }
        }

        for hash in &evidence.hash_records {
            push(
                &mut events,
                hash.computed_at,
                TimestampSource::HashComputed,
                TimelineEventType::EvidenceHashed,
                format!("Hash computed ({:?})", hash.algorithm),
                Some(format!("Digest: {}", hash.digest)),
                serde_json::json!({"algorithm": format!("{:?}", hash.algorithm), "digest": hash.digest}),
                0.95,
            );
        }
        for sig in &evidence.signatures {
            push(
                &mut events,
                sig.signed_at,
                TimestampSource::Signed,
                TimelineEventType::EvidenceSigned,
                format!("Signed ({:?})", sig.algorithm),
                Some(format!("Key: {}", sig.key_id)),
                serde_json::json!({"algorithm": format!("{:?}", sig.algorithm), "key_id": sig.key_id}),
                0.95,
            );
        }
        for redaction in &evidence.redactions {
            push(
                &mut events,
                redaction.applied_at,
                TimestampSource::UserAnnotated,
                TimelineEventType::EvidenceRedacted,
                "Redaction applied".to_string(),
                Some(format!("Rule: {}", redaction.rule_id)),
                serde_json::json!({"rule_id": redaction.rule_id, "reversible": redaction.reversible}),
                0.9,
            );
        }
        for custody in &evidence.chain_of_custody {
            push(
                &mut events,
                custody.timestamp,
                TimestampSource::CustodyEntry,
                TimelineEventType::CustodyTransfer,
                format!("Custody: {:?}", custody.action),
                custody.notes.clone(),
                serde_json::json!({"actor": custody.actor, "action": format!("{:?}", custody.action), "location": custody.location}),
                0.85,
            );
        }
        events
    }

    pub fn merge_timelines(&self, timelines: Vec<Timeline>) -> Timeline {
        let mut all_events = Vec::new();
        let mut project_id = String::new();
        for timeline in timelines {
            if project_id.is_empty() {
                project_id = timeline.project_id.clone();
            }
            all_events.extend(timeline.events);
        }
        all_events.sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
        let groups = Self::build_groups(&all_events, TimelineGroupBy::Day);
        let time_range = match (all_events.first(), all_events.last()) {
            (Some(f), Some(l)) => Some((f.timestamp, l.timestamp)),
            _ => None,
        };
        Timeline {
            project_id,
            events: all_events,
            generated_at: Utc::now(),
            time_range,
            sort_mode: TimelineSortMode::Chronological,
            group_by: TimelineGroupBy::Day,
            groups,
        }
    }

    pub fn filter_timeline(
        &self,
        timeline: &Timeline,
        start: Option<DateTime<Utc>>,
        end: Option<DateTime<Utc>>,
        event_types: Option<Vec<TimelineEventType>>,
        evidence_ids: Option<Vec<String>>,
    ) -> Timeline {
        let mut filtered = timeline.events.clone();
        if let Some(start) = start {
            filtered.retain(|e| e.timestamp >= start);
        }
        if let Some(end) = end {
            filtered.retain(|e| e.timestamp <= end);
        }
        if let Some(types) = event_types {
            filtered.retain(|e| types.contains(&e.event_type));
        }
        if let Some(ids) = evidence_ids {
            filtered.retain(|e| e.evidence_id.as_ref().map_or(false, |id| ids.contains(id)));
        }
        let groups = Self::build_groups(&filtered, timeline.group_by);
        let time_range = match (filtered.first(), filtered.last()) {
            (Some(f), Some(l)) => Some((f.timestamp, l.timestamp)),
            _ => None,
        };
        Timeline {
            project_id: timeline.project_id.clone(),
            events: filtered,
            generated_at: Utc::now(),
            time_range,
            sort_mode: timeline.sort_mode,
            group_by: timeline.group_by,
            groups,
        }
    }

    pub fn add_annotation(
        &self,
        timeline: &mut Timeline,
        project_id: String,
        timestamp: DateTime<Utc>,
        title: String,
        description: Option<String>,
        metadata: serde_json::Value,
    ) -> TimelineEvent {
        let event = TimelineEvent::new(
            project_id,
            timestamp,
            TimestampSource::UserAnnotated,
            None,
            TimelineEventType::Custom,
            title,
            description,
            metadata,
            1.0,
        );
        timeline.events.push(event.clone());
        timeline
            .events
            .sort_by(|a, b| a.timestamp.cmp(&b.timestamp));
        timeline.groups = Self::build_groups(&timeline.events, timeline.group_by);
        timeline.time_range = match (timeline.events.first(), timeline.events.last()) {
            (Some(f), Some(l)) => Some((f.timestamp, l.timestamp)),
            _ => None,
        };
        event
    }

    pub fn export_timeline_json(&self, timeline: &Timeline) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(timeline)
    }

    pub fn export_timeline_csv(&self, timeline: &Timeline) -> Result<String, csv::Error> {
        let mut wtr = csv::Writer::from_writer(vec![]);
        wtr.write_record(&[
            "id",
            "timestamp",
            "source",
            "evidence_id",
            "evidence_name",
            "type",
            "title",
            "description",
            "confidence",
        ])?;
        for event in &timeline.events {
            let ts = event.timestamp.to_rfc3339();
            let src = format!("{:?}", event.timestamp_source);
            let ty = format!("{:?}", event.event_type);
            let conf = event.confidence.to_string();
            wtr.write_record(&[
                event.id.as_str(),
                ts.as_str(),
                src.as_str(),
                event.evidence_id.as_deref().unwrap_or(""),
                event.evidence_name.as_deref().unwrap_or(""),
                ty.as_str(),
                event.title.as_str(),
                event.description.as_deref().unwrap_or(""),
                conf.as_str(),
            ])?;
        }
        wtr.flush()?;
        Ok(String::from_utf8(wtr.into_inner().map_err(|e| e.into_error())?).unwrap())
    }
}

impl Default for TimelineEngine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::evidence::{EvidenceCategory, EvidenceItem};
    use chrono::TimeZone;

    fn sample() -> EvidenceItem {
        let mut e = EvidenceItem::new(
            "p1".into(),
            "a.jpg".into(),
            "/a.jpg".into(),
            "/s/a.jpg".into(),
            "image/jpeg".into(),
            100,
        );
        e.category = EvidenceCategory::Image;
        e.created_at = Utc.with_ymd_and_hms(2024, 1, 3, 10, 0, 0).unwrap();
        e.modified_at = e.created_at;
        e.accessed_at = e.created_at;
        e.metadata.exif = Some(
            [("DateTimeOriginal".to_string(), serde_json::json!("2023:06:15 09:30:00"))]
                .into_iter()
                .collect(),
        );
        e
    }

    #[test]
    fn capture_sort_uses_exif_and_parses_exif_format() {
        assert!(TimelineEngine::parse_flexible_datetime("2023:06:15 09:30:00").is_some());
        let engine = TimelineEngine::new();
        let mut older = sample();
        older.id = "old".into();
        older.name = "old.jpg".into();
        older.created_at = Utc.with_ymd_and_hms(2024, 5, 1, 10, 0, 0).unwrap();
        older.modified_at = older.created_at;
        older.accessed_at = older.created_at;
        let tl = engine.build_timeline_sorted(
            "p1".into(),
            &[sample(), older],
            TimelineSortMode::Capture,
            TimelineGroupBy::Day,
        );
        // both have same EXIF capture date -> created fallback tie-break keeps both, grouped by capture day present
        assert!(tl.groups.iter().any(|g| g.label == "2023-06-15"));
        assert!(tl
            .events
            .iter()
            .any(|e| e.evidence_name.as_deref() == Some("a.jpg")));
    }

    #[test]
    fn document_date_and_groups() {
        let engine = TimelineEngine::new();
        let mut e = sample();
        e.metadata.document = Some(crate::models::evidence::DocumentMetadata {
            author: None,
            title: Some("T".into()),
            subject: None,
            keywords: None,
            creator_tool: None,
            created_date: Some(Utc.with_ymd_and_hms(2022, 2, 2, 8, 0, 0).unwrap()),
            modified_date: None,
            page_count: Some(2),
        });
        let tl = engine.build_timeline_sorted(
            "p1".into(),
            &[e],
            TimelineSortMode::DocumentDate,
            TimelineGroupBy::Month,
        );
        assert_eq!(tl.sort_mode, TimelineSortMode::DocumentDate);
        assert!(tl.groups.iter().any(|g| g.label == "2022-02"));
        assert!(tl
            .events
            .iter()
            .any(|e| e.timestamp_source == TimestampSource::DocumentCreated));
    }
}
