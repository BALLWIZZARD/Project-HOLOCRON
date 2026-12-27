import {
  Calendar, Download, List, BarChart, Clock, FilePlus, FileEdit, Package,
  Shield, FileCheck, FileText, GitBranch, Camera, Link2, Plus, Search, AlertTriangle,
} from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { useTimeline, useProject } from '../hooks';
import { useUIStore, useEvidenceStore } from '../state';
import { format, parseISO } from 'date-fns';
import clsx from 'clsx';
import { Modal } from '../components/common/Modal';
import { timelineApi } from '../api';
import type { TimelineEvent, TimelineEventType, TimelineGroupBy, TimelineSortMode } from '../types';

const SORT_MODES: { value: TimelineSortMode; label: string }[] = [
  { value: 'Chronological', label: 'Chronological' },
  { value: 'Creation', label: 'Creation time' },
  { value: 'Capture', label: 'Capture time (EXIF)' },
  { value: 'DocumentDate', label: 'Document date' },
];
const GROUPING: { value: TimelineGroupBy; label: string }[] = [
  { value: 'Day', label: 'By day' },
  { value: 'Week', label: 'By week' },
  { value: 'Month', label: 'By month' },
  { value: 'EventType', label: 'By event type' },
  { value: 'Evidence', label: 'By evidence' },
  { value: 'Source', label: 'By timestamp source' },
];

import { groupTimelineEvents, filterTimelineEvents } from '../utils/evidenceAnalysis';
import { PageHeader } from '../components/common/PageHeader';

function TypeIcon({ type }: { type: TimelineEventType }) {
  const cls = 'w-4 h-4';
  switch (type) {
    case 'FileCreated': return <FilePlus className={cls} />;
    case 'FileModified': return <FileEdit className={cls} />;
    case 'EvidenceCollected': return <Package className={cls} />;
    case 'EvidenceHashed': return <Shield className={cls} />;
    case 'EvidenceSigned': return <FileCheck className={cls} />;
    case 'EvidenceRedacted': return <Shield className={cls} />;
    case 'ManifestCreated': return <FileText className={cls} />;
    case 'CustodyTransfer': return <GitBranch className={cls} />;
    default: return <Clock className={cls} />;
  }
}
function typeColor(type: TimelineEventType): string {
  if (type.includes('Signed') || type.includes('Hashed')) return 'text-success';
  if (type.includes('Redacted')) return 'text-warning';
  if (type.includes('Custody')) return 'text-info';
  return 'text-text-secondary';
}
function typeDotColor(type: TimelineEventType): string {
  if (type.includes('Signed') || type.includes('Hashed')) return 'var(--color-success)';
  if (type.includes('Redacted')) return 'var(--color-warning)';
  if (type.includes('Custody')) return 'var(--color-info)';
  return 'var(--color-text-secondary)';
}

