import { webcrypto, randomUUID } from 'node:crypto';
import '@testing-library/jest-dom/vitest';

// jsdom does not implement the Web Crypto API (crypto.subtle); provide Node's implementation for tests.
// Node's webcrypto rejects cross-realm TypedArrays/ArrayBuffers, so wrap each method to convert inputs.
function toNodeBuffer(x: unknown): unknown {
  if (x == null) return x;
  if (typeof x === 'string' || typeof x === 'number' || typeof x === 'boolean') return x;
  // Preserve CryptoKey instances (cross-realm) without converting.
  if (typeof x === 'object' && 'type' in (x as object) && 'extractable' in (x as object) && 'usages' in (x as object) && 'algorithm' in (x as object)) return x;
  // TypedArray / ArrayBuffer view (cross-realm safe check).
  if (typeof x === 'object' && typeof (x as { length?: unknown }).length === 'number' && (x as { buffer?: unknown }).buffer) {
    const buf = (x as { buffer: unknown }).buffer;
    if (buf && (buf instanceof ArrayBuffer || (buf as { constructor?: { name?: string } }).constructor?.name === 'ArrayBuffer')) {
      const view = x as ArrayBufferView;
      return Buffer.from(new Uint8Array(view.buffer, view.byteOffset, view.byteLength));
    }
  }
  if (x instanceof ArrayBuffer || (x as { constructor?: { name?: string } })?.constructor?.name === 'ArrayBuffer') {
    return Buffer.from(x as ArrayBuffer);
  }
  if (Array.isArray(x)) return x.map(toNodeBuffer);
  if (typeof x === 'object') {
    const out: Record<string, unknown> = {};
    for (const k of Object.keys(x as object)) out[k] = toNodeBuffer((x as Record<string, unknown>)[k]);
    return out;
  }
  return x;
}
const wrapSubtle = (subtle: SubtleCrypto): SubtleCrypto => {
  const wrapped = {} as SubtleCrypto;
  for (const key of Object.getOwnPropertyNames(Object.getPrototypeOf(subtle))) {
    const val = (subtle as unknown as Record<string, unknown>)[key];
    if (typeof val === 'function') {
      const fn = val as (this: unknown, ...args: unknown[]) => unknown;
      (wrapped as unknown as Record<string, unknown>)[key] = (...args: unknown[]) => fn.apply(subtle, args.map(toNodeBuffer));
    } else {
      (wrapped as unknown as Record<string, unknown>)[key] = val;
    }
  }
  return wrapped;
};
const nodeCrypto = {
  getRandomValues: webcrypto.getRandomValues.bind(webcrypto),
  randomUUID,
  subtle: wrapSubtle(webcrypto.subtle as unknown as SubtleCrypto),
} as Crypto;
if (typeof globalThis.crypto === 'undefined' || !globalThis.crypto?.subtle) {
  Object.defineProperty(globalThis, 'crypto', { value: nodeCrypto, configurable: true, writable: true });
} else {
  Object.defineProperty(globalThis, 'crypto', { value: nodeCrypto, configurable: true, writable: true });
}
if (typeof window !== 'undefined') {
  Object.defineProperty(window, 'crypto', { value: globalThis.crypto, configurable: true, writable: true });
}

// In-memory localStorage (Node 26 + jsdom leaves it undefined; zustand persist needs it)
if (typeof globalThis.localStorage === 'undefined') {
  const store = new Map<string, string>();
  const storage = {
    getItem: (k: string) => (store.has(k) ? store.get(k)! : null),
    setItem: (k: string, v: string) => { store.set(k, String(v)); },
    removeItem: (k: string) => { store.delete(k); },
    clear: () => store.clear(),
    key: (i: number) => [...store.keys()][i] ?? null,
    get length() { return store.size; },
  };
  Object.defineProperty(globalThis, 'localStorage', { value: storage, configurable: true });
}
if (typeof window !== 'undefined' && typeof window.localStorage === 'undefined') {
  Object.defineProperty(window, 'localStorage', { value: globalThis.localStorage, configurable: true });
}

// jsdom 24 Blob/File lacks arrayBuffer()/text() — polyfill via FileReader for tests.
if (typeof Blob !== 'undefined') {
  const proto = Blob.prototype as unknown as Record<string, unknown>;
  if (typeof proto.arrayBuffer !== 'function') {
    proto.arrayBuffer = function (this: Blob): Promise<ArrayBuffer> {
      return new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(reader.result as ArrayBuffer);
        reader.onerror = () => reject(reader.error);
        reader.readAsArrayBuffer(this);
      });
    };
  }
  if (typeof proto.text !== 'function') {
    proto.text = async function (this: Blob): Promise<string> {
      const buf = await (this as Blob).arrayBuffer();
      return new TextDecoder().decode(buf);
    };
  }
}
