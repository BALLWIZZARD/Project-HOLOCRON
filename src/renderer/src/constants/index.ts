export const HASH_ALGORITHMS = [
  { id: 'Blake3', label: 'BLAKE3', description: 'Fast, secure, 256-bit', recommended: true },
  { id: 'Sha256', label: 'SHA-256', description: 'Widely compatible, 256-bit', recommended: true },
  { id: 'Sha512', label: 'SHA-512', description: 'High security, 512-bit', recommended: false },
  { id: 'Sha3_256', label: 'SHA3-256', description: 'NIST standard, 256-bit', recommended: false },
] as const;

export const SIGNATURE_ALGORITHMS = [
  { id: 'HmacSha256', label: 'HMAC-SHA256', type: 'symmetric', description: 'Fast symmetric signing' },
  { id: 'HmacSha512', label: 'HMAC-SHA512', type: 'symmetric', description: 'Stronger symmetric signing' },
  { id: 'HmacBlake3', label: 'HMAC-BLAKE3', type: 'symmetric', description: 'Fastest symmetric signing' },
  { id: 'Ed25519', label: 'Ed25519', type: 'asymmetric', description: 'Modern elliptic curve signing' },
  { id: 'RsaPssSha256', label: 'RSA-PSS-SHA256', type: 'asymmetric', description: 'RSA with probabilistic signature scheme' },
] as const;

export const MANIFEST_FORMATS = [
  { id: 'Json', label: 'JSON', extension: 'json', mime: 'application/json' },
  { id: 'JsonLines', label: 'JSON Lines', extension: 'jsonl', mime: 'application/jsonlines' },
  { id: 'Csv', label: 'CSV', extension: 'csv', mime: 'text/csv' },
  { id: 'Xml', label: 'XML', extension: 'xml', mime: 'application/xml' },
] as const;

export const DOSSIER_FORMATS = [
  { id: 'PdfA2b', label: 'PDF/A-2b', extension: 'pdf', description: 'Archival, court-ready format' },
  { id: 'Html', label: 'HTML', extension: 'html', description: 'Self-contained, offline viewable' },
  { id: 'Json', label: 'JSON', extension: 'json', description: 'Machine-readable' },
  { id: 'Zip', label: 'ZIP Package', extension: 'zip', description: 'Evidence + manifest + reports' },
] as const;

export const EVIDENCE_CATEGORIES = [
  'Document',
  'Image',
  'Video',
  'Audio',
  'Archive',
  'DiskImage',
  'Log',
  'Database',
  'SourceCode',
  'Other',
] as const;

export const CUSTODY_ACTIONS = [
  'Created',
  'Collected',
  'Transferred',
  'Analyzed',
  'Stored',
  'Accessed',
  'Redacted',
  'Exported',
  'Destroyed',
] as const;

export const REDACTION_ACTIONS = [
  'Pixelate',
  'Replace',
  'Remove',
  'Mask',
  'Blur',
] as const;

export const REDACTION_RULE_TYPES = [
  'Regex',
  'NER',
  'Metadata',
  'Custom',
] as const;

export const GAP_TYPES = [
  'Temporal',
  'Sequence',
  'HashChain',
  'Custody',
  'Metadata',
  'Redundancy',
] as const;

export const GAP_SEVERITIES = [
  'Critical',
  'High',
  'Medium',
  'Low',
  'Informational',
] as const;

export const TIMELINE_EVENT_TYPES = [
  'FileCreated',
  'FileModified',
  'FileAccessed',
  'EvidenceCollected',
  'EvidenceHashed',
  'EvidenceSigned',
  'EvidenceRedacted',
  'ManifestCreated',
  'CustodyTransfer',
  'AnalysisPerformed',
  'ExportGenerated',
  'Custom',
] as const;

export const TIMESTAMP_SOURCES = [
  'FilesystemCreated',
  'FilesystemModified',
  'FilesystemAccessed',
  'ExifDateTimeOriginal',
  'ExifDateTimeDigitized',
  'DocumentCreated',
  'DocumentModified',
  'ManifestEntry',
  'CustodyEntry',
  'UserAnnotated',
  'HashComputed',
  'Signed',
] as const;

export const KEY_ALGORITHMS = [
  { id: 'HmacSha256', label: 'HMAC-SHA256', type: 'symmetric' },
  { id: 'HmacSha512', label: 'HMAC-SHA512', type: 'symmetric' },
  { id: 'HmacBlake3', label: 'HMAC-BLAKE3', type: 'symmetric' },
  { id: 'Ed25519', label: 'Ed25519', type: 'asymmetric' },
  { id: 'Rsa2048', label: 'RSA-2048', type: 'asymmetric' },
  { id: 'Rsa4096', label: 'RSA-4096', type: 'asymmetric' },
] as const;

export const DEFAULT_REDACTION_RULES = [
  {
    id: 'email',
    name: 'Email Addresses',
    pattern: '\\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\\.[A-Z|a-z]{2,}\\b',
    action: 'Replace',
    replacement: '[EMAIL REDACTED]',
  },
  {
    id: 'phone_us',
    name: 'US Phone Numbers',
    pattern: '(\\+?1[-.\\s]?)?\\(?([0-9]{3})\\)?[-.\\s]?([0-9]{3})[-.\\s]?([0-9]{4})',
    action: 'Replace',
    replacement: '[PHONE REDACTED]',
  },
  {
    id: 'ssn',
    name: 'Social Security Numbers',
    pattern: '\\b\\d{3}-\\d{2}-\\d{4}\\b',
    action: 'Replace',
    replacement: '[SSN REDACTED]',
  },
  {
    id: 'credit_card',
    name: 'Credit Card Numbers',
    pattern: '\\b\\d{4}[-\\s]?\\d{4}[-\\s]?\\d{4}[-\\s]?\\d{4}\\b',
    action: 'Replace',
    replacement: '[CARD REDACTED]',
  },
  {
    id: 'ipv4',
    name: 'IPv4 Addresses',
    pattern: '\\b(?:\\d{1,3}\\.){3}\\d{1,3}\\b',
    action: 'Replace',
    replacement: '[IP REDACTED]',
  },
] as const;

export const APP_CONFIG = {
  name: 'Project Holocron',
  version: '1.0.0',
  description: 'Offline-first evidence verification and dossier generation',
  author: 'Project Holocron Team',
  repository: 'https://github.com/project-holocron/project-holocron',
  license: 'MIT OR Apache-2.0',
} as const;

export const STORAGE_KEYS = {
  theme: 'project-holocron-theme',
  sidebarCollapsed: 'project-holocron-sidebar-collapsed',
  sidebarWidth: 'project-holocron-sidebar-width',
  activeWorkspace: 'project-holocron-active-workspace',
  recentProjects: 'project-holocron-recent-projects',
} as const;

export const HOTKEYS = {
  toggleSidebar: 'ctrl+b',
  newProject: 'ctrl+n',
  importEvidence: 'ctrl+i',
  verify: 'ctrl+v',
  createDossier: 'ctrl+d',
  settings: 'ctrl+,',
  search: 'ctrl+f',
  toggleTheme: 'ctrl+shift+d',
} as const;