export function TimelineWorkspace() {
  const navigate = useNavigate();
  const { timeline, events, loadTimeline } = useTimeline();
  const { activeProject } = useProject();
  const { addNotification, setActiveWorkspace } = useUIStore();
  const setSelectedEvidence = useEvidenceStore((s) => s.setSelected);
  const [searchQuery, setSearchQuery] = useState('');
  const [selectedEvent, setSelectedEvent] = useState<TimelineEvent | null>(null);
  const [viewMode, setViewMode] = useState<'list' | 'chart'>('list');
  const [sortMode, setSortMode] = useState<TimelineSortMode>('Chronological');
  const [groupBy, setGroupBy] = useState<TimelineGroupBy>('Day');
  const [typeFilter, setTypeFilter] = useState<string>('all');
  const [showAnnotate, setShowAnnotate] = useState(false);
  const [annTitle, setAnnTitle] = useState('');
  const [annWhen, setAnnWhen] = useState('');
  const [annDesc, setAnnDesc] = useState('');

  useEffect(() => {
    if (activeProject) void loadTimeline(activeProject.id, sortMode, groupBy);
  }, [activeProject?.id, sortMode, groupBy, loadTimeline]);

  const eventTypes = useMemo(() => Array.from(new Set(events.map((e) => e.event_type))).sort(), [events]);

  const filteredEvents = useMemo(
    () => filterTimelineEvents(events, { type: typeFilter, query: searchQuery }),
    [events, searchQuery, typeFilter],
  );

  const groups = useMemo(() => groupTimelineEvents(filteredEvents, groupBy), [filteredEvents, groupBy]);

  const openEvidence = (event: TimelineEvent) => {
    if (!event.evidence_id) return;
    setSelectedEvidence([event.evidence_id]);
    setActiveWorkspace('evidence');
    navigate('/evidence');
    addNotification({ type: 'info', title: 'Evidence opened', message: event.evidence_name ?? event.evidence_id });
  };

  const handleExport = async (fmt: 'json' | 'csv') => {
    if (!activeProject) return;
    try {
      const data = await timelineApi.export(activeProject.id, fmt);
      const blob = new Blob([data], { type: fmt === 'json' ? 'application/json' : 'text/csv' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `timeline-${activeProject.id}.${fmt}`;
      a.click();
      URL.revokeObjectURL(url);
      addNotification({ type: 'success', title: 'Timeline exported', message: `${fmt.toUpperCase()} file downloaded.` });
    } catch {
      addNotification({ type: 'error', title: 'Export failed', message: 'Could not export the timeline.' });
    }
  };

  const handleAnnotate = async () => {
    if (!activeProject || !annTitle.trim() || !annWhen) return;
    try {
      await timelineApi.addAnnotation(activeProject.id, new Date(annWhen).toISOString(), annTitle.trim(), annDesc.trim() || undefined);
      setShowAnnotate(false); setAnnTitle(''); setAnnWhen(''); setAnnDesc('');
      await loadTimeline(activeProject.id, sortMode, groupBy);
      addNotification({ type: 'success', title: 'Annotation added' });
    } catch {
      addNotification({ type: 'error', title: 'Annotation failed' });
    }
  };

  return (
    <div className="workspace timeline-workspace">
      <div className="workspace-header">
        <PageHeader index="02" kicker="Chronology" title="Chronology" />
        <div className="workspace-toolbar">
          <div className="flex items-center gap-2 flex-wrap">
            <div className="flex items-center gap-1" role="tablist" aria-label="Sort mode">
              {SORT_MODES.map((m) => (
                <button key={m.value} className={clsx('btn btn-sm', sortMode === m.value ? 'btn-primary' : 'btn-secondary')}
                  onClick={() => setSortMode(m.value)} title={m.label}>
                  {m.value === 'Capture' && <Camera className="w-3 h-3 mr-1" />}{m.label}
                </button>
              ))}
            </div>
            <select className="input select w-auto" value={groupBy} onChange={(e) => setGroupBy(e.target.value as TimelineGroupBy)} aria-label="Group events">
              {GROUPING.map((g) => <option key={g.value} value={g.value}>{g.label}</option>)}
            </select>
            <select className="input select w-auto" value={typeFilter} onChange={(e) => setTypeFilter(e.target.value)} aria-label="Filter by event type">
              <option value="all">All event types</option>
              {eventTypes.map((t) => <option key={t} value={t}>{t}</option>)}
            </select>
            <div className="relative">
              <Search className="w-4 h-4 absolute left-2 top-1/2 -translate-y-1/2 text-text-tertiary" />
              <input type="text" placeholder="Search events..." value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)} className="input w-56 pl-8" />
            </div>
            <div className="flex items-center gap-1 border-l border-border-primary pl-3">
              <button className={clsx('btn btn-icon btn-sm', viewMode === 'list' && 'btn-primary')} onClick={() => setViewMode('list')} aria-label="List view"><List className="w-4 h-4" /></button>
              <button className={clsx('btn btn-icon btn-sm', viewMode === 'chart' && 'btn-primary')} onClick={() => setViewMode('chart')} aria-label="Visual timeline"><BarChart className="w-4 h-4" /></button>
            </div>
            <Link className="btn btn-secondary" to="/gaps"><AlertTriangle className="w-4 h-4" /><span>Readiness &amp; Gaps</span></Link>
            <button className="btn btn-secondary" onClick={() => setShowAnnotate((v) => !v)}><Plus className="w-4 h-4" /><span>Annotate</span></button>
            <button className="btn btn-secondary" onClick={() => void handleExport('json')}><Download className="w-4 h-4" /><span>JSON</span></button>
            <button className="btn btn-secondary" onClick={() => void handleExport('csv')}><span>CSV</span></button>
          </div>
        </div>
      </div>

      {timeline?.time_range && (
        <p className="text-sm text-text-secondary px-5 pb-1">
          {filteredEvents.length} event(s) · {format(parseISO(timeline.time_range[0]), 'PP')} — {format(parseISO(timeline.time_range[1]), 'PP')}
          {' · sorted by '}{SORT_MODES.find((m) => m.value === sortMode)?.label}
        </p>
      )}

      {showAnnotate && (
        <div className="px-5 pb-3 flex items-end gap-2 flex-wrap">
          <input type="datetime-local" className="input" value={annWhen} onChange={(e) => setAnnWhen(e.target.value)} aria-label="Annotation time" />
          <input type="text" className="input flex-1 min-w-48" placeholder="Annotation title" value={annTitle} onChange={(e) => setAnnTitle(e.target.value)} />
          <input type="text" className="input flex-1 min-w-48" placeholder="Description (optional)" value={annDesc} onChange={(e) => setAnnDesc(e.target.value)} />
          <button className="btn btn-primary btn-sm" disabled={!annTitle.trim() || !annWhen} onClick={() => void handleAnnotate()}>Add</button>
        </div>
      )}

      <div className="workspace-panel flex-1">
        <div className="workspace-panel-body overflow-y-auto flex-1 px-5">
          {!activeProject ? (
            <EmptyState message="Select a project to view its timeline." />
          ) : filteredEvents.length === 0 ? (
            <EmptyState message="No timeline events yet. Add evidence and events will appear here, sorted by creation, capture and document dates." />
          ) : viewMode === 'chart' ? (
            <VisualTimeline events={filteredEvents} onSelect={setSelectedEvent} />
          ) : (
            <div className="space-y-8 pb-6">
              {groups.map((g) => (
                <section key={g.label}>
                  <div className="flex items-center gap-3 mb-3">
                    <h3 className="text-sm font-semibold text-text-secondary">{g.label}</h3>
                    <span className="badge badge-neutral">{g.events.length}</span>
                    <div className="h-px flex-1 bg-border-primary" />
                  </div>
                  <div className="relative ml-2 pl-6 border-l-2 border-border-primary space-y-2">
                    {g.events.map((event) => (
                      <TimelineEventItem key={event.id} event={event}
                        selected={selectedEvent?.id === event.id}
                        onClick={() => setSelectedEvent(event)}
                        onOpenEvidence={() => openEvidence(event)} />
                    ))}
                  </div>
                </section>
              ))}
            </div>
          )}
        </div>
      </div>

      {selectedEvent && (
        <Modal isOpen onClose={() => setSelectedEvent(null)} title="Event Details" size="md">
          <div className="space-y-4">
            <div className="flex items-center gap-3">
              <div className={clsx('w-12 h-12 rounded-lg flex items-center justify-center', typeColor(selectedEvent.event_type))}>
                <TypeIcon type={selectedEvent.event_type} />
              </div>
              <div>
                <h3 className="font-semibold">{selectedEvent.title}</h3>
                <p className="text-sm text-text-secondary">{selectedEvent.event_type}</p>
              </div>
            </div>
            <div className="grid grid-cols-2 gap-4 text-sm">
              <div><span className="text-text-tertiary">Timestamp</span><p className="font-mono">{format(parseISO(selectedEvent.timestamp), 'PPpp')}</p></div>
              <div><span className="text-text-tertiary">Source</span><p>{selectedEvent.timestamp_source}</p></div>
              <div><span className="text-text-tertiary">Confidence</span><p>{Math.round(selectedEvent.confidence * 100)}%</p></div>
              {selectedEvent.evidence_id && (
                <div>
                  <span className="text-text-tertiary">Linked evidence</span>
                  <button className="btn btn-secondary btn-sm mt-1" onClick={() => { openEvidence(selectedEvent); setSelectedEvent(null); }}>
                    <Link2 className="w-3 h-3" />{selectedEvent.evidence_name ?? selectedEvent.evidence_id}
                  </button>
                </div>
              )}
            </div>
            {selectedEvent.description && <div><span className="text-text-tertiary text-sm">Description</span><p className="mt-1">{selectedEvent.description}</p></div>}
            {selectedEvent.metadata && Object.keys(selectedEvent.metadata).length > 0 && (
              <details>
                <summary className="text-sm font-medium cursor-pointer">Metadata</summary>
                <pre className="mt-2 text-xs bg-bg-tertiary p-3 rounded overflow-auto">{JSON.stringify(selectedEvent.metadata, null, 2)}</pre>
              </details>
            )}
          </div>
        </Modal>
      )}
    </div>
  );
}

