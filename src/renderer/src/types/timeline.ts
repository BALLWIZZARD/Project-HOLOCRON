// Mirrors src-tauri/src/models/timeline.rs (serde variant names)

export type TimestampSource =
  | 'FilesystemCreated' | 'FilesystemModified' | 'FilesystemAccessed'
  | 'ExifDateTimeOriginal' | 'ExifDateTimeDigitized'
  | 'DocumentCreated' | 'DocumentModified' | 'ManifestEntry' | 'CustodyEntry'
  | 'UserAnnotated' | 'HashComputed' | 'Signed';

export type TimelineEventType =
  | 'FileCreated' | 'FileModified' | 'FileAccessed' | 'EvidenceCollected'
  | 'EvidenceHashed' | 'EvidenceSigned' | 'EvidenceRedacted' | 'ManifestCreated'
  | 'CustodyTransfer' | 'AnalysisPerformed' | 'ExportGenerated' | 'Custom';

export type TimelineSortMode = 'Chronological' | 'Creation' | 'Capture' | 'DocumentDate';

export type TimelineGroupBy = 'Day' | 'Week' | 'Month' | 'EventType' | 'Evidence' | 'Source';

export interface TimelineEvent {
  id: string;
  project_id: string;
  timestamp: string;
  timestamp_source: TimestampSource;
  evidence_id: string | null;
  evidence_name?: string | null;
  event_type: TimelineEventType;
  title: string;
  description: string | null;
  metadata: Record<string, unknown>;
  confidence: number;
}

export interface TimelineGroup {
  label: string;
  start: string | null;
  end: string | null;
  event_ids: string[];
  evidence_ids: string[];
  events: TimelineEvent[];
}

export interface Timeline {
  project_id: string;
  events: TimelineEvent[];
  generated_at: string;
  time_range: [string, string] | null;
  sort_mode: TimelineSortMode;
  group_by: TimelineGroupBy;
  groups: TimelineGroup[];
}
