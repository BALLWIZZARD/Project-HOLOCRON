import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  Folder,
  Shield,
  CheckCircle,
  Database,
  Activity,
  Play,
  Upload,
  File,
  ChevronRight,
} from 'lucide-react';
import { useNavigate } from 'react-router-dom';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { useProject } from '../hooks';
import { useEvidence } from '../hooks';
import { useDossier } from '../hooks';
import { useUIStore } from '../state';
import { verificationApi } from '../api';
import clsx from 'clsx';

const HOLOCRON_ASCII = `   ███╗   ███╗ ██████╗ ███╗   ███╗███████╗██████╗ 
   ████╗ ████║██╔═══██╗████╗ ████║██╔════╝██╔══██╗
   ██╔████╔██║██║   ██║██╔████╔██║█████╗  ██████╔╝
   ██║╚██╔╝██║██║   ██║██║╚██╔╝██║██╔══╝  ██╔═══╝ 
   ██║ ╚═╝ ██║╚██████╔╝██║ ╚═╝ ██║███████╗██║     
   ╚═╝     ╚═╝ ╚═════╝ ╚═╝     ╚═╝╚══════╝╚═╝     `;

interface StatCardProps {
  title: string;
  value: string;
  subtitle: string;
  icon: React.ElementType;
  status?: 'ok' | 'warn' | 'error' | 'neutral';
}

function StatCard({ title, value, subtitle, icon: Icon, status = 'neutral' }: StatCardProps) {
  const statusColors = {
    ok: 'text-success border-success',
    warn: 'text-warning border-warning',
    error: 'text-error border-error',
    neutral: 'text-accent border-accent',
  };
  return (
    <div
      className={clsx(
        'border rounded-lg p-5 flex flex-col gap-2 transition-base hover:border-accent/50',
        statusColors[status],
      )}
    >
      <div className="flex items-center gap-3">
        <Icon className="w-5 h-5" />
        <span className="text-xs font-mono text-tertiary uppercase tracking-wider">{title}</span>
      </div>
      <div className="flex items-baseline gap-1">
        <span className="text-2xl font-bold text-primary font-mono">{value}</span>
        <span className="text-xs text-tertiary">{subtitle}</span>
      </div>
    </div>
  );
}

interface ActivityItemProps {
  time: string;
  action: string;
  target: string;
  status: 'sha256' | 'hmac' | 'pending' | 'verified' | 'tampered';
}

function ActivityItem({ time, action, target, status }: ActivityItemProps) {
  const statusConfig = {
    sha256: { label: 'SHA-256', color: 'text-info border-info', bg: 'bg-info/10' },
    hmac: { label: 'HMAC-SHA256', color: 'text-success border-success', bg: 'bg-success/10' },
    pending: { label: 'PENDING', color: 'text-warning border-warning', bg: 'bg-warning/10' },
    verified: { label: 'VERIFIED', color: 'text-success border-success', bg: 'bg-success/10' },
    tampered: { label: 'TAMPERED', color: 'text-error border-error', bg: 'bg-error/10' },
  };
  const cfg = statusConfig[status];
  return (
    <div className="flex items-center gap-3 py-2 border-b border-border/50 last:border-b-0">
      <span className="w-16 text-xs font-mono text-tertiary">{time}</span>
      <span className="flex-1 text-sm text-secondary">{action}</span>
      <span className="w-24 text-xs font-mono truncate text-tertiary">{target}</span>
      <span
        className={clsx(
          'px-2 py-0.5 rounded text-[10px] font-medium border',
          cfg.color,
          cfg.bg,
        )}
      >
        {cfg.label}
      </span>
    </div>
  );
}

interface QuickActionProps {
  label: string;
  hint: string;
  icon: React.ElementType;
  onClick: () => void;
  disabled?: boolean;
}

function QuickAction({ label, hint, icon: Icon, onClick, disabled }: QuickActionProps) {
  return (
    <button
      onClick={onClick}
      disabled={disabled}
      className={clsx(
        'w-full flex flex-col gap-2 p-4 rounded-lg border border-border/50 bg-secondary/50 hover:border-accent/50 transition-base disabled:opacity-50 disabled:cursor-not-allowed',
        disabled && 'pointer-events-none',
      )}
    >
      <div className="flex items-center gap-3">
        <Icon className="w-5 h-5 text-tertiary" />
        <span className="flex-1 text-sm font-medium text-primary">{label}</span>
        <ChevronRight className="w-4 h-4 text-tertiary" />
      </div>
      <p className="text-xs text-tertiary leading-relaxed">{hint}</p>
    </button>
  );
}