function EmptyState({ message }: { message: string }) {
  return (
    <div className="empty-state flex-1">
      <Calendar className="empty-state-icon" />
      <h3 className="empty-state-title">No events</h3>
      <p className="empty-state-description">{message}</p>
    </div>
  );
}

function TimelineEventItem({ event, selected, onClick, onOpenEvidence }: {
  event: TimelineEvent; selected: boolean; onClick: () => void; onOpenEvidence: () => void;
}) {
  return (
    <div className={clsx('timeline-event-item w-full flex items-start gap-3 p-3 rounded-lg text-left transition-colors relative',
      selected ? 'bg-accent-muted/50 border border-accent-primary' : 'hover:bg-bg-hover border border-transparent')}
      role="button" tabIndex={0} onClick={onClick}
      onKeyDown={(e) => { if (e.key === 'Enter') onClick(); }}>
      <span className="absolute -left-[27px] top-4 w-3 h-3 rounded-full border-2 border-bg-primary" style={{ backgroundColor: typeDotColor(event.event_type) }} />
      <div className={clsx('w-8 h-8 rounded-lg flex items-center justify-center flex-shrink-0', typeColor(event.event_type))}>
        <TypeIcon type={event.event_type} />
      </div>
      <div className="flex-1 min-w-0">
        <div className="flex items-center gap-2 flex-wrap">
          <span className="font-medium">{event.title}</span>
          <span className="text-xs text-text-tertiary font-mono">{format(parseISO(event.timestamp), 'HH:mm:ss')}</span>
        </div>
        {event.description && <p className="text-sm text-text-secondary mt-1">{event.description}</p>}
        <div className="flex items-center gap-2 mt-1 text-xs text-text-tertiary flex-wrap">
          <span className="badge badge-neutral">{event.event_type}</span>
          <span className="badge badge-neutral">{event.timestamp_source}</span>
          {event.evidence_id && (
            <button className="inline-flex items-center gap-1 text-accent-primary hover:underline"
              onClick={(e) => { e.stopPropagation(); onOpenEvidence(); }}>
              <Link2 className="w-3 h-3" />{event.evidence_name ?? `${event.evidence_id.slice(0, 8)}…`}
            </button>
          )}
          <span>{Math.round(event.confidence * 100)}%</span>
        </div>
      </div>
    </div>
  );
}

