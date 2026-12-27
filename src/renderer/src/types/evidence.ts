import type { HashRecord } from './hash';
import type { SignatureRecord } from './signature';
import type { RedactionRecord } from './redaction';
export type { RedactionRecord };

export interface EvidenceItem {
  id: string;
  project_id: string;
  name: string;
  original_path: string;
  stored_path: string;
  mime_type: string;
  size: number;
  created_at: string;
  modified_at: string;
  accessed_at: string;
  metadata: EvidenceMetadata;
  tags: string[];
  category: EvidenceCategory;
  hash_records: HashRecord[];
  signatures: SignatureRecord[];
  chain_of_custody: CustodyEntry[];
  redactions: RedactionRecord[];
}

export interface EvidenceMetadata {
  filesystem: FilesystemMetadata | null;
  exif: Record<string, unknown> | null;
  document: DocumentMetadata | null;
  custom: Record<string, unknown>;
}

export interface FilesystemMetadata {
  permissions: string;
  owner: string;
  inode: number | null;
}

export interface DocumentMetadata {
  author: string | null;
  title: string | null;
  subject: string | null;
  keywords: string[] | null;
  creator_tool: string | null;
  created_date: string | null;
  modified_date: string | null;
  page_count: number | null;
}

export enum EvidenceCategory {
  Document = 'Document',
  Image = 'Image',
  Video = 'Video',
  Audio = 'Audio',
  Archive = 'Archive',
  DiskImage = 'DiskImage',
  Log = 'Log',
  Database = 'Database',
  SourceCode = 'SourceCode',
  Other = 'Other',
}

export interface CustodyEntry {
  id: string;
  timestamp: string;
  actor: string;
  action: CustodyAction;
  location: string | null;
  notes: string | null;
  signature: string | null;
}

export enum CustodyAction {
  Created = 'Created',
  Collected = 'Collected',
  Transferred = 'Transferred',
  Analyzed = 'Analyzed',
  Stored = 'Stored',
  Accessed = 'Accessed',
  Redacted = 'Redacted',
  Exported = 'Exported',
  Destroyed = 'Destroyed',
}

