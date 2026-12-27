import {
  AlertTriangle, CheckCircle, XCircle, Clock, Hash, Shield, FileText,
  GitBranch, Database, RefreshCw, Loader2, Link2, Lightbulb, FileQuestion,
  Tag, Copy, Unlink, Link2Off,
} from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useGaps, useProject } from '../hooks';
import { useUIStore, useEvidenceStore } from '../state';
import { format, parseISO } from 'date-fns';
import clsx from 'clsx';
import { evidenceApi } from '../api';
import type { Gap, GapSeverity, GapType, ReadinessAssessment } from '../types';
import { readinessLabel } from '../types/gap';
import { PageHeader } from '../components/common/PageHeader';

const TYPE_LABELS: Record<GapType, string> = {
  Temporal: 'Temporal gap', Sequence: 'Sequence gap', HashChain: 'Hash chain',
  Custody: 'Custody', Metadata: 'Metadata', Redundancy: 'Redundancy (duplicate)',
  MissingDescription: 'Missing description', MissingCategory: 'Missing category',
  DuplicateHash: 'Duplicate hash', OrphanFile: 'Orphan file',
  MissingProofChain: 'Missing proof chain', MissingProof: 'Missing proof',
  UnverifiedEvidence: 'Unverified evidence',
};
const SEVERITIES: GapSeverity[] = ['Critical', 'High', 'Medium', 'Low', 'Informational'];
const TYPES = Object.keys(TYPE_LABELS) as GapType[];

function levelColor(score: number): string {
  if (score >= 90) return 'var(--color-success)';
  if (score >= 75) return 'var(--color-info)';
  if (score >= 50) return 'var(--color-warning)';
  return 'var(--color-error)';
}

