import { 
  Key, 
  Palette, 
  Bell, 
  FolderTree,
  Trash2,
  CheckCircle,
  XCircle,
  AlertTriangle,
  Info,
  Plus,
  Moon,
  Sun,
  Terminal,
  Copy,
  X,
  RefreshCw
} from 'lucide-react';
import { useEffect, useState } from 'react';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { useProject, useKeys } from '../hooks';
import { useUIStore, type Notification } from '../state';
import type { Project } from '../types/project';
import type { KeyRecord } from '../types/key';
import clsx from 'clsx';
import { PageHeader } from '../components/common/PageHeader';
import { Modal } from '../components/common/Modal';
import { ClockOfClocks } from '../components/screensaver';

export function SettingsPage() {
  const { projects, activeProject, createProject, deleteProject, switchProject } = useProject();
  const { keys, loadKeys, generateKey, removeKey } = useKeys();
  const { theme, setTheme, sidebarCollapsed, setSidebarCollapsed, notifications, removeNotification, addNotification } = useUIStore();
  const [activeTab, setActiveTab] = useState<'general' | 'projects' | 'keys' | 'appearance' | 'notifications'>('general');
  const [newProjectName, setNewProjectName] = useState('');
  const [newKeyName, setNewKeyName] = useState('');
  const [newKeyAlgorithm, setNewKeyAlgorithm] = useState('HmacSha256');
  const [projectToDelete, setProjectToDelete] = useState<any>(null);
  const [deletingProject, setDeletingProject] = useState(false);
  const [screensaverPreview, setScreensaverPreview] = useState(false);
  const [update, setUpdate] = useState<Update | null>(null);
  const {
    updateAvailable,
    updateVersion,
    updateNotes,
    updateProgress,
    checkingForUpdate,
    setUpdateAvailable,
    setUpdateProgress,
    setCheckingForUpdate,
    dismissUpdate,
  } = useUIStore();

  useEffect(() => {
    void loadKeys();
  }, [loadKeys]);

  const handleConfirmDeleteProject = async () => {
    if (!projectToDelete) return;
    setDeletingProject(true);
    try {
      await deleteProject(projectToDelete.id);
      addNotification({ type: 'success', title: 'Project deleted', message: projectToDelete.name });
      setProjectToDelete(null);
    } catch (e) {
      addNotification({ type: 'error', title: 'Failed to delete project', message: e instanceof Error ? e.message : String(e) });
    } finally {
      setDeletingProject(false);
    }
  };

  const handleCreateProject = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newProjectName.trim()) return;
    try {
      await createProject(newProjectName.trim());
      setNewProjectName('');
    } catch {
      // Error handled in hook
    }
  };

  const handleGenerateKey = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newKeyName.trim()) return;
    try {
      await generateKey(newKeyName.trim(), newKeyAlgorithm, 'user');
      setNewKeyName('');
    } catch {
      // Error handled in hook
    }
  };

  const handleCheckForUpdates = async () => {
    setCheckingForUpdate(true);
    setUpdate(null);
    try {
      const result = await check();
      if (result) {
        setUpdate(result);
        setUpdateAvailable(true, result.version, result.body ?? undefined, undefined);
        addNotification({
          type: 'info',
          title: 'Update available',
          message: `Version ${result.version} is ready to download.`,
        });
      } else {
        addNotification({
          type: 'info',
          title: 'Up to date',
          message: 'You are running the latest version.',
        });
      }
    } catch {
      addNotification({
        type: 'error',
        title: 'Update check failed',
        message: 'Could not check for updates. Please try again later.',
      });
    } finally {
      setCheckingForUpdate(false);
    }
  };

  const handleDownloadUpdate = async () => {
    if (!update) return;
    setUpdateProgress(0);
    try {
      await update.download();
      addNotification({
        type: 'success',
        title: 'Update downloaded',
        message: 'The update will be applied on next restart.',
      });
      setUpdate(null);
      setUpdateAvailable(false);
      setUpdateProgress(100);
    } catch {
      addNotification({
        type: 'error',
        title: 'Download failed',
        message: 'Could not download the update. Please try again later.',
      });
    } finally {
      setUpdateProgress(null);
    }
  };

  function UpdateBanner() {
    if (!updateAvailable || !updateVersion) return null;
    return (
      <div className="bg-warning/10 border border-warning/20 text-warning rounded-lg p-4 mb-6 flex items-start gap-3">
        <AlertTriangle className="w-5 h-5 flex-shrink-0 mt-0.5" />
        <div className="flex-1 min-w-0">
          <h3 className="font-semibold text-warning">Update Available</h3>
          <p className="text-sm text-text-secondary mt-1">
            Version {updateVersion} is ready to install. {updateNotes || ''}
          </p>
        </div>
        <div className="flex items-end gap-2">
          {updateProgress !== null && (
            <div className="w-40 h-2 bg-bg-secondary rounded-full overflow-hidden">
              <div className="h-full bg-warning" style={{ width: `${updateProgress}%` }} />
            </div>
          )}
          <button
            className="btn btn-primary btn-sm"
            onClick={() => dismissUpdate()}
          >
            Dismiss
          </button>
        </div>
      </div>
    );
  }

  const tabs = [
    { id: 'general', label: 'General', icon: Info },
    { id: 'projects', label: 'Projects', icon: FolderTree },
    { id: 'keys', label: 'Keys', icon: Key },
    { id: 'appearance', label: 'Appearance', icon: Palette },
    { id: 'notifications', label: 'Notifications', icon: Bell },
  ];

  return (
    <div className="workspace">
      <div className="workspace-header">
        <PageHeader index="06" kicker="System" title="Settings" />
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-4 gap-4">
        {/* Sidebar Navigation */}
        <div className="lg:col-span-1 workspace-panel">
          <nav className="workspace-panel-body p-0" role="navigation" aria-label="Settings categories">
            <ul className="space-y-1 p-2">
              {tabs.map(tab => (
                <li key={tab.id}>
                  <button
                    className={clsx(
                      'w-full flex items-center gap-3 px-3 py-2 rounded-lg text-left transition-colors',
                      { 
                        'bg-accent-muted text-accent-primary': activeTab === tab.id,
                        'hover:bg-bg-hover text-text-primary': activeTab !== tab.id,
                      }
                    )}
                    onClick={() => setActiveTab(tab.id as any)}
                    role="tab"
                    aria-selected={activeTab === tab.id}
                  >
                    <tab.icon className="w-5 h-5 flex-shrink-0" />
                    <span>{tab.label}</span>
                  </button>
                </li>
              ))}
            </ul>
          </nav>
        </div>

        {/* Content Panels */}
        <div className="lg:col-span-3 workspace-panel flex-1">
          <div className="workspace-panel-body overflow-y-auto flex-1 p-6">
            {activeTab === 'general' && <UpdateBanner />}
            {activeTab === 'general' && <GeneralSettings updateAvailable={updateAvailable} updateVersion={updateVersion} updateProgress={updateProgress} checkingForUpdate={checkingForUpdate} onCheckForUpdates={handleCheckForUpdates} onDownloadUpdate={handleDownloadUpdate} />}
            {activeTab === 'projects' && <ProjectsSettings projects={projects} activeProject={activeProject} newProjectName={newProjectName} setNewProjectName={setNewProjectName} onCreateProject={handleCreateProject} onSwitchProject={switchProject} onDeleteProject={(project: any) => setProjectToDelete(project)} />}
            {activeTab === 'keys' && <KeysSettings keys={keys} newKeyName={newKeyName} setNewKeyName={setNewKeyName} newKeyAlgorithm={newKeyAlgorithm} setNewKeyAlgorithm={setNewKeyAlgorithm} onGenerateKey={handleGenerateKey} onRemoveKey={removeKey} />}
            {activeTab === 'appearance' && <AppearanceSettings theme={theme} setTheme={setTheme} sidebarCollapsed={sidebarCollapsed} setSidebarCollapsed={setSidebarCollapsed} onPreviewScreensaver={() => setScreensaverPreview(true)} />}
            {activeTab === 'notifications' && <NotificationsSettings notifications={notifications} onRemove={removeNotification} />}
          </div>
        </div>
      </div>

      {screensaverPreview && (
        <div className="fixed inset-0 z-50 bg-[#0E0E10] flex items-center justify-center cursor-pointer" onClick={() => setScreensaverPreview(false)}>
          <ClockOfClocks isActive={true} onExit={() => setScreensaverPreview(false)} handColor="#F4F1EA" morph={false} />
        </div>
      )}

      {projectToDelete && (
        <Modal
          isOpen
          onClose={() => { if (!deletingProject) setProjectToDelete(null); }}
          title="Delete project"
          size="sm"
        >
          <p className="text-text-secondary">
            Delete project <strong className="text-text-primary">“{projectToDelete.name}”</strong>?
          </p>
          <p className="text-sm text-text-tertiary mt-2">
            This permanently removes the project from local storage. This cannot be undone.
          </p>
          <div className="modal-footer">
            <button
              className="btn btn-secondary"
              disabled={deletingProject}
              onClick={() => setProjectToDelete(null)}
            >
              Cancel
            </button>
            <button
              className="btn btn-danger"
              disabled={deletingProject}
              onClick={handleConfirmDeleteProject}
            >
              {deletingProject ? 'Deleting…' : 'Delete Project'}
            </button>
          </div>
        </Modal>
      )}
    </div>
  );
}

