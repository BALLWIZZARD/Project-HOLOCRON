import { Github, Shield, Database, Zap } from 'lucide-react';

export function Footer() {
  return (
    <footer className="layout-footer" role="contentinfo">
      <div className="flex items-center gap-4 text-text-tertiary">
        <span>Project Holocron v1.0.0</span>
        <span className="hidden lg:inline">•</span>
        <span className="hidden lg:inline">Preserving Evidence. Protecting Truth.</span>
        <span className="hidden sm:inline">•</span>
        <span className="flex items-center gap-1">
          <Database className="w-4 h-4" />
          Offline-first
        </span>
        <span className="hidden sm:inline">•</span>
        <span className="flex items-center gap-1">
          <Shield className="w-4 h-4" />
          Privacy-first
        </span>
        <span className="hidden sm:inline">•</span>
        <span className="flex items-center gap-1">
          <Zap className="w-4 h-4" />
          Tauri v2
        </span>
      </div>
      <div className="flex items-center gap-4">
        <a href="https://github.com/project-holocron/project-holocron" target="_blank" rel="noopener noreferrer" className="text-text-tertiary hover:text-accent-primary transition-colors">
          <Github className="w-5 h-5" />
          <span className="sr-only">GitHub</span>
        </a>
        <span className="text-xs">MIT License</span>
      </div>
    </footer>
  );
}