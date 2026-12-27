import { invoke } from '@tauri-apps/api/core';
import type {
  CreateSealRequest,
  CreateSealResponse,
  VerificationResult,
  SealVerificationInput,
  EvidenceItem,
  EvidenceMetadata,
  HashRecord,
  KeyRecord,
  SignatureRecord,
  Manifest,
  ProjectVerificationReport,
  ManifestValidationResult,
  Timeline,
  TimelineEvent,
  TimelineSortMode,
  TimelineGroupBy,
  GapReport,
  ReadinessAssessment,
  PIIDetectionResult,
  RedactionRecord,
  ImageRedactionRect,
  ApplyImageRedactionResponse,
  RedactionRule,
  DossierExport,
  DossierTemplate,
  DossierPackageResult,
  Project,
} from '../types';

// Evidence API
export const evidenceApi = {
  list: (projectId: string) => invoke<EvidenceItem[]>('list_evidence', { projectId }),
  get: (id: string) => invoke<EvidenceItem | null>('get_evidence', { id }),
  add: (projectId: string, paths: string[]) => invoke<EvidenceItem[]>('add_evidence', { projectId, paths }),
  remove: (id: string) => invoke<void>('remove_evidence', { id }),
  updateMetadata: (id: string, metadata: EvidenceMetadata, tags: string[]) => 
    invoke<void>('update_evidence_metadata', { id, metadata, tags }),
  getPreview: (id: string) => invoke<string | null>('get_evidence_preview', { id }),
  extractMetadata: (id: string) => invoke<EvidenceMetadata>('extract_metadata', { id }),
};

// Hashing API
export const hashingApi = {
  compute: (evidenceId: string, algorithm: string) => 
    invoke<HashRecord>('compute_hash', { evidenceId, algorithm }),
  computeBatch: (evidenceIds: string[], algorithm: string) => 
    invoke<HashRecord[]>('compute_hashes_batch', { evidenceIds, algorithm }),
  verify: (evidenceId: string, algorithm: string, expectedDigest: string) => 
    invoke<boolean>('verify_hash', { evidenceId, algorithm, expectedDigest }),
  getAlgorithms: () => invoke<string[]>('get_hash_algorithms'),
};

// Signing API
export const signingApi = {
  generateKey: (name: string, algorithm: string, createdBy: string) => 
    invoke<KeyRecord>('generate_key', { name, algorithm, createdBy }),
  importKey: (name: string, algorithm: string, keyData: string, publicKey: string | null, createdBy: string) => 
    invoke<KeyRecord>('import_key', { name, algorithm, keyData, publicKey, createdBy }),
  exportKey: (keyId: string) => invoke<KeyRecord>('export_key', { keyId }),
  listKeys: () => invoke<KeyRecord[]>('list_keys'),
  deleteKey: (keyId: string) => invoke<void>('delete_key', { keyId }),
  signEvidence: (evidenceId: string, keyId: string, algorithm: string, signedBy: string) => 
    invoke<SignatureRecord>('sign_evidence', { evidenceId, keyId, algorithm, signedBy }),
  signManifest: (manifestId: string, keyId: string, algorithm: string, signedBy: string) => 
    invoke<SignatureRecord>('sign_manifest', { manifestId, keyId, algorithm, signedBy }),
  verifySignature: (signatureId: string) => invoke<boolean>('verify_signature', { signatureId }),
  getAlgorithms: () => invoke<string[]>('get_signing_algorithms'),
};

// Manifest API
export const manifestApi = {
  create: (projectId: string, name: string, format: string, createdBy: string) => 
    invoke<Manifest>('create_manifest', { projectId, name, format, createdBy }),
  get: (id: string) => invoke<Manifest | null>('get_manifest', { id }),
  list: (projectId: string) => invoke<Manifest[]>('list_manifests', { projectId }),
  update: (manifest: Manifest) => invoke<void>('update_manifest', { manifest }),
  delete: (id: string) => invoke<void>('delete_manifest', { id }),
  export: (id: string, format: string) => invoke<string>('export_manifest', { id, format }),
  import: (data: string, format: string) => invoke<Manifest>('import_manifest', { data, format }),
  getFormats: () => invoke<string[]>('get_manifest_formats'),
};

