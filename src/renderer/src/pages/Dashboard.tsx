import { 
  FolderTree, 
  Shield, 
  FileText, 
  FileCheck, 
  Plus,
  Search,
  Filter,
  Upload,
  Trash2,
  Eye,
  Image,
  Video,
  Music,
  Archive,
  File,
  AlertTriangle,
} from 'lucide-react';
import { useRef, useState } from 'react';
import { useEvidence, useProject } from '../hooks';
import { useUIStore } from '../state';
import { open as openDialog } from '@tauri-apps/plugin-dialog';
import { Modal } from '../components/common/Modal';
import { AsciiDisplay } from '../components/common/AsciiDisplay';
import holocronLogoBlack from '../assets/holocron-logo-black.png';
import clsx from 'clsx';

export function Dashboard() {
  const { activeProject, createProject } = useProject();
  const { items, loading, error, addEvidence, removeEvidence, computeHash, loadEvidence, selectedIds, toggleSelect } = useEvidence();
  const { theme, addNotification } = useUIStore();
  const [showAddProject, setShowAddProject] = useState(false);
  const [newProjectName, setNewProjectName] = useState('');
  const [showImport, setShowImport] = useState(false);
  const [searchQuery, setSearchQuery] = useState('');
  const [statusFilter, setStatusFilter] = useState<'all' | 'hashed' | 'signed' | 'redacted'>('all');
  const searchInputRef = useRef<HTMLInputElement>(null);
  const filterSelectRef = useRef<HTMLSelectElement>(null);

  const filteredItems = items.filter(item => {
    const matchesStatus = statusFilter === 'all'
      || (statusFilter === 'hashed' && item.hash_records.length > 0)
      || (statusFilter === 'signed' && item.signatures.length > 0)
      || (statusFilter === 'redacted' && item.redactions.length > 0);
    return matchesStatus && (
      item.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
      item.tags.some(tag => tag.toLowerCase().includes(searchQuery.toLowerCase()))
    );
  });

  const handleCreateProject = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newProjectName.trim()) return;
    try {
      await createProject(newProjectName.trim());
      setNewProjectName('');
      setShowAddProject(false);
      addNotification({ type: 'success', title: 'Project created', message: newProjectName });
    } catch {
      addNotification({ type: 'error', title: 'Failed to create project' });
    }
  };

  const handleImportFiles = async (directory: boolean) => {
    if (!activeProject) {
      addNotification({ type: 'warning', title: 'No project selected', message: 'Please create or select a project first' });
      return;
    }
    try {
      const picked = await openDialog({ multiple: true, directory, title: directory ? 'Select evidence folder' : 'Select evidence files' });
      const paths = (Array.isArray(picked) ? picked : picked ? [picked] : []) as string[];
      if (paths.length === 0) { setShowImport(false); return; }
      const added = await addEvidence(activeProject.id, paths);
      await loadEvidence(activeProject.id);
      setShowImport(false);
      addNotification({ type: 'success', title: 'Evidence imported', message: `${added.length} file(s) added to ${activeProject.name}` });
    } catch (e) {
      addNotification({ type: 'error', title: 'Import failed', message: String(e) });
    }
  };

  const handleImport = async () => {
    await handleImportFiles(false);
  };

  const stats = {
    total: items.length,
    hashed: items.filter(i => i.hash_records.length > 0).length,
    signed: items.filter(i => i.signatures.length > 0).length,
    redacted: items.filter(i => i.redactions.length > 0).length,
  };

  return (
    <div className="workspace">
      <div className="workspace-header">
        <div className="flex items-start gap-5 flex-1 min-w-0">
          <h1 className="sr-only">Dashboard</h1>
          <img className="dashboard-logo" src={holocronLogoBlack} alt="Project Holocron logo" width={76} height={76} draggable={false} />
          <div className="min-w-0">
            <p className="display-hero" aria-hidden="true">
              {theme === 'ascii' ? (
                <>
                  <AsciiDisplay text="PROJECT" height={64} />
                  <AsciiDisplay text="HOLOCRON" height={64} />
                </>
              ) : (
                <>
                  <span className="display-outline">Project</span>
                  <br />
                  Holocron
                </>
              )}
            </p>
            <p className="bracket-line mt-3">[ Offline Evidence Verification System ]</p>
            {activeProject && (
              <span className="badge badge-primary mt-3">{activeProject.name}</span>
            )}
          </div>
        </div>
        <div className="workspace-actions">
          <button className="btn btn-ghost btn-icon" aria-label="Search" onClick={() => { searchInputRef.current?.focus(); searchInputRef.current?.select(); }}>
            <Search className="w-5 h-5" />
          </button>
          <button className="btn btn-ghost btn-icon" aria-label="Filter" onClick={() => filterSelectRef.current?.focus()}>
            <Filter className="w-5 h-5" />
          </button>
          {activeProject && (
            <>
              <button className="btn btn-secondary" onClick={() => setShowImport(true)}>
                <Upload className="w-4 h-4" />
                <span>Import</span>
              </button>
              <button className="btn btn-primary" onClick={() => setShowAddProject(true)}>
                <Plus className="w-4 h-4" />
                <span>New Project</span>
              </button>
            </>
          )}
        </div>
      </div>

      {/* Stats Cards */}
      <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-4">
        <StatCard title="Total Evidence" value={stats.total} icon={<FolderTree className="w-6 h-6" />} />
        <StatCard title="Hashed" value={stats.hashed} icon={<Shield className="w-6 h-6" />} color="success" />
        <StatCard title="Signed" value={stats.signed} icon={<FileCheck className="w-6 h-6" />} color="info" />
        <StatCard title="Redacted" value={stats.redacted} icon={<FileText className="w-6 h-6" />} color="warning" />
      </div>

      {/* Evidence List */}
      <div className="workspace-panel flex-1">
        <div className="workspace-panel-header">
          <h2 className="font-semibold">Evidence</h2>
          <div className="flex items-center gap-2">
            <input
              ref={searchInputRef}
              type="text"
              placeholder="Search evidence..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="input w-64"
            />
            <select
              ref={filterSelectRef}
              className="input select w-auto"
              value={statusFilter}
              onChange={(e) => setStatusFilter(e.target.value as 'all' | 'hashed' | 'signed' | 'redacted')}
              aria-label="Filter by status"
            >
              <option value="all">All evidence</option>
              <option value="hashed">Hashed only</option>
              <option value="signed">Signed only</option>
              <option value="redacted">Redacted only</option>
            </select>
          </div>
        </div>
        <div className="workspace-panel-body overflow-y-auto">
          {loading ? (
            <div className="flex items-center justify-center h-64">
              <div className="loading-spinner w-8 h-8 border-3" />
            </div>
          ) : error ? (
            <div className="empty-state">
              <AlertTriangle className="empty-state-icon" />
              <h3 className="empty-state-title">Error loading evidence</h3>
              <p className="empty-state-description">{error}</p>
            </div>
          ) : filteredItems.length === 0 ? (
            <div className="empty-state flex-1">
              <FolderTree className="empty-state-icon" />
              <h3 className="empty-state-title">No evidence yet</h3>
              <p className="empty-state-description">
                Drag and drop files or click Import to add evidence to your project.
              </p>
              <button className="btn btn-primary" onClick={() => setShowImport(true)}>
                <Upload className="w-4 h-4" />
                <span>Import Evidence</span>
              </button>
            </div>
          ) : (
            <div className="evidence-list flex-1 overflow-y-auto">
              {filteredItems.map((item, index) => (
                <EvidenceItemCard
                  key={item.id}
                  item={item}
                  index={index}
                  selected={selectedIds.includes(item.id)}
                  onSelect={(selected) => selected ? toggleSelect(item.id) : toggleSelect(item.id)}
                  onComputeHash={() => computeHash(item.id, 'Blake3')}
                  onRemove={() => removeEvidence(item.id)}
                  onPreview={() => {}}
                />
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Modals */}
      {showAddProject && (
        <Modal isOpen onClose={() => setShowAddProject(false)} title="Create New Project">
          <form onSubmit={handleCreateProject}>
            <div className="input-wrapper">
              <label className="input-label">Project Name</label>
              <input
                type="text"
                className="input"
                value={newProjectName}
                onChange={(e) => setNewProjectName(e.target.value)}
                placeholder="Enter project name"
                autoFocus
              />
            </div>
            <div className="modal-footer">
              <button type="button" className="btn btn-secondary" onClick={() => setShowAddProject(false)}>Cancel</button>
              <button type="submit" className="btn btn-primary">Create Project</button>
            </div>
          </form>
        </Modal>
      )}

      {showImport && (
        <Modal isOpen onClose={() => setShowImport(false)} title="Import Evidence">
          <div className="space-y-4">
            <p className="text-text-secondary">Select files or folders to import as evidence.</p>
            <button className="btn btn-primary w-full" onClick={handleImport}>
              <Upload className="w-4 h-4" />
              <span>Browse Files</span>
            </button>
            <button className="btn btn-secondary w-full" onClick={() => handleImportFiles(true)}>
              <FolderTree className="w-4 h-4" />
              <span>Browse Folder</span>
            </button>
          </div>
        </Modal>
      )}
    </div>
  );
}

function StatCard({ title, value, icon, color = 'primary' }: { title: string; value: number; icon: React.ReactNode; color?: string }) {
  const colors = {
    primary: 'text-accent-primary',
    success: 'text-success',
    warning: 'text-warning',
    info: 'text-info',
  };
  return (
    <div className="card">
      <div className="card-body">
        <div className="flex items-center justify-between">
          <div>
            <p className="text-sm text-text-secondary">{title}</p>
            <p className="text-3xl font-bold text-text-primary mt-1">{value}</p>
          </div>
          <div className={clsx('w-12 h-12 rounded-lg flex items-center justify-center', `bg-${color}-muted`, colors[color as keyof typeof colors])}>
            {icon}
          </div>
        </div>
      </div>
    </div>
  );
}

function EvidenceItemCard({ 
  item, 
  index,
  selected, 
  onSelect, 
  onComputeHash, 
  onRemove, 
  onPreview 
}: { 
  item: any; 
  index: number;
  selected: boolean; 
  onSelect: (selected: boolean) => void; 
  onComputeHash: () => void;
  onRemove: () => void;
  onPreview: () => void;
}) {
  const getCategoryIcon = (category: string) => {
    switch (category) {
      case 'Document': return <FileText className="w-5 h-5" />;
      case 'Image': return <Image className="w-5 h-5" />;
      case 'Video': return <Video className="w-5 h-5" />;
      case 'Audio': return <Music className="w-5 h-5" />;
      case 'Archive': return <Archive className="w-5 h-5" />;
      default: return <File className="w-5 h-5" />;
    }
  };

  const formatSize = (bytes: number) => {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
    if (bytes < 1024 * 1024 * 1024) return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
    return `${(bytes / 1024 / 1024 / 1024).toFixed(1)} GB`;
  };

  return (
    <div className={clsx('evidence-item', { selected })}>
      <input
        type="checkbox"
        className="checkbox"
        checked={selected}
        onChange={(e) => onSelect(e.target.checked)}
        aria-label="Select evidence"
      />
      <div className="evidence-icon" style={{ background: 'var(--color-accent-muted)', color: 'var(--color-accent-primary)' }}>
        {getCategoryIcon(item.category)}
      </div>
      <div className="evidence-info">
        <span className="evidence-record-label">EVIDENCE RECORD {String(index + 1).padStart(3, '0')}</span>
        <div className="evidence-name" title={item.name}>{item.name}</div>
        <div className="evidence-meta">
          <span>{item.category}</span>
          <span>•</span>
          <span>{formatSize(item.size)}</span>
          <span>•</span>
          <span>{new Date(item.created_at).toLocaleDateString()}</span>
          {item.hash_records.length > 0 && (
            <>
              <span>•</span>
              <span className="text-success flex items-center gap-1">
                <Shield className="w-3 h-3" />
                {item.hash_records.length} hash
              </span>
            </>
          )}
          {item.signatures.length > 0 && (
            <>
              <span>•</span>
              <span className="text-info flex items-center gap-1">
                <FileCheck className="w-3 h-3" />
                {item.signatures.length} sig
              </span>
            </>
          )}
        </div>
      </div>
      <div className="evidence-actions">
        <button className="btn btn-ghost btn-icon" onClick={onPreview} aria-label="Preview">
          <Eye className="w-4 h-4" />
        </button>
        <button className="btn btn-ghost btn-icon" onClick={onComputeHash} aria-label="Compute hash">
          <Shield className="w-4 h-4" />
        </button>
        <button className="btn btn-ghost btn-icon" onClick={onRemove} aria-label="Remove">
          <Trash2 className="w-4 h-4" />
        </button>
      </div>
    </div>
  );
}
