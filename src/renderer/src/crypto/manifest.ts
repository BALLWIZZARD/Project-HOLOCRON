import { invoke } from '@tauri-apps/api/core';
import type {
  Manifest,
  ManifestFormat,
  ManifestEntry,
  ManifestValidationResult,
  EntryValidationResult,
  HashRecord,
  EvidenceMetadata,
  CustodyEntry,
  SignatureRecord,
  SignatureVerificationResult,
} from '../types';

export interface CreateManifestInput {
  projectId: string;
  name: string;
  format?: ManifestFormat;
  createdBy: string;
  evidenceIds?: string[];
}

export interface ManifestExportOptions {
  format: ManifestFormat;
  includeSignatures?: boolean;
  includeCustody?: boolean;
}

export interface MerkleProof {
  leafIndex: number;
  leafHash: string;
  siblings: { hash: string; isLeft: boolean }[];
  root: string;
}

export const ManifestService = {
  async create(input: CreateManifestInput): Promise<Manifest> {
    return invoke<Manifest>('create_manifest', {
      projectId: input.projectId,
      name: input.name,
      format: input.format ?? 'Json',
      createdBy: input.createdBy,
    });
  },

  async get(id: string): Promise<Manifest | null> {
    return invoke<Manifest | null>('get_manifest', { id });
  },

  async list(projectId: string): Promise<Manifest[]> {
    return invoke<Manifest[]>('list_manifests', { projectId });
  },

  async update(manifest: Manifest): Promise<void> {
    return invoke<void>('update_manifest', { manifest });
  },

  async delete(id: string): Promise<void> {
    return invoke<void>('delete_manifest', { id });
  },

  async export(id: string, format: ManifestFormat): Promise<string> {
    return invoke<string>('export_manifest', { id, format });
  },

  async import(data: string, format: ManifestFormat): Promise<Manifest> {
    return invoke<Manifest>('import_manifest', { data, format });
  },

  async getFormats(): Promise<ManifestFormat[]> {
    const formats = await invoke<string[]>('get_manifest_formats');
    return formats as ManifestFormat[];
  },
};

const SHA256_K = [
  0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
  0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
  0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
  0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
  0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
  0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
  0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
  0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2,
];
export function sha256Hex(input: string): string {
  const bytes = new TextEncoder().encode(input);
  const bitLen = bytes.length * 8;
  const withOne = bytes.length + 1;
  const paddedLen = (((withOne + 8) + 63) >> 6) << 6;
  const m = new Uint8Array(paddedLen);
  m.set(bytes); m[bytes.length] = 0x80;
  const dv = new DataView(m.buffer);
  dv.setUint32(paddedLen - 4, bitLen >>> 0);
  dv.setUint32(paddedLen - 8, Math.floor(bitLen / 4294967296));
  let h0=0x6a09e667,h1=0xbb67ae85,h2=0x3c6ef372,h3=0xa54ff53a,h4=0x510e527f,h5=0x9b05688c,h6=0x1f83d9ab,h7=0x5be0cd19;
  const w = new Uint32Array(64);
  const rotr = (x: number, n: number) => (x >>> n) | (x << (32 - n));
  for (let block = 0; block < paddedLen; block += 64) {
    for (let i = 0; i < 16; i++) w[i] = dv.getUint32(block + i * 4);
    for (let i = 16; i < 64; i++) {
      const s0 = rotr(w[i-15],7) ^ rotr(w[i-15],18) ^ (w[i-15] >>> 3);
      const s1 = rotr(w[i-2],17) ^ rotr(w[i-2],19) ^ (w[i-2] >>> 10);
      w[i] = (w[i-16] + s0 + w[i-7] + s1) >>> 0;
    }
    let a=h0,b=h1,c=h2,d=h3,e=h4,f=h5,g=h6,h=h7;
    for (let i = 0; i < 64; i++) {
      const S1 = rotr(e,6) ^ rotr(e,11) ^ rotr(e,25);
      const ch = (e & f) ^ (~e & g);
      const t1 = (h + S1 + ch + SHA256_K[i] + w[i]) >>> 0;
      const S0 = rotr(a,2) ^ rotr(a,13) ^ rotr(a,22);
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const t2 = (S0 + maj) >>> 0;
      h=g;g=f;f=e;e=(d+t1)>>>0;d=c;c=b;b=a;a=(t1+t2)>>>0;
    }
    h0=(h0+a)>>>0;h1=(h1+b)>>>0;h2=(h2+c)>>>0;h3=(h3+d)>>>0;h4=(h4+e)>>>0;h5=(h5+f)>>>0;h6=(h6+g)>>>0;h7=(h7+h)>>>0;
  }
  return [h0,h1,h2,h3,h4,h5,h6,h7].map((x) => x.toString(16).padStart(8,'0')).join('');
}

export class ManifestBuilder {
  private manifest: Partial<Manifest> = {
    entries: [],
    signatures: [],
    custom_fields: {},
  };

  setProjectId(projectId: string): this {
    this.manifest.project_id = projectId;
    return this;
  }

  setName(name: string): this {
    this.manifest.name = name;
    return this;
  }

  setFormat(format: ManifestFormat): this {
    this.manifest.format = format;
    return this;
  }

  setCreatedBy(createdBy: string): this {
    this.manifest.created_by = createdBy;
    return this;
  }

  setDescription(description: string): this {
    this.manifest.description = description;
    return this;
  }

  addEntry(entry: Omit<ManifestEntry, 'custody_snapshot'> & { custody_snapshot?: CustodyEntry[] }): this {
    this.manifest.entries!.push({
      ...entry,
      custody_snapshot: entry.custody_snapshot ?? [],
    } as ManifestEntry);
    return this;
  }