// Verification API
export const verificationApi = {
  verifyEvidence: (evidenceId: string) => 
    invoke<ProjectVerificationReport>('verify_evidence', { evidenceId }),
  verifyManifest: (manifestId: string) => 
    invoke<ManifestValidationResult>('verify_manifest', { manifestId }),
  verifyProject: (projectId: string) => 
    invoke<ProjectVerificationReport>('verify_project', { projectId }),
  getReport: (projectId: string) => 
    invoke<ProjectVerificationReport>('get_verification_report', { projectId }),
  listTrustAnchors: () => invoke<string[]>('list_trust_anchors'),
  addTrustAnchor: (keyId: string) => invoke<void>('add_trust_anchor', { keyId }),
  removeTrustAnchor: (keyId: string) => invoke<void>('remove_trust_anchor', { keyId }),
};

// Timeline API — sortMode: Chronological|Creation|Capture|DocumentDate, groupBy defaults to Day
export const timelineApi = {
  get: (projectId: string, sortMode?: TimelineSortMode, groupBy?: TimelineGroupBy) => invoke<Timeline>('get_timeline', { projectId, sortMode: sortMode ?? null, groupBy: groupBy ?? null }),
  getEvents: (projectId: string, start?: string, end?: string, eventTypes?: string[], evidenceIds?: string[], sortMode?: TimelineSortMode, groupBy?: TimelineGroupBy) =>
    invoke<TimelineEvent[]>('get_timeline_events', { projectId, start: start ?? null, end: end ?? null, eventTypes: eventTypes ?? null, evidenceIds: evidenceIds ?? null, sortMode: sortMode ?? null, groupBy: groupBy ?? null }),
  addAnnotation: (projectId: string, timestamp: string, title: string, description?: string, metadata?: Record<string, unknown>) =>
    invoke<TimelineEvent>('add_timeline_annotation', { projectId, timestamp, title, description: description ?? null, metadata: metadata ?? null }),
  removeAnnotation: (eventId: string) => invoke<void>('remove_timeline_annotation', { eventId }),
  merge: (projectIds: string[]) => invoke<Timeline>('merge_timelines', { projectIds }),
  export: (projectId: string, format: string) => invoke<string>('export_timeline', { projectId, format }),
};

// Gaps / Readiness API
export const gapsApi = {
  detect: (projectId: string, temporalThresholdHours?: number) =>
    invoke<GapReport>('detect_gaps', { projectId, temporalThresholdHours: temporalThresholdHours ?? null }),
  getReadiness: (projectId: string, temporalThresholdHours?: number) =>
    invoke<ReadinessAssessment>('get_readiness', { projectId, temporalThresholdHours: temporalThresholdHours ?? null }),
  getReport: (projectId: string) => invoke<GapReport | null>('get_gap_report', { projectId }),
  resolve: (gapId: string, resolvedBy: string, resolution: string) =>
    invoke<boolean>('resolve_gap', { gapId, resolvedBy, resolution }),
  getTypes: () => invoke<string[]>('get_gap_types'),
};

// Redaction API
export const redactionApi = {
  detectPii: (evidenceId: string) => invoke<PIIDetectionResult>('detect_pii', { evidenceId }),
  apply: (evidenceId: string, ruleIds: string[], appliedBy: string) => 
    invoke<RedactionRecord[]>('apply_redaction', { evidenceId, ruleIds, appliedBy }),
  preview: (evidenceId: string) => invoke<string>('preview_redaction', { evidenceId }),
  getRules: () => invoke<RedactionRule[]>('get_redaction_rules'),
  createRule: (rule: RedactionRule) => invoke<RedactionRule>('create_redaction_rule', { rule }),
  updateRule: (rule: RedactionRule) => invoke<RedactionRule>('update_redaction_rule', { rule }),
  deleteRule: (id: string) => invoke<void>('delete_redaction_rule', { id }),
  getLog: (evidenceId: string) => invoke<RedactionRecord[]>('get_redaction_log', { evidenceId }),
  // Privacy Redaction Studio: renders locally on canvas, persists as NEW evidence (original preserved)
  applyImageRedaction: (params: {
    evidenceId: string | null;
    projectId: string;
    fileName: string;
    mimeType: string;
    base64Data: string;
    originalBase64?: string | null;
    rects: ImageRedactionRect[];
    appliedBy: string;
  }) =>
    invoke<ApplyImageRedactionResponse>('apply_image_redaction', {
      evidenceId: params.evidenceId,
      projectId: params.projectId,
      fileName: params.fileName,
      mimeType: params.mimeType,
      base64Data: params.base64Data,
      originalBase64: params.originalBase64 ?? null,
      rects: params.rects,
      appliedBy: params.appliedBy,
    }),
};

