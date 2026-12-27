import {
  FileOutput, Shield, Lock, Hash, CheckCircle, AlertTriangle, Loader2,
  Download, Copy, Eye, EyeOff, FolderOpen, FileCheck, ShieldCheck,
} from 'lucide-react';
import { useCallback, useEffect, useState } from 'react';
import clsx from 'clsx';
import { format, parseISO } from 'date-fns';
import { open, save } from '@tauri-apps/plugin-dialog';
import { useProject, useEvidence } from '../hooks';
import { useUIStore } from '../state';
import { dossierApi, manifestApi, sealApi } from '../api';
import type { DossierExport, DossierPackageResult, DossierSealMode, Manifest } from '../types';
import { buildManifestPackage, expectedExportFiles } from '../utils/exportPackage';
import { useMemo } from 'react';
import { PageHeader } from '../components/common/PageHeader';

export function DossierWorkspace() {
  const { activeProject } = useProject();
  const { items: evidenceItems, loadEvidence } = useEvidence();
  const { addNotification } = useUIStore();
  const [activeTab, setActiveTab] = useState<'export' | 'seal' | 'manage'>('export');

  // Export-package state
  const [dossierName, setDossierName] = useState('');
  const [outputDir, setOutputDir] = useState('');
  const [sealMode, setSealMode] = useState<DossierSealMode>('standard-sha256');
  const [passphrase, setPassphrase] = useState('');
  const [confirmPassphrase, setConfirmPassphrase] = useState('');
  const [showPassphrase, setShowPassphrase] = useState(false);
  const [generating, setGenerating] = useState(false);
  const [result, setResult] = useState<DossierPackageResult | null>(null);

  // Seal-tab state
  const [selectedManifest, setSelectedManifest] = useState('');
  const [sealing, setSealing] = useState(false);
  const [sealOutput, setSealOutput] = useState<string | null>(null);

  // Manage state
  const [manifests, setManifests] = useState<Manifest[]>([]);
  const [dossiers, setDossiers] = useState<DossierExport[]>([]);
  const [listing, setListing] = useState(false);

  const loadLists = useCallback(async () => {
    if (!activeProject) return;
    setListing(true);
    try {
      const [ms, ds] = await Promise.all([
        manifestApi.list(activeProject.id).catch(() => [] as Manifest[]),
        dossierApi.list(activeProject.id).catch(() => [] as DossierExport[]),
      ]);
      setManifests(ms);
      setDossiers(ds);
    } finally {
      setListing(false);
    }
  }, [activeProject]);

  useEffect(() => {
    if (activeProject) {
      void loadEvidence(activeProject.id);
      void loadLists();
      setResult(null);
    }
  }, [activeProject?.id, loadEvidence, loadLists]);

  const projectEvidence = evidenceItems.filter((e) => e.project_id === activeProject?.id);

  const pkgPreview = useMemo(() => (activeProject ? buildManifestPackage({
    projectId: activeProject.id, projectName: activeProject.name,
    evidence: projectEvidence, sealMode,
  }) : null), [activeProject?.id, projectEvidence.length, sealMode]); // eslint-disable-line react-hooks/exhaustive-deps

  const pickOutputDir = async () => {
    const picked = await open({ directory: true, multiple: false, title: 'Choose dossier export folder' });
    if (typeof picked === 'string') setOutputDir(picked);
  };

  const handleGeneratePackage = async () => {
    if (!activeProject) {
      addNotification({ type: 'error', title: 'No active project', message: 'Select a project first.' });
      return;
    }
    const needsPassphrase = sealMode === 'hmac-sha256' || sealMode === 'hmac-sha512' || sealMode === 'hmac-blake3' || sealMode === 'aes-256-gcm';
    if (needsPassphrase) {
      if (!passphrase) { addNotification({ type: 'error', title: 'Passphrase required', message: `Enter a signing passphrase for ${sealMode} sealing.` }); return; }
      if (passphrase !== confirmPassphrase) { addNotification({ type: 'error', title: 'Passphrase mismatch' }); return; }
      if (passphrase.length < 8) { addNotification({ type: 'warning', title: 'Weak passphrase', message: 'Use at least 8 characters.' }); return; }
    }
    setGenerating(true);
    try {
      const res = await dossierApi.exportPackage({
        projectId: activeProject.id,
        dossierName: dossierName.trim() || null,
        outputDir: outputDir.trim() || null,
        sealMode,
        sealPassphrase: sealMode === 'hmac-sha256' ? passphrase : null,
        createdBy: 'user',
      });
      setResult(res);
      setPassphrase(''); setConfirmPassphrase('');
      addNotification({ type: 'success', title: 'Dossier package generated', message: `3 files written to ${res.output_dir}` });
      void loadLists();
    } catch (err) {
      addNotification({ type: 'error', title: 'Package generation failed', message: String(err) });
    } finally {
      setGenerating(false);
    }
  };

  const handleSeal = async () => {
    if (!activeProject || !selectedManifest) {
      addNotification({ type: 'error', title: 'Select a manifest to seal.' });
      return;
    }
    const needsPassphrase = sealMode === 'hmac-sha256' || sealMode === 'hmac-sha512' || sealMode === 'hmac-blake3' || sealMode === 'aes-256-gcm';
    if (needsPassphrase && (!passphrase || passphrase !== confirmPassphrase)) {
      addNotification({ type: 'error', title: 'Passphrases do not match.' });
      return;
    }
    const savePath = await save({ filters: [{ name: 'Sealed manifest', extensions: ['json'] }], defaultPath: 'manifest-sealed.json' });
    if (!savePath) return;
    setSealing(true);
    try {
      const out = await sealApi.exportSealedDossier(
        activeProject.id, selectedManifest, savePath, sealMode,
        needsPassphrase ? passphrase : undefined, 'user',
      );
      setSealOutput(out);
      setPassphrase(''); setConfirmPassphrase('');
      addNotification({ type: 'success', title: 'Dossier sealed', message: out });
    } catch (err) {
      addNotification({ type: 'error', title: 'Sealing failed', message: String(err) });
    } finally {
      setSealing(false);
    }
  };

  const handleExportManifest = async (manifest: Manifest) => {
    try {
      const json = await manifestApi.export(manifest.id, 'json');
      const blob = new Blob([json], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `manifest-${manifest.name}.json`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (err) {
      addNotification({ type: 'error', title: 'Manifest export failed', message: String(err) });
    }
  };

  const copyText = (text: string) => { void navigator.clipboard.writeText(text); };

  return (
    <div className="workspace">
      <div className="workspace-header">
        <div>
          <PageHeader index="04" kicker="Dossier Export" title="Dossier Export" />
          <p className="text-text-secondary mt-2">
          Generate the printable HTML dossier, PDF dossier and sealed <code>manifest.json</code> package — entirely offline.
          </p>
        </div>
      </div>

      <div className="flex items-center gap-2 pb-4" role="tablist" aria-label="Dossier tools">
        <button role="tab" aria-selected={activeTab === 'export'} className={clsx('btn btn-sm', activeTab === 'export' ? 'btn-primary' : 'btn-secondary')} onClick={() => setActiveTab('export')}>
          <FileOutput className="w-4 h-4" /><span>Export Package</span>
        </button>
        <button role="tab" aria-selected={activeTab === 'seal'} className={clsx('btn btn-sm', activeTab === 'seal' ? 'btn-primary' : 'btn-secondary')} onClick={() => setActiveTab('seal')}>
          <Shield className="w-4 h-4" /><span>Apply Seal</span>
        </button>
        <button role="tab" aria-selected={activeTab === 'manage'} className={clsx('btn btn-sm', activeTab === 'manage' ? 'btn-primary' : 'btn-secondary')} onClick={() => void loadLists().then(() => setActiveTab('manage'))}>
          <FileCheck className="w-4 h-4" /><span>Manage Exports</span>
        </button>
      </div>

      {activeTab === 'export' && (
        <div className="workspace-panel flex-1">
          <div className="workspace-panel-body overflow-y-auto flex-1 space-y-4 max-w-3xl">
            <section className="card"><div className="card-body space-y-3">
              <h3 className="font-semibold">1 · Package contents</h3>
              <p className="text-sm text-text-secondary">
                One click generates all three files into the export folder — cover summary, table of contents,
                evidence log, embedded preview images, full hashes, seal details, verification instructions,
                timeline, readiness report and gap report.
              </p>
              <ul className="text-sm font-mono space-y-1">
                <li>ProjectHolocron_Dossier.html <span className="text-text-tertiary">— printable, preview images embedded</span></li>
                <li>ProjectHolocron_Dossier.pdf <span className="text-text-tertiary">— printable text rendition</span></li>
                <li>manifest.json <span className="text-text-tertiary">— sealed integrity record for the Verify workspace</span></li>
              </ul>
            </div></section>

            <section className="card"><div className="card-body space-y-3">
              <h3 className="font-semibold">2 · Dossier details</h3>
              <div className="input-wrapper">
                <label className="input-label" htmlFor="dossier-name">Dossier name</label>
                <input id="dossier-name" type="text" className="input" placeholder={activeProject ? `${activeProject.name} Dossier` : 'Dossier name'}
                  value={dossierName} onChange={(e) => setDossierName(e.target.value)} />
              </div>
              <div className="input-wrapper">
                <label className="input-label" htmlFor="output-dir">Output folder</label>
                <div className="flex gap-2">
                  <input id="output-dir" type="text" className="input flex-1 font-mono text-sm"
                    placeholder="Default: app data ProjectHolocron/Export" value={outputDir} onChange={(e) => setOutputDir(e.target.value)} />
                  <button className="btn btn-secondary" onClick={() => void pickOutputDir()}><FolderOpen className="w-4 h-4" /><span>Choose…</span></button>
                </div>
              </div>
              <p className="text-sm text-text-tertiary">
                Includes all {projectEvidence.length} evidence item(s) in “{activeProject?.name ?? '—'}”, with timeline, readiness and gap analysis computed at export time.
              </p>
              {pkgPreview && (
                <div className="text-sm space-y-1 p-3 bg-bg-tertiary rounded-md">
                  <p><strong>Pre-export summary:</strong> {pkgPreview.evidenceCount} item(s) · readiness {pkgPreview.readinessScore}/100 · files: {expectedExportFiles().join(', ')}</p>
                  <p className="font-mono text-xs break-all text-text-tertiary">Merkle root: {pkgPreview.merkleRoot ?? '— (no hashes yet)'}</p>
                  {pkgPreview.duplicateCount > 0 && <p className="text-warning flex items-center gap-1"><AlertTriangle className="w-4 h-4" />{pkgPreview.duplicateCount} duplicate-hash group(s) detected — check the Gap Checker before sealing.</p>}
                </div>
              )}
            </div></section>

            <section className="card"><div className="card-body space-y-3">
              <h3 className="font-semibold">3 · Seal type for manifest.json</h3>
              {([
                { value: 'standard-sha256' as DossierSealMode, icon: <Hash className="w-4 h-4" />, label: 'Standard SHA-256', desc: 'Manifest hash seal — verifies publicly, no passphrase.' },
                { value: 'standard-sha3-256' as DossierSealMode, icon: <Hash className="w-4 h-4" />, label: 'Standard SHA3-256', desc: 'SHA-3 hash seal — verifies publicly, no passphrase.' },
                { value: 'hmac-sha256' as DossierSealMode, icon: <Lock className="w-4 h-4" />, label: 'HMAC-SHA256 signed', desc: 'Keyed seal — verification requires the signing passphrase.' },
                { value: 'hmac-sha512' as DossierSealMode, icon: <Lock className="w-4 h-4" />, label: 'HMAC-SHA512 signed', desc: 'Stronger keyed seal — verification requires the signing passphrase.' },
                { value: 'hmac-blake3' as DossierSealMode, icon: <Lock className="w-4 h-4" />, label: 'HMAC-Blake3 signed', desc: 'Keyed Blake3 seal — verification requires the signing passphrase.' },
                { value: 'aes-256-gcm' as DossierSealMode, icon: <Lock className="w-4 h-4" />, label: 'AES-256-GCM encrypted', desc: 'At-rest encryption — manifest encrypted with passphrase-derived key.' },
                { value: 'none' as DossierSealMode, icon: <Shield className="w-4 h-4" />, label: 'No seal', desc: 'Plain manifest.json; integrity rests on the per-file hashes.' },
              ]).map((opt) => {
                return (
                  <label key={opt.value} className={clsx('flex items-start gap-3 p-3 rounded-lg border cursor-pointer',
                    sealMode === opt.value ? 'border-accent-primary bg-accent-muted/30' : 'border-border-primary hover:bg-bg-hover')}>
                    <input type="radio" name="sealMode" className="mt-1" checked={sealMode === opt.value}
                      onChange={() => setSealMode(opt.value)} />
                    <span className="mt-0.5">{opt.icon}</span>
                    <span><strong className="block text-sm">{opt.label}</strong><span className="text-sm text-text-secondary">{opt.desc}</span></span>
                  </label>
                );
              })}
              {(sealMode === 'hmac-sha256' || sealMode === 'hmac-sha512' || sealMode === 'hmac-blake3' || sealMode === 'aes-256-gcm') && (
                <div className="space-y-2 pl-1">
                  <div className="flex gap-2">
                    <input type={showPassphrase ? 'text' : 'password'} className="input flex-1" placeholder="Signing passphrase (min 8 characters)"
                      value={passphrase} onChange={(e) => setPassphrase(e.target.value)} aria-label="Signing passphrase" />
                    <button type="button" className="btn btn-secondary btn-icon" onClick={() => setShowPassphrase((v) => !v)} aria-label="Toggle passphrase visibility">
                      {showPassphrase ? <EyeOff className="w-4 h-4" /> : <Eye className="w-4 h-4" />}
                    </button>
                  </div>
                  <input type={showPassphrase ? 'text' : 'password'} className="input w-full" placeholder="Confirm passphrase"
                    value={confirmPassphrase} onChange={(e) => setConfirmPassphrase(e.target.value)} aria-label="Confirm passphrase" />
                  {passphrase && confirmPassphrase && passphrase !== confirmPassphrase && <p className="text-error text-sm">Passphrases do not match</p>}
                </div>
              )}
            </div></section>

            <button className="btn btn-primary btn-lg" disabled={generating || !activeProject} onClick={() => void handleGeneratePackage()}>
              {generating ? <Loader2 className="w-5 h-5 animate-spin" /> : <FileOutput className="w-5 h-5" />}
              <span>{generating ? 'Generating package…' : 'Generate Dossier Package'}</span>
            </button>
            {!activeProject && <p className="text-sm text-warning">Select a project to enable export.</p>}

            {result && (
              <section className="card"><div className="card-body space-y-2">
                <h3 className="font-semibold flex items-center gap-2"><ShieldCheck className="w-5 h-5 text-success" />Package generated</h3>
                <p className="text-sm text-text-secondary">
                  {result.evidence_count} evidence item(s) · readiness {result.readiness_score}/100 ({result.readiness_level}) · {result.gap_count} open gap(s) · seal: {result.seal_type}
                </p>
                {[
                  ['HTML dossier', result.html_path],
                  ['PDF dossier', result.pdf_path],
                  ['Manifest (sealed)', result.manifest_path],
                ].map(([label, path]) => (
                  <div key={label} className="flex items-center gap-2 text-sm">
                    <span className="w-36 flex-shrink-0 font-medium">{label}</span>
                    <code className="font-mono text-xs flex-1 break-all">{path}</code>
                    <button className="btn btn-secondary btn-sm" onClick={() => copyText(path)} title="Copy path"><Copy className="w-3.5 h-3.5" /></button>
                  </div>
                ))}
                <p className="text-xs font-mono break-all text-text-tertiary">manifest.json Blake3: {result.manifest_hash}</p>
                <p className="text-xs text-text-tertiary">Verify anytime: open the Verify Dossier workspace and drop in manifest.json with the original evidence files.</p>
              </div></section>
            )}
          </div>
        </div>
      )}

      {activeTab === 'seal' && (
        <div className="workspace-panel flex-1">
          <div className="workspace-panel-body overflow-y-auto flex-1 space-y-4 max-w-3xl">
            <section className="card"><div className="card-body space-y-3">
              <h3 className="font-semibold">Seal an existing manifest</h3>
              <p className="text-sm text-text-secondary">Writes a standalone sealed manifest JSON you can verify later with the matching evidence files.</p>
              <select className="input select w-full" value={selectedManifest} onChange={(e) => setSelectedManifest(e.target.value)} aria-label="Manifest to seal">
                <option value="">Select a manifest…</option>
                {manifests.map((m) => (
                  <option key={m.id} value={m.id}>{m.name} ({m.entries.length} entries) — {format(parseISO(m.created_at), 'PPp')}</option>
                ))}
              </select>
              <div className="flex items-center gap-2">
                <label className="text-sm text-text-secondary" htmlFor="seal-mode-sel">Seal mode</label>
                <select id="seal-mode-sel" className="input select w-auto" value={sealMode === 'none' ? 'standard-sha256' : sealMode}
                  onChange={(e) => setSealMode(e.target.value as DossierSealMode)}>
                  <option value="standard-sha256">Standard SHA-256</option>
                  <option value="standard-sha3-256">Standard SHA3-256</option>
                  <option value="hmac-sha256">HMAC-SHA256 signed</option>
                  <option value="hmac-sha512">HMAC-SHA512 signed</option>
                  <option value="hmac-blake3">HMAC-Blake3 signed</option>
                  <option value="aes-256-gcm">AES-256-GCM encrypted</option>
                </select>
              </div>
              {(sealMode === 'hmac-sha256' || sealMode === 'hmac-sha512' || sealMode === 'hmac-blake3' || sealMode === 'aes-256-gcm') && (
                <div className="flex gap-2">
                  <input type={showPassphrase ? 'text' : 'password'} className="input flex-1" placeholder="Signing passphrase"
                    value={passphrase} onChange={(e) => setPassphrase(e.target.value)} aria-label="Signing passphrase" />
                  <input type={showPassphrase ? 'text' : 'password'} className="input flex-1" placeholder="Confirm passphrase"
                    value={confirmPassphrase} onChange={(e) => setConfirmPassphrase(e.target.value)} aria-label="Confirm passphrase" />
                </div>
              )}
              <button className="btn btn-primary" disabled={sealing || !selectedManifest} onClick={() => void handleSeal()}>
                {sealing ? <Loader2 className="w-4 h-4 animate-spin" /> : <Shield className="w-4 h-4" />}
                <span>{sealing ? 'Sealing…' : 'Apply Seal & Save'}</span>
              </button>
              {sealOutput && (
                <p className="text-sm flex items-center gap-2"><CheckCircle className="w-4 h-4 text-success" />
                  Sealed manifest: <code className="font-mono text-xs break-all">{sealOutput}</code>
                  <button className="btn btn-secondary btn-sm" onClick={() => copyText(sealOutput)}><Copy className="w-3.5 h-3.5" /></button>
                </p>
              )}
            </div></section>
          </div>
        </div>
      )}

      {activeTab === 'manage' && (
        <div className="workspace-panel flex-1">
          <div className="workspace-panel-body overflow-y-auto flex-1 space-y-4">
            {listing ? (
              <div className="flex items-center justify-center h-48"><Loader2 className="w-8 h-8 animate-spin text-accent-primary" /></div>
            ) : (
              <>
                <section>
                  <h3 className="font-semibold mb-2">Exported dossiers</h3>
                  {dossiers.length === 0 ? (
                    <p className="text-sm text-text-tertiary flex items-center gap-2"><AlertTriangle className="w-4 h-4" />No dossiers exported yet for this project. Use the Export Package tab.</p>
                  ) : (
                    <div className="space-y-2">
                      {dossiers.map((d) => (
                        <div key={d.id} className="card"><div className="card-body flex items-center gap-3">
                          <FileOutput className="w-5 h-5 flex-shrink-0" />
                          <div className="flex-1 min-w-0">
                            <p className="font-medium truncate">{d.name}</p>
                            <p className="text-xs text-text-tertiary">{format(parseISO(d.created_at), 'PPp')} · {d.evidence_ids.length} item(s)</p>
                            <p className="text-xs font-mono break-all">{d.output_path}</p>
                          </div>
                          <button className="btn btn-secondary btn-sm" onClick={() => copyText(d.output_path)} title="Copy path"><Copy className="w-3.5 h-3.5" /></button>
                        </div></div>
                      ))}
                    </div>
                  )}
                </section>
                <section>
                  <h3 className="font-semibold mb-2">Manifests</h3>
                  {manifests.length === 0 ? (
                    <p className="text-sm text-text-tertiary">No manifests stored for this project. Generating a dossier package creates one automatically.</p>
                  ) : (
                    <div className="space-y-2">
                      {manifests.map((m) => (
                        <div key={m.id} className="card"><div className="card-body flex items-center gap-3">
                          <Hash className="w-5 h-5 flex-shrink-0" />
                          <div className="flex-1 min-w-0">
                            <p className="font-medium truncate">{m.name}</p>
                            <p className="text-xs text-text-tertiary">
                              {m.entries.length} entries · {format(parseISO(m.created_at), 'PPp')}
                              {m.merkle_root && ' · Merkle root set'}
                              {m.signatures.length > 0 && ' · Signed'}
                            </p>
                          </div>
                          <button className="btn btn-secondary btn-sm" onClick={() => void handleExportManifest(m)}>
                            <Download className="w-3.5 h-3.5" /><span>JSON</span>
                          </button>
                        </div></div>
                      ))}
                    </div>
                  )}
                </section>
              </>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