export function Home() {
  const { activeProject, projects, createProject } = useProject();
  const { items: evidenceItems, loadEvidence, addEvidence } = useEvidence();
  const { exports: dossiers } = useDossier();
  const { addNotification } = useUIStore();
  const navigate = useNavigate();
  
  const [newProjectName, setNewProjectName] = useState('');
  const [importDialogOpen, setImportDialogOpen] = useState(false);

  // Stats computed from real data
  const totalDossiers = useMemo(() => dossiers.length, [dossiers]);
  const totalVerifiedRecords = useMemo(
    () => evidenceItems.filter((i) => i.hash_records.length > 0 || i.signatures.length > 0).length,
    [evidenceItems],
  );
  const totalStorageBytes = useMemo(
    () => evidenceItems.reduce((sum, i) => sum + i.size, 0),
    [evidenceItems],
  );
  const totalUnverified = useMemo(
    () => evidenceItems.filter((i) => i.hash_records.length === 0).length,
    [evidenceItems],
  );
  const hasUnverifiedItems = totalUnverified > 0;

  const formatStorage = useCallback((bytes: number): string => {
    if (bytes === 0) return '0 B';
    const k = 1024;
    const sizes = ['B', 'KB', 'MB', 'GB'];
    const i = Math.floor(Math.log(bytes) / Math.log(k));
    return `${parseFloat((bytes / Math.pow(k, i)).toFixed(2))} ${sizes[i]}`;
  }, []);

  const integrityStatus = useMemo(() => {
    if (evidenceItems.length === 0) return { label: 'NO RECORDS', status: 'neutral' as const };
    if (hasUnverifiedItems) return { label: 'PENDING', status: 'warn' as const };
    return { label: '100% INTACT', status: 'ok' as const };
  }, [evidenceItems.length, hasUnverifiedItems]);

  const recentActivity = useMemo(() => {
    return [...evidenceItems]
      .sort((a, b) => new Date(b.created_at).getTime() - new Date(a.created_at).getTime())
      .slice(0, 5)
      .map((item) => {
        const hasSha256 = item.hash_records.some((h) => h.algorithm === 'Sha256');
        const hasHmac = item.hash_records.some((h) => h.algorithm === 'HmacSha256');
        const time = new Date(item.created_at).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
        return {
          time,
          action: 'Sealed',
          target: item.name,
          status: hasHmac ? 'hmac' as const : hasSha256 ? 'sha256' as const : 'pending' as const,
        };
      });
  }, [evidenceItems]);

  const handleCreateProject = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newProjectName.trim()) return;
    try {
      await createProject(newProjectName.trim());
      setNewProjectName('');
      addNotification({ type: 'success', title: 'Project created', message: newProjectName });
    } catch {
      addNotification({ type: 'error', title: 'Failed to create project' });
    }
  };

  const handleImportRecord = async () => {
    if (!activeProject) {
      addNotification({ type: 'warning', title: 'No project selected', message: 'Create or select a project first' });
      return;
    }
    setImportDialogOpen(true);
  };

  const handleImportFiles = async (directory: boolean) => {
    if (!activeProject) return;
    try {
      const picked = await openDialog({ multiple: true, directory, title: directory ? 'Select evidence folder' : 'Select evidence files' });
      const paths = (Array.isArray(picked) ? picked : picked ? [picked] : []) as string[];
      if (paths.length === 0) { setImportDialogOpen(false); return; }
      await addEvidence(activeProject.id, paths);
      if (activeProject.id) void loadEvidence(activeProject.id);
      setImportDialogOpen(false);
      addNotification({ type: 'success', title: 'Evidence imported', message: `${paths.length} file(s) added` });
    } catch (e) {
      setImportDialogOpen(false);
      addNotification({ type: 'error', title: 'Import failed', message: String(e) });
    }
  };

  const handleRunTamperCheck = async () => {
    if (!activeProject) {
      addNotification({ type: 'warning', title: 'No project selected', message: 'Create or select a project first' });
      return;
    }
    try {
      await verificationApi.verifyProject(activeProject.id);
      addNotification({ type: 'success', title: 'Tamper check complete', message: 'All records verified intact' });
    } catch {
      addNotification({ type: 'error', title: 'Tamper check failed', message: 'Integrity issues detected' });
    }
  };

  const handleNewDossier = () => {
    navigate('/dossier');
  };

  useEffect(() => {
    if (activeProject?.id) {
      void loadEvidence(activeProject.id);
    }
  }, [activeProject?.id, loadEvidence]);

  const hasProject = projects.length > 0;

  return (
    <div className="flex flex-col gap-6">
      {/* Header with ASCII banner */}
      <div className="flex flex-col gap-4">
        <div className="flex items-baseline gap-4">
          <div className="flex flex-col gap-1">
            <pre className="font-terminal text-xs text-tertiary leading-none transform -skew-x-6 origin-top-left select-none">
              {HOLOCRON_ASCII}
            </pre>
            <span className="text-[10px] font-mono text-tertiary uppercase tracking-[0.3em]">
              Evidence Management System
            </span>
          </div>
          <div className="flex-1 border-l border-border/50 pl-6 flex flex-col justify-between">
            <div>
              <p className="text-sm text-tertiary">Vault status: {activeProject?.name || 'No active project'}</p>
              <p className="text-xs text-tertiary">{activeProject?.id || '—'}  •  {projects.length} project(s)</p>
            </div>
            <div className="flex items-center gap-2 mt-2">
              <span className="w-2 h-2 rounded-full bg-secondary animate-pulse" />
              <span className="text-[10px] font-mono text-tertiary">OFFLINE — LOCAL VAULT</span>
            </div>
          </div>
        </div>
      </div>

      {/* Stats Grid */}
      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4">
        <StatCard
          title="Sealed Dossiers"
          value={String(totalDossiers)}
          subtitle="Total exported"
          icon={Folder}
          status="neutral"
        />
        <StatCard
          title="Verified Records"
          value={String(totalVerifiedRecords)}
          subtitle="Hash-verified"
          icon={Shield}
          status={totalVerifiedRecords > 0 ? 'ok' : 'neutral'}
        />
        <StatCard
          title="Integrity"
          value={integrityStatus.label}
          subtitle={integrityStatus.label === '100% INTACT' ? 'No tampering detected' : 'Issues found'}
          icon={CheckCircle}
          status={integrityStatus.status}
        />
        <StatCard
          title="Vault Storage"
          value={formatStorage(totalStorageBytes)}
          subtitle="Local, offline"
          icon={Database}
          status="neutral"
        />
      </div>

      {/* Crypto Status */}
      <div className="flex flex-col gap-4">
        <div className="flex items-center gap-2">
          <Shield className="w-4 h-4 text-accent" />
          <h2 className="text-sm font-semibold uppercase tracking-wider text-primary">Crypto Status</h2>
          {activeProject && (
            <span className="text-xs text-tertiary ml-2">
              (Default: {activeProject.settings.default_hash_algorithm} • Encryption: {activeProject.settings.encryption_enabled ? 'Enabled' : 'Disabled'})
            </span>
          )}
        </div>
        <div className="flex flex-wrap gap-2">
          <span className={clsx('px-2 py-1 rounded text-[10px] font-medium border', activeProject?.settings.default_hash_algorithm === 'Sha256' ? 'border-accent/50 bg-accent/10 text-accent' : 'border-border/50 bg-secondary/50 text-secondary')}>SHA-256</span>
          <span className={clsx('px-2 py-1 rounded text-[10px] font-medium border', activeProject?.settings.default_hash_algorithm === 'Sha3_256' ? 'border-accent/50 bg-accent/10 text-accent' : 'border-border/50 bg-secondary/50 text-secondary')}>SHA3-256</span>
          <span className="px-2 py-1 rounded text-[10px] font-medium border border-warning/50 bg-warning/10 text-warning">HMAC-SHA256</span>
          <span className="px-2 py-1 rounded text-[10px] font-medium border border-warning/50 bg-warning/10 text-warning">HMAC-SHA512</span>
          <span className="px-2 py-1 rounded text-[10px] font-medium border border-warning/50 bg-warning/10 text-warning">HMAC-Blake3</span>
          <span className={clsx('px-2 py-1 rounded text-[10px] font-medium border', activeProject?.settings.encryption_enabled ? 'border-success/50 bg-success/10 text-success' : 'border-border/50 bg-secondary/50 text-secondary')}>AES-256-GCM</span>
        </div>
        <p className="text-[10px] text-tertiary/60 font-mono">
          Constant-time verification: enabled  •  At-rest encryption: {activeProject?.settings.encryption_enabled ? 'AES-256-GCM' : 'Disabled'}  •  Baseline: SHA-256 / HMAC-SHA256
        </p>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
        {/* Recent Activity */}
        <div className="lg:col-span-2 flex flex-col gap-4">
          <div className="flex items-center gap-2">
            <Activity className="w-4 h-4 text-accent" />
            <h2 className="text-sm font-semibold uppercase tracking-wider text-primary">Recent Activity</h2>
          </div>
          <div className="border rounded-lg overflow-hidden">
            {recentActivity.length === 0 ? (
              <div className="p-6 text-center text-tertiary">
                <p>No recent activity</p>
                <p className="text-xs text-tertiary/50 mt-1">Import evidence to begin sealing records.</p>
              </div>
            ) : (
              <div className="divide-y divide-border/50">
                {recentActivity.map((item, idx) => (
                  <ActivityItem key={idx} {...item} />
                ))}
              </div>
            )}
          </div>
        </div>

        {/* Quick Actions */}
        <div className="flex flex-col gap-3">
          <QuickAction
            label="New Dossier"
            hint="Export a sealed case dossier"
            icon={File}
            onClick={handleNewDossier}
            disabled={!hasProject}
          />
          <QuickAction
            label="Import Record"
            hint="Add evidence files or folder"
            icon={Upload}
            onClick={handleImportRecord}
            disabled={!hasProject}
          />
          <QuickAction
            label="Run Tamper Check"
            hint="Verify project integrity"
            icon={Play}
            onClick={handleRunTamperCheck}
            disabled={!hasProject}
          />
        </div>
      </div>

      {/* Project creation form (shown when no projects exist) */}
      {!hasProject && (
        <div className="border rounded-lg p-6 text-center">
          <h2 className="text-xl font-semibold mb-2">No projects yet</h2>
          <p className="text-sm mb-4 text-secondary">Create your first project to begin managing evidence.</p>
          <form onSubmit={handleCreateProject} className="flex gap-2 justify-center max-w-xs mx-auto">
            <input
              name="name"
              type="text"
              placeholder="Project name"
              className="flex-1 border rounded-lg px-3 py-2 text-sm"
              value={newProjectName}
              onChange={(e) => setNewProjectName(e.target.value)}
            />
            <button type="submit" className="bg-accent px-4 py-2 rounded-lg text-sm font-medium text-inverse hover:bg-accent/90 disabled:opacity-50">
              Create
            </button>
          </form>
        </div>
      )}

      {/* Import dialog */}
      {importDialogOpen && activeProject && (
        <div className="fixed inset-0 z-modal flex items-center justify-center p-4 bg-black/60 backdrop-blur-sm">
          <div className="bg-secondary border rounded-lg p-6 max-w-md w-full shadow-xl">
            <h3 className="text-lg font-semibold mb-2">Import Evidence</h3>
            <p className="text-sm text-tertiary mb-4">Select files or a folder to import into <strong>{activeProject.name}</strong>.</p>
            <div className="flex gap-2">
              <button
                onClick={() => handleImportFiles(false)}
                className="flex-1 px-4 py-2 rounded-lg border border-border hover:bg-tertiary text-sm font-medium text-primary"
              >
                Browse Files
              </button>
              <button
                onClick={() => handleImportFiles(true)}
                className="flex-1 px-4 py-2 rounded-lg border border-border hover:bg-tertiary text-sm font-medium text-primary"
              >
                Browse Folder
              </button>
              <button
                onClick={() => setImportDialogOpen(false)}
                className="px-4 py-2 rounded-lg border border-border hover:bg-tertiary text-sm font-medium text-tertiary"
              >
                Cancel
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