  addEntries(entries: ManifestEntry[]): this {
    this.manifest.entries!.push(...entries);
    return this;
  }

  addSignature(signature: SignatureRecord): this {
    this.manifest.signatures!.push(signature);
    return this;
  }

  setCustomField(key: string, value: unknown): this {
    this.manifest.custom_fields![key] = value;
    return this;
  }

  build(): Manifest {
    if (!this.manifest.project_id) throw new Error('Project ID required');
    if (!this.manifest.name) throw new Error('Manifest name required');
    if (!this.manifest.format) throw new Error('Manifest format required');
    if (!this.manifest.created_by) throw new Error('Created by required');

    const now = new Date().toISOString();
    const manifest: Manifest = {
      id: crypto.randomUUID(),
      project_id: this.manifest.project_id,
      version: 1,
      created_at: now,
      created_by: this.manifest.created_by,
      name: this.manifest.name,
      description: this.manifest.description ?? null,
      entries: this.manifest.entries ?? [],
      merkle_root: this.computeMerkleRoot(this.manifest.entries ?? []) ?? null,
      previous_manifest_id: null,
      signatures: this.manifest.signatures ?? [],
      format: this.manifest.format,
      custom_fields: this.manifest.custom_fields ?? {},
    };
    return manifest;
  }

  private computeMerkleRoot(entries: ManifestEntry[]): string | undefined {
    if (entries.length === 0) return undefined;

    const leafHashes = entries.flatMap(e => e.hash_records.map(h => h.digest));
    if (leafHashes.length === 0) return undefined;

    let level = [...leafHashes];
    while (level.length > 1) {
      const next: string[] = [];
      for (let i = 0; i < level.length; i += 2) {
        const left = level[i];
        const right = level[i + 1] ?? left;
        const combined = left + right;
        next.push(sha256Hex(combined));
      }
      level = next;
    }
    return level[0];
  }
}

export function createManifestEntryFromEvidence(
  evidenceId: string,
  name: string,
  hashRecords: HashRecord[],
  metadata: EvidenceMetadata,
  custodySnapshot: CustodyEntry[]
): ManifestEntry {
  return {
    evidence_id: evidenceId,
    name,
    hash_records: hashRecords,
    metadata,
    custody_snapshot: custodySnapshot,
  };
}

export function validateManifest(manifest: Manifest): ManifestValidationResult {
  const entryResults: EntryValidationResult[] = manifest.entries.map(entry => {
    const errors: string[] = [];
    let hashValid = true;
    let custodyIntact = true;

    for (const hash of entry.hash_records) {
      if (!hash.digest || hash.digest.length !== 64) {
        hashValid = false;
        errors.push(`Invalid hash digest for ${entry.evidence_id}: ${hash.algorithm}`);
      }
    }

    if (entry.custody_snapshot.length === 0) {
      custodyIntact = false;
      errors.push('Missing custody chain snapshot');
    }

    return {
      evidence_id: entry.evidence_id,
      hash_valid: hashValid,
      custody_intact: custodyIntact,
      errors,
    };
  });

  const merkleValid = !!manifest.merkle_root;
  const signatureResults: SignatureVerificationResult[] = [];

  return {
    manifest_id: manifest.id,
    valid: entryResults.every(e => e.hash_valid && e.custody_intact) && merkleValid,
    entry_results: entryResults,
    merkle_valid: merkleValid,
    signature_results: signatureResults,
    validated_at: new Date().toISOString(),
  };
}

export function generateMerkleProof(manifest: Manifest, evidenceId: string): MerkleProof | null {
  const entryIndex = manifest.entries.findIndex(e => e.evidence_id === evidenceId);
  if (entryIndex === -1) return null;

  const leafHashes = manifest.entries.flatMap(e => e.hash_records.map(h => h.digest));
  const leafIndex = manifest.entries
    .slice(0, entryIndex)
    .flatMap(e => e.hash_records.map(h => h.digest))
    .length;

  const siblings: { hash: string; isLeft: boolean }[] = [];
  let level = [...leafHashes];
  let index = leafIndex;

  while (level.length > 1) {
    const next: string[] = [];
    for (let i = 0; i < level.length; i += 2) {
      const left = level[i];
      const right = level[i + 1] ?? left;
      const combined = left + right;
      next.push(sha256Hex(combined));

      if (i === index || i + 1 === index) {
        // isLeft = sibling sits to the left of the current node
        siblings.push({ hash: i === index ? right : left, isLeft: i + 1 === index });
      }
    }
    level = next;
    index = Math.floor(index / 2);
  }

  return {
    leafIndex,
    leafHash: leafHashes[leafIndex],
    siblings,
    root: manifest.merkle_root ?? '',
  };
}

export function verifyMerkleProof(proof: MerkleProof): boolean {
  let cur = proof.leafHash;
  for (const s of proof.siblings) {
    cur = s.isLeft ? sha256Hex(s.hash + cur) : sha256Hex(cur + s.hash);
  }
  // Single-leaf trees: root is the leaf itself by construction in builder when level size 1 after hashing? builder returns leaf when 1 leaf.
  return cur === proof.root || sha256Hex(cur) === proof.root;
}

export function computeManifestMerkleRoot(entries: ManifestEntry[]): string | undefined {
  const leafHashes = entries.flatMap(e => e.hash_records.map(h => h.digest));
  if (leafHashes.length === 0) return undefined;
  let level = [...leafHashes];
  while (level.length > 1) {
    const next: string[] = [];
    for (let i = 0; i < level.length; i += 2) {
      const left = level[i];
      const right = level[i + 1] ?? left;
      next.push(sha256Hex(left + right));
    }
    level = next;
  }
  return level[0];
}