// Dossier API
export const dossierApi = {
  create: (projectId: string, name: string, templateId: string, format: string, createdBy: string, outputPath: string, evidenceIds: string[]) => 
    invoke<DossierExport>('create_dossier', { projectId, name, templateId, format, createdBy, outputPath, evidenceIds }),
  get: (id: string) => invoke<DossierExport | null>('get_dossier', { id }),
  list: (projectId: string) => invoke<DossierExport[]>('list_dossiers', { projectId }),
  delete: (id: string) => invoke<void>('delete_dossier', { id }),
  export: (dossierId: string) => invoke<void>('export_dossier', { dossierId }),
  getTemplates: () => invoke<DossierTemplate[]>('get_templates'),
  createTemplate: (template: DossierTemplate) => invoke<DossierTemplate>('create_template', { template }),
  updateTemplate: (template: DossierTemplate) => invoke<DossierTemplate>('update_template', { template }),
  deleteTemplate: (id: string) => invoke<void>('delete_template', { id }),
  // Full package: ProjectHolocron_Dossier.html + ProjectHolocron_Dossier.pdf + manifest.json into outputDir (default app Export/)
  exportPackage: (params: {
    projectId: string;
    dossierName?: string | null;
    outputDir?: string | null;
    sealMode?: string | null;
    sealPassphrase?: string | null;
    createdBy?: string | null;
  }) =>
    invoke<DossierPackageResult>('export_dossier_package', {
      projectId: params.projectId,
      dossierName: params.dossierName ?? null,
      outputDir: params.outputDir ?? null,
      sealMode: params.sealMode ?? null,
      sealPassphrase: params.sealPassphrase ?? null,
      createdBy: params.createdBy ?? null,
    }),
};

// Key API alias (signing keys are managed through signingApi)
export const keyApi = signingApi;

// Seal API
export const sealApi = {
  createSeal: (request: CreateSealRequest) => invoke<CreateSealResponse>('create_seal', { request }),
  verifySeal: (input: SealVerificationInput) => invoke<VerificationResult>('verify_seal', { input }),
  exportSealedDossier: (projectId: string, manifestId: string, outputPath: string, mode: string, passphrase: string | undefined, sealedBy: string) => 
    invoke<string>('export_sealed_dossier', { projectId, manifestId, outputPath, mode, passphrase, sealedBy }),
  verifySealedDossier: (manifestPath: string, evidenceDir: string, passphrase: string | undefined) => 
    invoke<VerificationResult>('verify_sealed_dossier', { manifestPath, evidenceDir, passphrase }),
};

// Project API
export const projectApi = {
  create: (name: string) => invoke<Project>('create_project', { name }),
  get: (id: string) => invoke<Project | null>('get_project', { id }),
  list: () => invoke<Project[]>('list_projects'),
  delete: (id: string) => invoke<void>('delete_project', { id }),
  setActive: (id: string) => invoke<void>('set_active_project', { id }),
  getActive: () => invoke<Project | null>('get_active_project'),
};

// Re-export types
export type { 
  EvidenceItem, EvidenceMetadata, EvidenceCategory, CustodyEntry, CustodyAction,
  HashRecord, HashAlgorithm, HashVerificationResult,
  SignatureRecord, SignatureAlgorithm, SignaturePayloadType, SignatureVerificationResult,
  Manifest, ManifestFormat, ManifestEntry, ManifestValidationResult, EntryValidationResult,
  Timeline, TimelineEvent, TimelineEventType, TimestampSource, TimelineSortMode, TimelineGroupBy, TimelineGroup,
  Gap, GapType, GapSeverity, GapReport, GapSummary, TimeRange, SequenceRange, ReadinessLevel, ReadinessAssessment,
  RedactionRule, RedactionRuleType, RedactionAction, RedactionRecord, RedactionLocation, PIIDetectionResult, PIIDetection,
  ImageRedactionMode, ImageRedactionRect, ApplyImageRedactionResponse,
  DossierExport, DossierFormat, DossierTemplate, DossierSection, DossierSectionType, WatermarkConfig, WatermarkPosition, DossierPackageResult, DossierSealMode,
  Project, ProjectSettings,
  KeyRecord, KeyAlgorithm, KeyType,
  ProjectVerificationReport, VerificationSeverity, VerificationStatus, VerificationIssue,
  SealMode, SealMetadata, SealedDossier, SealedEvidenceRef, VerificationResult, FileVerificationResult, FileVerificationStatus,
  CreateSealRequest, CreateSealResponse, SealVerificationInput, EvidenceFileInput,
} from '../types';