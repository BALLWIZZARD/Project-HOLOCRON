import { format, parseISO } from 'date-fns';
import type { EvidenceItem } from '../types/evidence';
import type { TimelineEvent, TimelineGroupBy, TimelineSortMode } from '../types/timeline';
import type { GapSeverity, GapType, ReadinessAssessment } from '../types/gap';
import { readinessFromScore } from '../types/gap';

export type LocalGapType = Extract<GapType, 'MissingDescription' | 'MissingCategory' | 'DuplicateHash' | 'OrphanFile' | 'MissingProofChain' | 'UnverifiedEvidence'>;

export interface LocalGap {
  type: LocalGapType;
  severity: GapSeverity;
  evidenceId: string;
  evidenceName: string;
  title: string;
  description: string;
  suggestedResolution: string;
}

const RECEIPT_WORDS = ['receipt', 'invoice', 'payment', 'paid'];
const DELIVERY_WORDS = ['delivery', 'shipment', 'shipped', 'handover', 'delivered'];
const CONTRACT_WORDS = ['contract', 'agreement'];

function haystack(item: EvidenceItem): string {
  return `${item.name} ${(item.tags ?? []).join(' ')} ${String(item.metadata?.custom?.description ?? '')} ${String(item.metadata?.custom?.category ?? '')}`.toLowerCase();
}

export function getDescription(item: EvidenceItem): string {
  const c = item.metadata?.custom ?? {};
  for (const k of ['description', 'summary', 'desc']) {
    const v = c[k]; if (typeof v === 'string' && v.trim()) return v.trim();
  }
  const d = item.metadata?.document;
  if (d?.subject?.trim()) return d.subject.trim();
  if (d?.title?.trim()) return d.title.trim();
  return '';
}

export function getCustomCategory(item: EvidenceItem): string {
  const v = item.metadata?.custom?.category;
  return typeof v === 'string' ? v.trim() : '';
}

export function hasDescription(item: EvidenceItem): boolean { return getDescription(item).length > 0; }
export function hasCategory(item: EvidenceItem): boolean {
  return getCustomCategory(item).length > 0 || (item.category !== 'Other' && !!item.category);
}
export function hasHash(item: EvidenceItem): boolean { return (item.hash_records?.length ?? 0) > 0; }
export function hasCustody(item: EvidenceItem): boolean { return (item.chain_of_custody?.length ?? 0) > 0; }
export function isOrphanLocal(item: EvidenceItem, orphanIds?: ReadonlySet<string>): boolean {
  if (!item.stored_path?.trim()) return true;
  return orphanIds ? orphanIds.has(item.id) : false;
}

export interface DuplicateHashGroup { algorithm: string; digest: string; evidenceIds: string[]; evidenceNames: string[] }

export function detectDuplicateHashes(items: EvidenceItem[]): DuplicateHashGroup[] {
  const map = new Map<string, DuplicateHashGroup>();
  for (const item of items) {
    for (const h of item.hash_records ?? []) {
      if (!h.digest) continue;
      const key = `${h.algorithm}:${h.digest.toLowerCase()}`;
      const g = map.get(key) ?? { algorithm: String(h.algorithm), digest: h.digest, evidenceIds: [], evidenceNames: [] };
      if (!g.evidenceIds.includes(item.id)) { g.evidenceIds.push(item.id); g.evidenceNames.push(item.name); }
      map.set(key, g);
    }
  }
  return [...map.values()].filter(g => g.evidenceIds.length > 1);
}

export function detectProofChainGaps(items: EvidenceItem[]): LocalGap[] {
  const gaps: LocalGap[] = [];
  const allText = items.map(haystack).join(' ');
  const hasDelivery = DELIVERY_WORDS.some(w => allText.includes(w));
  const hasReceipt = RECEIPT_WORDS.some(w => allText.includes(w));
  const hasSigned = items.some(i => (i.signatures?.length ?? 0) > 0);
  for (const item of items) {
    const text = haystack(item);
    if (RECEIPT_WORDS.some(w => text.includes(w)) && !hasDelivery) {
      gaps.push({ type: 'MissingProofChain', severity: 'Medium', evidenceId: item.id, evidenceName: item.name, title: 'Receipt/invoice without delivery proof', description: `"${item.name}" looks like a receipt, invoice or payment record, but no delivery, shipment or handover evidence was found in the project.`, suggestedResolution: 'Add delivery note, shipment tracking or handover confirmation evidence.' });
    }
    if (DELIVERY_WORDS.some(w => text.includes(w)) && !hasReceipt) {
      gaps.push({ type: 'MissingProofChain', severity: 'Medium', evidenceId: item.id, evidenceName: item.name, title: 'Delivery without receipt/payment proof', description: `"${item.name}" looks like delivery/shipment proof, but no receipt, invoice or payment evidence was found.`, suggestedResolution: 'Add the matching receipt, invoice or payment record.' });
    }
    if (CONTRACT_WORDS.some(w => text.includes(w)) && (item.signatures?.length ?? 0) === 0 && !hasSigned) {
      gaps.push({ type: 'MissingProofChain', severity: 'High', evidenceId: item.id, evidenceName: item.name, title: 'Contract/agreement without signature', description: `"${item.name}" looks like a contract or agreement, but no signed evidence was found in the project.`, suggestedResolution: 'Add the signed copy or signature evidence for this contract/agreement.' });
    }
  }
  return gaps;
}