function GeneralSettings({ updateAvailable, updateVersion, updateProgress, checkingForUpdate, onCheckForUpdates, onDownloadUpdate }: { updateAvailable: boolean; updateVersion: string | null; updateProgress: number | null; checkingForUpdate: boolean; onCheckForUpdates: () => void; onDownloadUpdate: () => void }) {
  return (
    <div className="space-y-6 max-w-2xl">
      <div>
        <h2 className="text-xl font-semibold mb-4">General</h2>
        <div className="card">
          <div className="card-body space-y-4">
            <SettingRow
              label="Auto-hash on import"
              description="Automatically compute hashes when adding new evidence"
            >
              <input type="checkbox" className="checkbox" defaultChecked />
            </SettingRow>
            <SettingRow
              label="Auto-timestamp"
              description="Automatically add timestamps to chain of custody"
            >
              <input type="checkbox" className="checkbox" defaultChecked />
            </SettingRow>
            <SettingRow
              label="Default hash algorithm"
              description="Algorithm used for automatic hashing"
            >
              <select className="input select w-auto">
                <option>Blake3</option>
                <option>Sha256</option>
                <option>Sha512</option>
                <option>Sha3-256</option>
              </select>
            </SettingRow>
            <SettingRow
              label="Default signature algorithm"
              description="Algorithm used for signing evidence"
            >
              <select className="input select w-auto">
                <option>HmacSha256</option>
                <option>HmacSha512</option>
                <option>HmacBlake3</option>
                <option>Ed25519</option>
              </select>
            </SettingRow>
            <div className="flex items-center gap-2">
              <button
                className="btn btn-primary"
                disabled={checkingForUpdate}
                onClick={onCheckForUpdates}
              >
                {checkingForUpdate ? (
                  <RefreshCw className="w-4 h-4 animate-spin" />
                ) : (
                  <RefreshCw className="w-4 h-4" />
                )}
                <span>Check for Updates</span>
              </button>
              {updateAvailable && updateVersion && (
                <button
                  className="btn btn-secondary"
                  disabled={updateProgress !== null}
                  onClick={onDownloadUpdate}
                >
                  {updateProgress !== null ? `Downloading (${updateProgress}%)` : `Download v${updateVersion}`}
                </button>
              )}
            </div>
          </div>
        </div>
      </div>

      <div>
        <h2 className="text-xl font-semibold mb-4">Storage</h2>
        <div className="card">
          <div className="card-body space-y-4">
            <SettingRow
              label="Evidence storage location"
              description="Where evidence files are stored"
            >
              <code className="text-sm font-mono text-text-secondary">%APPDATA%/ProjectHolocron/evidence</code>
            </SettingRow>
            <SettingRow
              label="Database location"
              description="SQLite database file location"
            >
              <code className="text-sm font-mono text-text-secondary">%APPDATA%/ProjectHolocron/project_holocron.db</code>
            </SettingRow>
            <SettingRow
              label="Storage used"
              description="Total disk space used by evidence"
            >
              <span className="text-text-secondary">Calculating...</span>
            </SettingRow>
          </div>
        </div>
      </div>
    </div>
  );
}

