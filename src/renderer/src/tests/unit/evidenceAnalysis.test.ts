import { describe, it, expect } from 'vitest';
import {
  getDescription, hasDescription, hasCategory, hasHash, hasCustody, isOrphanLocal,
  detectDuplicateHashes, detectProofChainGaps, detectLocalGaps, assessReadinessLocal,
  parseFlexibleTimestamp, primaryTimestamp, sortEvidenceByMode, groupTimelineEvents,
  filterTimelineEvents, sortTimelineEvents,
} from '../../utils/evidenceAnalysis';
import { EvidenceCategory } from '../../types/evidence';
import { HashAlgorithm } from '../../types/hash';
import { makeEvidence, makeEvent, DIGEST_B } from '../helpers';

const bareDoc = () => makeEvidence({ metadata: { filesystem: null, exif: {}, document: null, custom: {} } });

describe('description/category/hash/custody/orphan predicates', () => {
  it('reads custom description keys in order, then document subject/title', () => {
    expect(getDescription(makeEvidence())).toBe('Supplier receipt for equipment');
    const bySummary = bareDoc(); (bySummary.metadata.custom as Record<string, unknown>).summary = 'Sum';
    expect(getDescription(bySummary)).toBe('Sum');
    const byDoc = makeEvidence({ metadata: { filesystem: null, exif: {}, document: { author: null, title: 'T', subject: 'Subj', keywords: null, creator_tool: null, created_date: null, modified_date: null, page_count: null }, custom: {} } });
    expect(getDescription(byDoc)).toBe('Subj');
    const byTitle = makeEvidence({ metadata: { filesystem: null, exif: {}, document: { author: null, title: 'OnlyTitle', subject: null, keywords: null, creator_tool: null, created_date: null, modified_date: null, page_count: null }, custom: {} } });
    expect(getDescription(byTitle)).toBe('OnlyTitle');
    expect(getDescription(bareDoc())).toBe('');
    expect(hasDescription(bareDoc())).toBe(false);
  });
  it('category from custom field or non-Other enum', () => {
    expect(hasCategory(makeEvidence())).toBe(true);
    const other = makeEvidence({ category: EvidenceCategory.Other, metadata: { filesystem: null, exif: {}, document: null, custom: { description: 'd' } } });
    expect(hasCategory(other)).toBe(false);
    (other.metadata.custom as Record<string, unknown>).category = 'Warranty';
    expect(hasCategory(other)).toBe(true);
  });
  it('hash/custody/orphan predicates', () => {
    expect(hasHash(makeEvidence())).toBe(true);
    expect(hasHash(makeEvidence({ hash_records: [] }))).toBe(false);
    expect(hasCustody(makeEvidence())).toBe(true);
    expect(hasCustody(makeEvidence({ chain_of_custody: [] }))).toBe(false);
    expect(isOrphanLocal(makeEvidence({ stored_path: '' }))).toBe(true);
    expect(isOrphanLocal(makeEvidence(), new Set(['ev-1']))).toBe(true);
    expect(isOrphanLocal(makeEvidence())).toBe(false);
  });
});

describe('duplicate hashes', () => {
  it('groups identical digests across items, ignores unique and empty', () => {
    const a = makeEvidence({ id: 'a' });
    const b = makeEvidence({ id: 'b', name: 'copy.pdf' });
    const c = makeEvidence({ id: 'c', hash_records: [{ id: 'h3', evidence_id: 'c', algorithm: HashAlgorithm.Sha256, digest: DIGEST_B, computed_at: '', computed_by: 'u' }] });
    const groups = detectDuplicateHashes([a, b, c, makeEvidence({ id: 'd', hash_records: [] })]);
    expect(groups).toHaveLength(1);
    expect(groups[0]!.evidenceIds).toEqual(['a', 'b']);
  });
});

describe('proof-chain gaps', () => {
  it('receipt without delivery → warning gap', () => {
    const gaps = detectProofChainGaps([makeEvidence()]);
    expect(gaps.some(g => g.type === 'MissingProofChain')).toBe(true);
  });
  it('receipt + delivery → no proof gap', () => {
    const delivery = makeEvidence({ id: 'd1', name: 'delivery-note.pdf', tags: ['delivery'] });
    expect(detectProofChainGaps([makeEvidence(), delivery])).toEqual([]);
  });
  it('delivery without receipt → gap; contract without signature → gap', () => {
    const delivery = makeEvidence({ id: 'd1', name: 'shipment.pdf', tags: ['shipment'], metadata: { filesystem: null, exif: {}, document: null, custom: {} } });
    expect(detectProofChainGaps([delivery]).some(g => g.title.includes('receipt'))).toBe(true);
    const contract = makeEvidence({ id: 'ct1', name: 'service-agreement.pdf', tags: [] });
    const gaps = detectProofChainGaps([contract]);
    expect(gaps.some(g => g.title.includes('signature'))).toBe(true);
    const signed = makeEvidence({ id: 'ct2', name: 'other.pdf', signatures: [{ id: 's1' } as never] });
    expect(detectProofChainGaps([contract, signed]).some(g => g.title.includes('signature'))).toBe(false);
  });
});