export function detectLocalGaps(items: EvidenceItem[], orphanIds?: ReadonlySet<string>): LocalGap[] {
  const gaps: LocalGap[] = [];
  const dupes = detectDuplicateHashes(items);
  const dupIds = new Set(dupes.flatMap(d => d.evidenceIds));
  for (const item of items) {
    if (!hasDescription(item)) gaps.push({ type: 'MissingDescription', severity: 'Medium', evidenceId: item.id, evidenceName: item.name, title: 'Missing description', description: `"${item.name}" has no description.`, suggestedResolution: 'Add a description explaining what this evidence proves.' });
    if (!hasCategory(item)) gaps.push({ type: 'MissingCategory', severity: 'Low', evidenceId: item.id, evidenceName: item.name, title: 'Missing category', description: `"${item.name}" is categorised as Other with no custom category.`, suggestedResolution: 'Set a category (Document, Image, etc.) or a custom category.' });
    if (isOrphanLocal(item, orphanIds)) gaps.push({ type: 'OrphanFile', severity: 'High', evidenceId: item.id, evidenceName: item.name, title: 'Orphan file', description: `"${item.name}" has no stored file path or its stored file is missing.`, suggestedResolution: 'Re-import the file or remove this evidence record.' });
    if (!hasHash(item)) gaps.push({ type: 'UnverifiedEvidence', severity: 'High', evidenceId: item.id, evidenceName: item.name, title: 'Unverified evidence', description: `"${item.name}" has no hash records.`, suggestedResolution: 'Compute a hash (e.g. Blake3/SHA-256) for this evidence.' });
    if (dupIds.has(item.id)) {
      const d = dupes.find(x => x.evidenceIds.includes(item.id));
      gaps.push({ type: 'DuplicateHash', severity: 'Low', evidenceId: item.id, evidenceName: item.name, title: 'Duplicate hash', description: `"${item.name}" shares hash ${d?.digest.slice(0, 16)}… with ${d ? d.evidenceIds.length - 1 : 0} other item(s) — possible duplicate file.`, suggestedResolution: 'Confirm whether this is an intentional duplicate; remove redundant copies if not.' });
    }
  }
  gaps.push(...detectProofChainGaps(items));
  return gaps;
}

export function assessReadinessLocal(items: EvidenceItem[], orphanIds?: ReadonlySet<string>): ReadinessAssessment {
  const dupIds = new Set(detectDuplicateHashes(items).flatMap(d => d.evidenceIds));
  let passed = 0; let total = 0;
  for (const item of items) {
    const checks = [hasDescription(item), hasCategory(item), hasHash(item), hasCustody(item), !isOrphanLocal(item, orphanIds), !dupIds.has(item.id)];
    total += checks.length; passed += checks.filter(Boolean).length;
  }
  const proofGaps = detectProofChainGaps(items);
  total += items.length > 0 ? 1 : 0;
  if (proofGaps.length === 0 && items.length > 0) passed += 1;
  const score = items.length === 0 || total === 0 ? 0 : Math.round((passed / total) * 100);
  const level = readinessFromScore(score);
  const gaps = detectLocalGaps(items, orphanIds);
  const bySev = (s: GapSeverity) => gaps.filter(g => g.severity === s).length;
  return {
    score, level, risk_label: level === 'NeedsWork' ? 'Needs Work' : level,
    evidence_count: items.length, gap_count: gaps.length,
    critical_count: bySev('Critical'), high_count: bySev('High'), medium_count: bySev('Medium'), low_count: bySev('Low'), informational_count: bySev('Informational'),
    checks_total: total, checks_passed: passed,
    explanation: items.length === 0 ? 'No evidence in project — readiness cannot be assessed.' : `${passed}/${total} checks passed across ${items.length} evidence item(s); ${gaps.length} gap(s) found.`,
  };
}