function ProjectsSettings({ projects, activeProject, newProjectName, setNewProjectName, onCreateProject, onSwitchProject, onDeleteProject }: any) {
  return (
    <div className="space-y-6 max-w-2xl">
      <div className="flex items-center justify-between">
        <h2 className="text-xl font-semibold">Projects</h2>
        <button className="btn btn-primary" onClick={() => document.getElementById('new-project-name')?.focus()}>
          <Plus className="w-4 h-4" />
          <span>New Project</span>
        </button>
      </div>

      <div className="card">
        <div className="card-body">
          <form onSubmit={onCreateProject} className="flex items-center gap-2">
            <input
              id="new-project-name"
              type="text"
              className="input flex-1"
              value={newProjectName}
              onChange={(e) => setNewProjectName(e.target.value)}
              placeholder="Project name"
            />
            <button type="submit" className="btn btn-primary">Create</button>
          </form>
        </div>
      </div>

      <div className="card">
        <div className="card-body p-0">
          {projects.length === 0 ? (
            <div className="empty-state p-8">
              <FolderTree className="empty-state-icon" />
              <h3 className="empty-state-title">No projects</h3>
              <p className="empty-state-description">Create a project to start organizing evidence.</p>
            </div>
          ) : (
            <div className="divide-y divide-border-primary">
              {projects.map((project: Project) => (
                <div key={project.id} className="p-4 flex items-center justify-between">
                  <div className="flex items-center gap-3">
                    <div className="w-10 h-10 rounded-lg bg-accent-muted flex items-center justify-center">
                      <FolderTree className="w-5 h-5 text-accent-primary" />
                    </div>
                    <div>
                      <p className="font-medium">{project.name}</p>
                      <p className="text-sm text-text-tertiary">
                        Created {new Date(project.created_at).toLocaleDateString()} • {project.settings.retention_days ? `${project.settings.retention_days} days retention` : 'No retention'}
                      </p>
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    {activeProject?.id !== project.id && (
                      <button className="btn btn-secondary btn-sm" onClick={() => onSwitchProject(project.id)}>
                        Switch
                      </button>
                    )}
                    {activeProject?.id === project.id && (
                      <span className="badge badge-success">Active</span>
                    )}
                    <button
                      className="btn btn-ghost btn-icon btn-sm text-error"
                      onClick={() => onDeleteProject(project)}
                      aria-label={`Delete project ${project.name}`}
                      title={`Delete project ${project.name}`}
                    >
                      <Trash2 className="w-4 h-4" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function KeysSettings({ keys, newKeyName, setNewKeyName, newKeyAlgorithm, setNewKeyAlgorithm, onGenerateKey, onRemoveKey }: any) {
  return (
    <div className="space-y-6 max-w-2xl">
      <div className="flex items-center justify-between">
        <h2 className="text-xl font-semibold">Signing Keys</h2>
        <button className="btn btn-primary" onClick={() => document.getElementById('new-key-name')?.focus()}>
          <Plus className="w-4 h-4" />
          <span>Generate Key</span>
        </button>
      </div>

      <div className="card">
        <div className="card-body">
          <form onSubmit={onGenerateKey} className="space-y-4">
            <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
              <div className="input-wrapper">
                <label className="input-label">Key Name</label>
                <input
                  id="new-key-name"
                  type="text"
                  className="input"
                  value={newKeyName}
                  onChange={(e) => setNewKeyName(e.target.value)}
                  placeholder="e.g., Case Signing Key"
                />
              </div>
              <div className="input-wrapper">
                <label className="input-label">Algorithm</label>
                <select className="input select" value={newKeyAlgorithm} onChange={(e) => setNewKeyAlgorithm(e.target.value)}>
                  <option value="HmacSha256">HMAC-SHA256</option>
                  <option value="HmacSha512">HMAC-SHA512</option>
                  <option value="HmacBlake3">HMAC-BLAKE3</option>
                  <option value="Ed25519">Ed25519</option>
                  <option value="Rsa2048">RSA-2048</option>
                  <option value="Rsa4096">RSA-4096</option>
                </select>
              </div>
              <div className="flex items-end">
                <button type="submit" className="btn btn-primary w-full">Generate Key</button>
              </div>
            </div>
          </form>
        </div>
      </div>

      <div className="card">
        <div className="card-body p-0">
          {keys.length === 0 ? (
            <div className="empty-state p-8">
              <Key className="empty-state-icon" />
              <h3 className="empty-state-title">No keys generated</h3>
              <p className="empty-state-description">Generate a key above to sign evidence.</p>
            </div>
          ) : (
            <div className="divide-y divide-border-primary">
              {keys.map((key: KeyRecord) => (
                <div key={key.id} className="p-4 flex items-center justify-between">
                  <div className="flex items-center gap-3">
                    <div className="w-10 h-10 rounded-lg bg-accent-muted flex items-center justify-center">
                      <Key className="w-5 h-5 text-accent-primary" />
                    </div>
                    <div>
                      <p className="font-medium">{key.name}</p>
                      <p className="text-sm text-text-tertiary flex items-center gap-2">
                        <span className="badge badge-neutral">{key.algorithm}</span>
                        <span>{key.active ? 'Active' : 'Inactive'}</span>
                        {key.public_key && <span className="badge badge-info">Asymmetric</span>}
                      </p>
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    {key.public_key && (
                      <button className="btn btn-ghost btn-icon btn-sm" title="Copy public key">
                        <Copy className="w-4 h-4" />
                      </button>
                    )}
                    <button className="btn btn-ghost btn-icon btn-sm text-error" onClick={() => onRemoveKey(key.id)}>
                      <Trash2 className="w-4 h-4" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function AppearanceSettings({ theme, setTheme, sidebarCollapsed, setSidebarCollapsed, onPreviewScreensaver }: any) {
  return (
    <div className="space-y-6 max-w-2xl">
      <div>
        <h2 className="text-xl font-semibold mb-4">Theme</h2>
        <div className="card">
          <div className="card-body">
            <div className="grid grid-cols-2 lg:grid-cols-3 gap-4">
              <button
                className={clsx('p-6 rounded-lg border-2 transition-colors', { 'border-accent-primary bg-accent-muted': theme === 'dark', 'border-border-primary': theme !== 'dark' })}
                onClick={() => setTheme('dark')}
              >
                <div className="w-12 h-12 rounded-lg bg-bg-primary border border-border-primary flex items-center justify-center mx-auto mb-3">
                  <Moon className="w-6 h-6 text-text-primary" />
                </div>
                <h3 className="font-semibold text-center">Dark</h3>
                <p className="text-sm text-text-secondary text-center mt-1">Easy on the eyes</p>
              </button>
              <button
                className={clsx('p-6 rounded-lg border-2 transition-colors', { 'border-accent-primary bg-accent-muted': theme === 'light', 'border-border-primary': theme !== 'light' })}
                onClick={() => setTheme('light')}
              >
                <div className="w-12 h-12 rounded-lg bg-white border border-border-primary flex items-center justify-center mx-auto mb-3">
                  <Sun className="w-6 h-6 text-text-primary" />
                </div>
                <h3 className="font-semibold text-center">Light</h3>
                <p className="text-sm text-text-secondary text-center mt-1">Bright and clean</p>
              </button>
              <button
                className={clsx('p-6 rounded-lg border-2 transition-colors', { 'border-accent-primary bg-accent-muted': theme === 'ascii', 'border-border-primary': theme !== 'ascii' })}
                onClick={() => setTheme('ascii')}
              >
                <div className="w-12 h-12 rounded-lg bg-[#E7EAF3] border border-border-primary flex items-center justify-center mx-auto mb-3">
                  <Terminal className="w-6 h-6 text-text-primary" />
                </div>
                <h3 className="font-semibold text-center">Ascii Art</h3>
                <p className="text-sm text-text-secondary text-center mt-1">Retro-computing terminal</p>
              </button>
            </div>
          </div>
        </div>
      </div>

      <div>
        <h2 className="text-xl font-semibold mb-4">Sidebar</h2>
        <div className="card">
          <div className="card-body">
            <SettingRow
              label="Collapse sidebar by default"
              description="Start with sidebar collapsed on launch"
            >
              <input type="checkbox" className="checkbox" checked={sidebarCollapsed} onChange={(e) => setSidebarCollapsed(e.target.checked)} />
            </SettingRow>
            <SettingRow
              label="Sidebar width"
              description="Width of expanded sidebar in pixels"
            >
              <input type="number" className="input w-24" defaultValue={280} min={200} max={400} />
            </SettingRow>
          </div>
        </div>
      </div>

      <div>
        <h2 className="text-xl font-semibold mb-4">Screensaver</h2>
        <div className="card">
          <div className="card-body">
            <SettingRow
              label="Clock of Clocks"
              description="Idle screensaver: analog clock hands form digital HH:MM:SS digits"
            >
              <button
                type="button"
                onClick={onPreviewScreensaver}
                className="btn btn-primary"
              >
                Preview Screensaver
              </button>
              <p className="text-xs text-text-secondary mt-2">
                Auto-launches after 2 minutes of idle. Move mouse or press any key to exit.
              </p>
            </SettingRow>
          </div>
        </div>
      </div>

      <div>
        <h2 className="text-xl font-semibold mb-4">Accessibility</h2>
        <div className="card">
          <div className="card-body">
            <SettingRow
              label="Reduce motion"
              description="Disable animations (follows system preference)"
            >
              <input type="checkbox" className="checkbox" />
            </SettingRow>
            <SettingRow
              label="High contrast"
              description="Increase contrast for better visibility (follows system preference)"
            >
              <input type="checkbox" className="checkbox" />
            </SettingRow>
          </div>
        </div>
      </div>
    </div>
  );
}

function NotificationsSettings({ notifications, onRemove }: any) {
  return (
    <div className="space-y-6 max-w-2xl">
      <div className="flex items-center justify-between">
        <h2 className="text-xl font-semibold">Notifications</h2>
        <span className="badge badge-primary">{notifications.length}</span>
      </div>

      <div className="card">
        <div className="card-body p-0">
          {notifications.length === 0 ? (
            <div className="empty-state p-8">
              <Bell className="empty-state-icon" />
              <h3 className="empty-state-title">No notifications</h3>
              <p className="empty-state-description">Notifications will appear here.</p>
            </div>
          ) : (
            <div className="divide-y divide-border-primary">
              {notifications.map((notification: Notification) => (
                <div key={notification.id} className="p-4 flex items-start gap-3">
                  <div className={clsx('w-8 h-8 rounded-lg flex items-center justify-center flex-shrink-0', {
                    'bg-success/20 text-success': notification.type === 'success',
                    'bg-error/20 text-error': notification.type === 'error',
                    'bg-warning/20 text-warning': notification.type === 'warning',
                    'bg-info/20 text-info': notification.type === 'info',
                  })}>
                    {notification.type === 'success' && <CheckCircle className="w-5 h-5" />}
                    {notification.type === 'error' && <XCircle className="w-5 h-5" />}
                    {notification.type === 'warning' && <AlertTriangle className="w-5 h-5" />}
                    {notification.type === 'info' && <Info className="w-5 h-5" />}
                  </div>
                  <div className="flex-1 min-w-0">
                    <p className="font-medium">{notification.title}</p>
                    {notification.message && <p className="text-sm text-text-secondary mt-1">{notification.message}</p>}
                  </div>
                  <button className="btn btn-ghost btn-icon btn-sm" onClick={() => onRemove(notification.id)}>
                    <X className="w-4 h-4" />
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

function SettingRow({ label, description, children }: any) {
  return (
    <div className="flex items-center justify-between">
      <div>
        <p className="font-medium">{label}</p>
        {description && <p className="text-sm text-text-secondary">{description}</p>}
      </div>
      <div>{children}</div>
    </div>
  );
}