export function GapsWorkspace() {
  const { report, loading, detectGaps, resolveGap, loadReport, getReadiness } = useGaps();
  const { activeProject } = useProject();
  const { addNotification, setActiveWorkspace } = useUIStore();
  const setSelectedEvidence = useEvidenceStore((s) => s.setSelected);
  const [threshold, setThreshold] = useState(24);
  const [severityFilter, setSeverityFilter] = useState<string>('all');
  const [typeFilter, setTypeFilter] = useState<string>('all');
  const [showResolved, setShowResolved] = useState(false);
  const [assessment, setAssessment] = useState<ReadinessAssessment | null>(null);
  const [evidenceNames, setEvidenceNames] = useState<Record<string, string>>({});

  const refreshAssessment = async (projectId: string, th: number) => {
    try { setAssessment(await getReadiness(projectId, th)); } catch { setAssessment(null); }
  };

  useEffect(() => {
    if (!activeProject) return;
    let cancelled = false;
    (async () => {
      const stored = await loadReport(activeProject.id);
      if (!cancelled && !stored) {
        try { await detectGaps(activeProject.id, threshold); } catch { /* surfaced by button handler */ }
      }
      if (!cancelled) await refreshAssessment(activeProject.id, threshold);
    })();
    evidenceApi.list(activeProject.id)
      .then((items) => { if (!cancelled) setEvidenceNames(Object.fromEntries(items.map((i) => [i.id, i.name]))); })
      .catch(() => undefined);
    return () => { cancelled = true; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeProject?.id]);

  const handleDetect = async () => {
    if (!activeProject) return;
    try {
      await detectGaps(activeProject.id, threshold);
      await refreshAssessment(activeProject.id, threshold);
      addNotification({ type: 'success', title: 'Readiness check complete' });
    } catch {
      addNotification({ type: 'error', title: 'Readiness check failed', message: 'Could not analyze this project.' });
    }
  };

  const filteredGaps = useMemo(() => (report?.gaps ?? []).filter((gap) => {
    if (!showResolved && gap.resolved) return false;
    if (severityFilter !== 'all' && gap.severity !== severityFilter) return false;
    if (typeFilter !== 'all' && gap.gap_type !== typeFilter) return false;
    return true;
  }), [report, severityFilter, typeFilter, showResolved]);

  const openEvidence = (id: string) => {
    setSelectedEvidence([id]);
    setActiveWorkspace('evidence');
  };

  const score = assessment?.score ?? report?.readiness_score ?? 0;
  const level = assessment?.level ?? report?.readiness_level ?? 'Incomplete';
  const riskLabel = assessment?.risk_label ?? (report?.readiness_risk_label || readinessLabel(level));

  return (
    <div className="workspace">
      <div className="workspace-header">
        <PageHeader index="02" kicker="Readiness & Gaps" title="Readiness & Gaps" />
        <div className="workspace-toolbar">
          <div className="flex items-center gap-2">
            <label className="text-sm text-text-secondary" htmlFor="gap-threshold">Temporal threshold:</label>
            <select id="gap-threshold" className="input select w-auto" value={threshold}
              onChange={(e) => setThreshold(Number(e.target.value))}>
              <option value={1}>1 hour</option><option value={6}>6 hours</option>
              <option value={12}>12 hours</option><option value={24}>24 hours</option>
              <option value={48}>48 hours</option><option value={72}>72 hours</option>
              <option value={168}>1 week</option>
            </select>
          </div>
          <div className="flex items-center gap-2 border-l border-border-primary pl-4">
            <select className="input select w-auto" value={severityFilter} onChange={(e) => setSeverityFilter(e.target.value)} aria-label="Filter by severity">
              <option value="all">All severities</option>
              {SEVERITIES.map((s) => <option key={s} value={s}>{s}</option>)}
            </select>
            <select className="input select w-auto" value={typeFilter} onChange={(e) => setTypeFilter(e.target.value)} aria-label="Filter by type">
              <option value="all">All gap types</option>
              {TYPES.map((t) => <option key={t} value={t}>{TYPE_LABELS[t]}</option>)}
            </select>
            <label className="text-sm text-text-secondary flex items-center gap-1">
              <input type="checkbox" checked={showResolved} onChange={(e) => setShowResolved(e.target.checked)} /> Resolved
            </label>
          </div>
          <button className="btn btn-primary" onClick={() => void handleDetect()} disabled={loading || !activeProject}>
            <RefreshCw className={clsx('w-4 h-4', loading && 'animate-spin')} />
            <span>{loading ? 'Analyzing…' : 'Run readiness check'}</span>
          </button>
        </div>
      </div>

      {report && (
        <div className="grid grid-cols-1 lg:grid-cols-[auto_1fr] gap-4 mb-4 px-1">
          <div className="card p-4 flex items-center gap-4">
            <ReadinessGauge score={score} />
            <div>
              <div className="text-2xl font-bold" style={{ color: levelColor(score) }}>{riskLabel}</div>
              <p className="text-sm text-text-secondary">Readiness score <strong>{score}/100</strong></p>
              <p className="text-xs text-text-tertiary mt-1 max-w-sm">
                {assessment?.explanation ?? `${report.evidence_count} evidence item(s) · ${report.summary.unresolved} unresolved gap(s)`}
              </p>
              {assessment && assessment.checks_total > 0 && (
                <p className="text-xs text-text-tertiary">{assessment.checks_passed}/{assessment.checks_total} checks passed</p>
              )}
            </div>
          </div>
          <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
            <StatCard title="Evidence items" value={report.evidence_count} icon={<FileText className="w-6 h-6" />} color="primary" />
            <StatCard title="Unresolved gaps" value={report.summary.unresolved} icon={<AlertTriangle className="w-6 h-6" />} color="warning" />
            <StatCard title="Critical / High" value={`${report.summary.by_severity.Critical ?? 0} / ${report.summary.by_severity.High ?? 0}`} icon={<XCircle className="w-6 h-6" />} color="error" />
            <StatCard title="Resolved" value={report.summary.resolved} icon={<CheckCircle className="w-6 h-6" />} color="success" />
          </div>
        </div>
      )}

      <div className="workspace-panel flex-1">
        <div className="workspace-panel-body overflow-y-auto flex-1">
          {loading ? (
            <div className="flex items-center justify-center h-64"><Loader2 className="w-8 h-8 animate-spin text-accent-primary" /></div>
          ) : !activeProject ? (
            <div className="empty-state flex-1">
              <AlertTriangle className="empty-state-icon" />
              <h3 className="empty-state-title">No project selected</h3>
              <p className="empty-state-description">Select a project to run the readiness check.</p>
            </div>
          ) : !report ? (
            <div className="empty-state flex-1">
              <AlertTriangle className="empty-state-icon" />
              <h3 className="empty-state-title">No readiness check yet</h3>
              <p className="empty-state-description">Click “Run readiness check” to flag missing descriptions, categories, duplicates, orphans and broken proof chains.</p>
            </div>
          ) : filteredGaps.length === 0 ? (
            <div className="empty-state flex-1">
              <CheckCircle className="empty-state-icon text-success" />
              <h3 className="empty-state-title">{report.summary.unresolved === 0 ? 'No gaps found — ready' : 'No gaps match the filters'}</h3>
              <p className="empty-state-description">
                {report.summary.unresolved === 0
                  ? `Readiness ${score}/100 (${riskLabel}). All checks passed for the current filters.`
                  : 'Adjust the severity/type filters or show resolved gaps.'}
              </p>
            </div>
          ) : (
            <div className="space-y-3 pb-4" role="list" aria-label="Readiness warnings">
              {filteredGaps.map((gap) => (
                <GapCard key={gap.id} gap={gap} evidenceNames={evidenceNames}
                  onResolve={() => void resolveGap(gap.id)} onOpenEvidence={openEvidence} />
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function ReadinessGauge({ score }: { score: number }) {
  const r = 34; const c = 2 * Math.PI * r;
  const filled = (Math.min(100, Math.max(0, score)) / 100) * c;
  return (
    <svg width="88" height="88" viewBox="0 0 88 88" role="img" aria-label={`Readiness score ${score} of 100`}>
      <circle cx="44" cy="44" r={r} fill="none" stroke="var(--color-border-secondary)" strokeWidth="8" />
      <circle cx="44" cy="44" r={r} fill="none" stroke={levelColor(score)} strokeWidth="8"
        strokeDasharray={`${filled} ${c}`} strokeLinecap="round" transform="rotate(-90 44 44)" />
      <text x="44" y="49" textAnchor="middle" fontSize="17" fontWeight="700" fill="var(--color-text-primary)">{score}</text>
    </svg>
  );
}

function typeIcon(type: GapType) {
  switch (type) {
    case 'Temporal': return Clock;
    case 'Sequence': return Hash;
    case 'HashChain': return Shield;
    case 'Custody': return GitBranch;
    case 'Metadata': return FileText;
    case 'MissingDescription': return FileQuestion;
    case 'MissingCategory': return Tag;
    case 'DuplicateHash': case 'Redundancy': return Copy;
    case 'OrphanFile': return Unlink;
    case 'MissingProofChain': case 'MissingProof': return Link2Off;
    default: return Database;
  }
}
const SEVERITY_BORDER: Record<GapSeverity, string> = {
  Critical: 'border-error bg-error/10', High: 'border-error/50 bg-error/5',
  Medium: 'border-warning bg-warning/10', Low: 'border-info bg-info/10',
  Informational: 'border-border-secondary bg-bg-tertiary',
};

function GapCard({ gap, evidenceNames, onResolve, onOpenEvidence }: {
  gap: Gap; evidenceNames: Record<string, string>; onResolve: () => void; onOpenEvidence: (id: string) => void;
}) {
  const Icon = typeIcon(gap.gap_type);
  return (
    <article className={clsx('card p-4', SEVERITY_BORDER[gap.severity])} role="listitem">
      <div className="flex items-start gap-3">
        <div className="w-10 h-10 rounded-lg flex items-center justify-center flex-shrink-0"
          style={{ color: `var(--color-${gap.severity.toLowerCase()})`, background: 'var(--color-bg-tertiary)' }}>
          <Icon className="w-5 h-5" />
        </div>
        <div className="flex-1 min-w-0">
          <div className="flex items-center gap-2 flex-wrap">
            <h4 className="font-semibold">{gap.title}</h4>
            <span className={clsx('badge badge-sm', `badge-${gap.severity.toLowerCase()}`)}>{gap.severity}</span>
            <span className="badge badge-neutral">{TYPE_LABELS[gap.gap_type] ?? gap.gap_type}</span>
          </div>
          <p className="text-sm text-text-secondary mt-1">{gap.description}</p>
          {gap.time_range && (
            <div className="mt-2 text-xs text-text-tertiary flex items-center gap-4 flex-wrap">
              <span>Gap: {gap.time_range.actual_interval}</span>
              {gap.time_range.expected_interval && <span>Expected: {gap.time_range.expected_interval}</span>}
              <span>{format(parseISO(gap.time_range.start), 'PPp')} – {format(parseISO(gap.time_range.end), 'PPp')}</span>
            </div>
          )}
          {gap.sequence_range && gap.sequence_range.missing.length > 0 && (
            <div className="mt-2 text-xs text-text-tertiary">Missing: {gap.sequence_range.missing.join(', ')}</div>
          )}
          {gap.evidence_ids.length > 0 && (
            <div className="mt-2 flex items-center gap-2 flex-wrap">
              <span className="text-xs text-text-tertiary">Affected evidence:</span>
              {gap.evidence_ids.map((id) => (
                <button key={id} className="badge badge-neutral inline-flex items-center gap-1 hover:text-accent-primary"
                  onClick={() => onOpenEvidence(id)} title={id}>
                  <Link2 className="w-3 h-3" />{evidenceNames[id] ?? `${id.slice(0, 8)}…`}
                </button>
              ))}
            </div>
          )}
        </div>
        <div className="flex items-center gap-2 flex-shrink-0">
          {!gap.resolved ? (
            <button className="btn btn-primary btn-sm" onClick={onResolve}><CheckCircle className="w-4 h-4" /><span>Resolve</span></button>
          ) : (
            <span className="text-success flex items-center gap-1 text-sm">
              <CheckCircle className="w-4 h-4" />Resolved{gap.resolved_at ? ` ${format(parseISO(gap.resolved_at), 'PPp')}` : ''}
            </span>
          )}
        </div>
      </div>
      {gap.suggested_resolution && (
        <div className="mt-3 p-3 bg-bg-tertiary rounded-md flex gap-2">
          <Lightbulb className="w-4 h-4 flex-shrink-0 text-warning mt-0.5" />
          <p className="text-sm"><strong>Suggested:</strong> {gap.suggested_resolution}</p>
        </div>
      )}
    </article>
  );
}

function StatCard({ title, value, icon, color }: { title: string; value: React.ReactNode; icon: React.ReactNode; color: string }) {
  const colors: Record<string, string> = { primary: 'text-accent-primary', success: 'text-success', warning: 'text-warning', error: 'text-error' };
  return (
    <div className="card"><div className="card-body">
      <div className="flex items-center justify-between">
        <div>
          <p className="text-sm text-text-secondary">{title}</p>
          <p className="text-3xl font-bold text-text-primary mt-1">{value}</p>
        </div>
        <div className={clsx('w-12 h-12 rounded-lg flex items-center justify-center', colors[color] ?? '')}
          style={{ background: 'var(--color-bg-tertiary)' }}>{icon}</div>
      </div>
    </div></div>
  );
}