/** Parse RFC3339, EXIF "YYYY:MM:DD HH:MM:SS", "YYYY-MM-DD HH:MM:SS", date-only. Returns null if unparseable. */
export function parseFlexibleTimestamp(value: unknown): Date | null {
  if (typeof value !== 'string' || !value.trim()) return null;
  const v = value.trim();
  const exif = v.match(/^(\d{4}):(\d{2}):(\d{2})[ T](\d{2}):(\d{2})(?::(\d{2}))?/);
  if (exif) { const d = new Date(Number(exif[1]), Number(exif[2]) - 1, Number(exif[3]), Number(exif[4]), Number(exif[5]), Number(exif[6] ?? 0)); return isNaN(d.getTime()) ? null : d; }
  const d = parseISO(v);
  if (!isNaN(d.getTime())) return d;
  const fallback = new Date(v.replace(' ', 'T'));
  return isNaN(fallback.getTime()) ? null : fallback;
}

function exifDate(item: EvidenceItem): Date | null {
  const exif = (item.metadata?.exif ?? {}) as Record<string, unknown>;
  for (const k of ['DateTimeOriginal', 'CreateDate', 'DateTimeDigitized', 'DateCreated', 'dateTaken']) {
    const d = parseFlexibleTimestamp(exif[k]); if (d) return d;
  }
  return null;
}
function captureOrCreation(item: EvidenceItem): Date | null { return exifDate(item) ?? parseFlexibleTimestamp(item.created_at); }

export function primaryTimestamp(item: EvidenceItem, mode: TimelineSortMode): Date | null {
  switch (mode) {
    case 'Capture': return captureOrCreation(item);
    case 'DocumentDate': {
      const custom = parseFlexibleTimestamp(item.metadata?.custom?.document_date);
      if (custom) return custom;
      const doc = item.metadata?.document;
      return parseFlexibleTimestamp(doc?.created_date) ?? parseFlexibleTimestamp(doc?.modified_date) ?? captureOrCreation(item);
    }
    case 'Creation':
    case 'Chronological':
    default: return parseFlexibleTimestamp(item.created_at) ?? captureOrCreation(item);
  }
}

export function sortEvidenceByMode(items: EvidenceItem[], mode: TimelineSortMode): EvidenceItem[] {
  return [...items].sort((a, b) => {
    const ta = primaryTimestamp(a, mode)?.getTime() ?? 0;
    const tb = primaryTimestamp(b, mode)?.getTime() ?? 0;
    return ta - tb || a.name.localeCompare(b.name);
  });
}

export function groupLabelFor(event: TimelineEvent, groupBy: TimelineGroupBy): string {
  const d = parseISO(event.timestamp);
  switch (groupBy) {
    case 'Week': return format(d, "yyyy-'W'II");
    case 'Month': return format(d, 'MMMM yyyy');
    case 'EventType': return event.event_type;
    case 'Evidence': return event.evidence_name ?? (event.evidence_id ? `Evidence ${event.evidence_id.slice(0, 8)}…` : 'Project');
    case 'Source': return event.timestamp_source;
    default: return format(d, 'EEEE, MMMM d, yyyy');
  }
}

export interface TimelineGroupLocal { label: string; events: TimelineEvent[] }

export function groupTimelineEvents(events: TimelineEvent[], groupBy: TimelineGroupBy): TimelineGroupLocal[] {
  const map = new Map<string, TimelineEvent[]>();
  for (const ev of events) {
    const label = groupLabelFor(ev, groupBy);
    const arr = map.get(label) ?? []; arr.push(ev); map.set(label, arr);
  }
  return [...map.entries()].map(([label, evts]) => ({ label, events: evts }));
}

export function filterTimelineEvents(events: TimelineEvent[], opts: { type?: string; query?: string } = {}): TimelineEvent[] {
  let r = events;
  if (opts.type && opts.type !== 'all') r = r.filter(e => e.event_type === opts.type);
  if (opts.query?.trim()) {
    const q = opts.query.toLowerCase();
    r = r.filter(e => e.title.toLowerCase().includes(q) || e.description?.toLowerCase().includes(q) || e.evidence_id?.toLowerCase().includes(q) || e.evidence_name?.toLowerCase().includes(q));
  }
  return r;
}

export function sortTimelineEvents(events: TimelineEvent[]): TimelineEvent[] {
  return [...events].sort((a, b) => parseISO(a.timestamp).getTime() - parseISO(b.timestamp).getTime());
}