function VisualTimeline({ events, onSelect }: { events: TimelineEvent[]; onSelect: (e: TimelineEvent) => void }) {
  const times = events.map((e) => parseISO(e.timestamp).getTime());
  const min = Math.min(...times); const max = Math.max(...times); const span = Math.max(max - min, 1);
  return (
    <div className="py-8">
      <div className="relative h-40 mx-4">
        <div className="absolute left-0 right-0 top-1/2 h-0.5 bg-border-secondary" />
        {events.map((e, i) => {
          const left = ((parseISO(e.timestamp).getTime() - min) / span) * 100;
          const above = i % 2 === 0;
          return (
            <button key={e.id} title={`${e.title} — ${format(parseISO(e.timestamp), 'PPpp')}`}
              className="absolute w-3.5 h-3.5 rounded-full border-2 border-bg-primary hover:scale-150 transition-transform"
              style={{ left: `calc(${left}% - 7px)`, top: above ? '32%' : '62%', backgroundColor: typeDotColor(e.event_type) }}
              onClick={() => onSelect(e)} aria-label={e.title} />
          );
        })}
      </div>
      <div className="flex justify-between text-xs text-text-tertiary mx-4">
        <span>{format(new Date(min), 'PP')}</span><span>{format(new Date(max), 'PP')}</span>
      </div>
      <p className="text-center text-sm text-text-tertiary mt-4">Hover a point for its event; click for details and the linked evidence.</p>
    </div>
  );
}