describe('detectLocalGaps + readiness', () => {
  const messy = () => makeEvidence({
    id: 'm1', name: 'mystery.bin', stored_path: '', category: EvidenceCategory.Other,
    hash_records: [], chain_of_custody: [], tags: [],
    metadata: { filesystem: null, exif: {}, document: null, custom: {} },
  });
  it('flags missing description/category, orphan and unverified for a bare item', () => {
    const types = detectLocalGaps([messy()]).map(g => g.type);
    expect(types).toEqual(expect.arrayContaining(['MissingDescription', 'MissingCategory', 'OrphanFile', 'UnverifiedEvidence']));
  });
  it('empty project scores 0 / Incomplete', () => {
    const r = assessReadinessLocal([]);
    expect(r.score).toBe(0); expect(r.level).toBe('Incomplete'); expect(r.evidence_count).toBe(0);
  });
  it('complete item scores high; messy item scores low', () => {
    const good = assessReadinessLocal([makeEvidence(), makeEvidence({ id: 'd1', name: 'delivery.pdf', tags: ['delivery'] })]);
    expect(good.score).toBeGreaterThanOrEqual(75);
    const bad = assessReadinessLocal([messy()]);
    expect(bad.score).toBeLessThan(50);
    expect(bad.level).toBe('Incomplete');
    expect(bad.gap_count).toBeGreaterThan(0);
    expect(bad.explanation).toContain('checks passed');
  });
  it('duplicate hashes reduce readiness and add DuplicateHash gaps', () => {
    const r = assessReadinessLocal([makeEvidence({ id: 'a' }), makeEvidence({ id: 'b', name: 'copy.pdf' })]);
    expect(detectLocalGaps([makeEvidence({ id: 'a' }), makeEvidence({ id: 'b' })]).some(g => g.type === 'DuplicateHash')).toBe(true);
    expect(r.checks_passed).toBeLessThan(r.checks_total);
  });
});

describe('timestamps & timeline ordering', () => {
  it('parses EXIF colon dates, ISO, date-only; rejects junk', () => {
    expect(parseFlexibleTimestamp('2024:01:02 03:04:05')?.getFullYear()).toBe(2024);
    expect(parseFlexibleTimestamp('2024-01-02T03:04:05Z')?.getTime()).toBeGreaterThan(0);
    expect(parseFlexibleTimestamp('2024-01-02')?.getDate()).toBe(2);
    expect(parseFlexibleTimestamp('not-a-date')).toBeNull();
    expect(parseFlexibleTimestamp(42)).toBeNull();
    expect(parseFlexibleTimestamp('')).toBeNull();
    expect(parseFlexibleTimestamp(null)).toBeNull();
  });
  it('primaryTimestamp honours Capture (EXIF) and DocumentDate modes with fallbacks', () => {
    const item = makeEvidence({ metadata: { filesystem: null, exif: { DateTimeOriginal: '2023:05:06 07:08:09' }, document: { author: null, title: null, subject: null, keywords: null, creator_tool: null, created_date: '2022-02-02T00:00:00Z', modified_date: null, page_count: null }, custom: {} } });
    expect(primaryTimestamp(item, 'Capture')?.getFullYear()).toBe(2023);
    expect(primaryTimestamp(item, 'DocumentDate')?.getFullYear()).toBe(2022);
    const custom = makeEvidence({ metadata: { filesystem: null, exif: {}, document: null, custom: { document_date: '2021-03-03' } } });
    expect(primaryTimestamp(custom, 'DocumentDate')?.getFullYear()).toBe(2021);
    expect(primaryTimestamp(makeEvidence(), 'Creation')?.getFullYear()).toBe(2024);
    expect(primaryTimestamp(makeEvidence(), 'Chronological')?.getFullYear()).toBe(2024);
  });
  it('sortEvidenceByMode orders by capture time then name', () => {
    const a = makeEvidence({ id: 'a', name: 'a.pdf', metadata: { filesystem: null, exif: { DateTimeOriginal: '2024:06:01 10:00:00' }, document: null, custom: {} } });
    const b = makeEvidence({ id: 'b', name: 'b.pdf', metadata: { filesystem: null, exif: { DateTimeOriginal: '2023:06:01 10:00:00' }, document: null, custom: {} } });
    expect(sortEvidenceByMode([a, b], 'Capture').map(i => i.id)).toEqual(['b', 'a']);
  });
  it('groups events by day/week/month/type/evidence/source and filters', () => {
    const events = [
      makeEvent({ id: '1' }), makeEvent({ id: '2', timestamp: '2024-01-03T10:00:00Z', event_type: 'EvidenceHashed' }),
      makeEvent({ id: '3', timestamp: '2024-02-01T10:00:00Z', evidence_name: 'other.pdf' }),
    ] as never[];
    expect(groupTimelineEvents(events, 'Day')).toHaveLength(3);
    expect(groupTimelineEvents(events, 'Month')).toHaveLength(2);
    expect(groupTimelineEvents(events, 'EventType').map(g => g.label)).toContain('EvidenceHashed');
    expect(groupTimelineEvents(events, 'Evidence').map(g => g.label)).toContain('other.pdf');
    expect(groupTimelineEvents(events, 'Source')[0]!.label).toBe('FilesystemCreated');
    expect(groupTimelineEvents(events, 'Week')).toHaveLength(2);
    expect(filterTimelineEvents(events, { type: 'EvidenceHashed' })).toHaveLength(1);
    expect(filterTimelineEvents(events, { query: 'receipt' })).toHaveLength(3);
    expect(filterTimelineEvents(events, { query: 'zzz' })).toEqual([]);
    expect(sortTimelineEvents([...events].reverse()).map((e) => e.id)).toEqual(['1', '2', '3']);
  });
});
