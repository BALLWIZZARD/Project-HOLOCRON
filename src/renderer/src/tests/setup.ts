import '@testing-library/jest-dom/vitest';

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
