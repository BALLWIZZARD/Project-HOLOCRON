import { describe, it, expect } from 'vitest';
import { escapeHtml, expectedExportFiles, previewForEvidence, buildDossierManifestJson, buildManifestPackage, summarizeEvidence, MAX_PREVIEW_BYTES } from '../../utils/exportPackage';
import { makeEvidence, DIGEST_A } from '../helpers';

describe('escapeHtml', () => {
  it('escapes markup-significant characters', () => {
    expect(escapeHtml('<script>"a" & \'b\'</script>')).toBe('&lt;script&gt;&quot;a&quot; &amp; &#39;b&#39;&lt;/script&gt;');
    expect(escapeHtml('plain')).toBe('plain');
  });
});

describe('export file set', () => {
  it('is exactly the three dossier files', () => {
    expect(expectedExportFiles()).toEqual(['ProjectHolocron_Dossier.html', 'ProjectHolocron_Dossier.pdf', 'manifest.json']);
  });
});

describe('previewForEvidence', () => {
  it('includes small images, omits non-images and oversized images', () => {
    expect(previewForEvidence(makeEvidence({ mime_type: 'image/png', size: 1000 })).include).toBe(true);
    expect(previewForEvidence(makeEvidence()).include).toBe(false);
    const big = previewForEvidence(makeEvidence({ mime_type: 'image/png', size: MAX_PREVIEW_BYTES + 1 }));
    expect(big.include).toBe(false);
    expect(big.reason).toContain('preview limit');
  });
});

describe('buildDossierManifestJson / buildManifestPackage', () => {
  const items = [makeEvidence(), makeEvidence({ id: 'ev-2', name: 'photo.png', mime_type: 'image/png', size: 500 })];
  it('serializes entries, hashes, counts and merkle root', () => {
    const m = buildDossierManifestJson({ projectId: 'p1', projectName: 'Warranty', evidence: items, generatedAt: '2024-01-01T00:00:00Z' });
    expect(m.project_id).toBe('p1');
    expect(m.evidence_count).toBe(2);
    expect(m.merkle_root).toBeTruthy();
    expect((m.entries as never[])[0]).toMatchObject({ evidence_id: 'ev-1', hashes: [{ algorithm: 'Sha256', digest: DIGEST_A }] });
    expect(m.files).toEqual(expectedExportFiles());
  });
  it('empty evidence yields null merkle root and zero readiness', () => {
    const pkg = buildManifestPackage({ projectId: 'p1', projectName: 'Empty', evidence: [] });
    expect(pkg.merkleRoot).toBeNull();
    expect(pkg.readinessScore).toBe(0);
    expect(JSON.parse(pkg.manifestJson).evidence_count).toBe(0);
  });
  it('duplicate-hash evidence is counted in the package summary', () => {
    const pkg = buildManifestPackage({ projectId: 'p1', projectName: 'Dup', evidence: [makeEvidence({ id: 'a' }), makeEvidence({ id: 'b', name: 'copy.pdf' })] });
    expect(pkg.duplicateCount).toBe(1);
    expect(pkg.manifestJson).toContain('"seal_mode"');
  });
  it('summarizeEvidence formats name/mime/size/hash count', () => {
    expect(summarizeEvidence(makeEvidence())).toContain('receipt.pdf');
    expect(summarizeEvidence(makeEvidence())).toContain('1 hash');
    expect(summarizeEvidence(makeEvidence({ hash_records: [] }))).toContain('0 hashes');
  });
});
