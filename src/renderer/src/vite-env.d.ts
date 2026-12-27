/// <reference types="vite/client" />

interface ImportMetaEnv {
  readonly VITE_APP_VERSION: string;
  readonly VITE_TAURI_PLATFORM: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}