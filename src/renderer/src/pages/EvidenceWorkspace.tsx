import { useState, useCallback, useEffect } from 'react';
import { useEvidence, useProject } from '../hooks';
import { useUIStore } from '../state';
import { invoke } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';
import {
  FileText,
  Image,
  Video,
  Music,
  Archive,
  File,
  Shield,
  Hash,
  Trash2,
  Loader2,
  CheckCircle,
  AlertTriangle,
  Info,
  Tag,
  Calendar,
  ChevronDown,
  ChevronUp,
  Copy,
  MessageSquare,
  Upload,
  X,
  LayoutGrid,
  List,
} from 'lucide-react';
import { formatBytes, formatDateTime } from '../utils';
import clsx from 'clsx';
import { PageHeader } from '../components/common/PageHeader';

export function EvidenceWorkspace() {
  const {
    items,
    loading,
    error,
    loadEvidence,
    addEvidence,
    removeEvidence,
    computeHash,
    selectedIds,
    toggleSelect,
    clearSelection,
  } = useEvidence();
  const { activeProject } = useProject();
  const { addNotification } = useUIStore();
  const [importProgress, setImportProgress] = useState<Record<string, number>>({});
  const [selectedEvidence, setSelectedEvidence] = useState<typeof items[0] | null>(null);
  const [viewMode, setViewMode] = useState<'grid' | 'list'>('grid');
  const [sortBy, setSortBy] = useState<'name' | 'date' | 'size' | 'category'>('date');
  const [sortDesc, setSortDesc] = useState(true);
  const [filterCategory, setFilterCategory] = useState<string>('all');
  const [searchQuery, setSearchQuery] = useState('');

  useEffect(() => {
    if (activeProject) {
      loadEvidence(activeProject.id);
    }
  }, [activeProject, loadEvidence]);

  const handleImportFiles = async () => {
    if (!activeProject) {
      addNotification({ type: 'warning', title: 'No project selected', message: 'Please create or select a project first' });
      return;
    }

    try {
      const files = await open({
        multiple: true,
        filters: [
          { name: 'Images', extensions: ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'tiff'] },
          { name: 'Documents', extensions: ['pdf', 'doc', 'docx', 'txt', 'md', 'rtf'] },
          { name: 'All Files', extensions: ['*'] },
        ],
      });

      if (files && files.length > 0) {
        const filePaths = Array.isArray(files) ? files : [files];
        setImportProgress({});
        filePaths.forEach(f => setImportProgress(prev => ({ ...prev, [f]: 0 })));

        const added = await addEvidence(activeProject.id, filePaths);
        addNotification({
          type: 'success',
          title: 'Files imported',
          message: `${added.length} file(s) added to evidence`,
        });
        setImportProgress({});
      }
    } catch (err) {
      addNotification({ type: 'error', title: 'Import failed', message: err instanceof Error ? err.message : 'Unknown error' });
      setImportProgress({});
    }
  };

  const handleImportFromBase64 = async (files: File[]) => {
    if (!activeProject) return;

    try {
      for (const file of files) {
        setImportProgress(prev => ({ ...prev, [file.name]: 0 }));
        const base64 = await fileToBase64(file);
        
        // Simulate progress
        for (let i = 0; i <= 100; i += 25) {
          setImportProgress(prev => ({ ...prev, [file.name]: i }));
          await new Promise(r => setTimeout(r, 50));
        }

        await invoke('add_evidence_from_base64', {
          projectId: activeProject.id,
          fileName: file.name,
          mimeType: file.type || 'application/octet-stream',
          base64Data: base64,
        });
      }
      
      addNotification({
        type: 'success',
        title: 'Files imported',
        message: `${files.length} file(s) added from drag & drop`,
      });
      setImportProgress({});
      loadEvidence(activeProject.id);
    } catch (err) {
      addNotification({ type: 'error', title: 'Import failed', message: err instanceof Error ? err.message : 'Unknown error' });
      setImportProgress({});
    }
  };

  const handleDragOver = useCallback((e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
  }, []);

  const handleDrop = useCallback((e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    if (e.dataTransfer.files && e.dataTransfer.files.length > 0) {
      handleImportFromBase64(Array.from(e.dataTransfer.files));
    }
  }, []);

  const handleComputeHash = async (evidenceId: string, algorithm: string) => {
    try {
      await computeHash(evidenceId, algorithm);
      addNotification({ type: 'success', title: 'Hash computed', message: `${algorithm} hash generated` });
    } catch (err) {
      addNotification({ type: 'error', title: 'Hash failed', message: err instanceof Error ? err.message : 'Unknown error' });
    }
  };

  const handleRemove = async (id: string) => {
    if (window.confirm('Are you sure you want to remove this evidence?')) {
      try {
        await removeEvidence(id);
        addNotification({ type: 'success', title: 'Evidence removed' });
      } catch (err) {
        addNotification({ type: 'error', title: 'Remove failed', message: err instanceof Error ? err.message : 'Unknown error' });
      }
    }
  };

  const handleViewMetadata = (evidence: typeof items[0]) => {
    setSelectedEvidence(evidence);
  };

  const handleAddNote = async (evidenceId: string, note: string) => {
    try {
      await invoke('add_evidence_note', { evidenceId, note });
      addNotification({ type: 'success', title: 'Note added' });
      if (activeProject) loadEvidence(activeProject.id);
    } catch (err) {
      addNotification({ type: 'error', title: 'Failed to add note', message: err instanceof Error ? err.message : 'Unknown error' });
    }
  };

  const filteredItems = items
    .filter(item => {
      if (filterCategory !== 'all' && item.category !== filterCategory) return false;
      if (searchQuery && !item.name.toLowerCase().includes(searchQuery.toLowerCase()) &&
          !item.tags.some(t => t.toLowerCase().includes(searchQuery.toLowerCase()))) return false;
      return true;
    })
    .sort((a, b) => {
      let cmp = 0;
      switch (sortBy) {
        case 'name': cmp = a.name.localeCompare(b.name); break;
        case 'date': cmp = new Date(a.created_at).getTime() - new Date(b.created_at).getTime(); break;
        case 'size': cmp = a.size - b.size; break;
        case 'category': cmp = a.category.localeCompare(b.category); break;
      }
      return sortDesc ? -cmp : cmp;
    });

  const categories = ['all', ...new Set(items.map(i => i.category))];

  return (
    <div className="workspace" onDragOver={handleDragOver} onDrop={handleDrop}>
      <div className="workspace-header">
        <div className="flex-1 min-w-0">
          <PageHeader index="01" kicker="Evidence Workspace" title={<>Your Evidence.<br />Structured.</>} />
          {activeProject && (
            <span className="badge badge-primary mt-3">{activeProject.name}</span>
          )}
        </div>
        <div className="workspace-actions flex items-center gap-2 flex-wrap">
          <div className="flex items-center gap-2 p-2 bg-bg-tertiary rounded-lg border border-border-primary">
            <input
              type="text"
              placeholder="Search evidence..."
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              className="input w-64 bg-bg-secondary border-border-primary"
            />
            <select
              value={filterCategory}
              onChange={(e) => setFilterCategory(e.target.value)}
              className="input select w-auto bg-bg-secondary border-border-primary"
            >
              {categories.map(cat => (
                <option key={cat} value={cat}>{cat === 'all' ? 'All Categories' : cat}</option>
              ))}
            </select>
          </div>
          <div className="flex items-center gap-1 border-l border-border-primary pl-4">
            <button
              className={clsx('btn btn-icon btn-sm', viewMode === 'grid' && 'btn-primary')}
              onClick={() => setViewMode('grid')}
              aria-label="Grid view"
            >
              <LayoutGrid className="w-4 h-4" />
            </button>
            <button
              className={clsx('btn btn-icon btn-sm', viewMode === 'list' && 'btn-primary')}
              onClick={() => setViewMode('list')}
              aria-label="List view"
            >
              <List className="w-4 h-4" />
            </button>
          </div>
          <select
            value={sortBy}
            onChange={(e) => setSortBy(e.target.value as typeof sortBy)}
            className="input select w-auto bg-bg-secondary border-border-primary"
          >
            <option value="date">Sort by Date</option>
            <option value="name">Sort by Name</option>
            <option value="size">Sort by Size</option>
            <option value="category">Sort by Category</option>
          </select>
          <button
            className="btn btn-icon btn-sm bg-bg-secondary border-border-primary"
            onClick={() => setSortDesc(!sortDesc)}
            aria-label={sortDesc ? 'Ascending' : 'Descending'}
          >
            {sortDesc ? <ChevronDown className="w-4 h-4" /> : <ChevronUp className="w-4 h-4" />}
          </button>
          <button className="btn btn-primary" onClick={handleImportFiles}>
            <Upload className="w-4 h-4" />
            <span>Import Files</span>
          </button>
          {selectedIds.length > 0 && (
            <button className="btn btn-secondary" onClick={clearSelection}>
              <X className="w-4 h-4" />
              <span>Clear Selection ({selectedIds.length})</span>
            </button>
          )}
        </div>
      </div>

      {Object.keys(importProgress).length > 0 && (
        <div className="p-4 bg-accent-muted/50 border border-accent-primary/50 rounded-lg">
          <div className="text-sm font-medium text-accent-primary mb-2">Importing files...</div>
          <div className="space-y-2">
            {Object.entries(importProgress).map(([file, progress]) => (
              <div key={file} className="flex items-center gap-3">
                <span className="text-sm text-text-secondary truncate flex-1">{file}</span>
                <div className="flex-1 h-2 bg-bg-tertiary rounded-full overflow-hidden">
                  <div
                    className="h-full bg-accent-primary rounded-full transition-all duration-300"
                    style={{ width: `${progress}%` }}
                  />
                </div>
                <span className="text-xs text-text-tertiary w-10 text-right">{progress}%</span>
              </div>
            ))}
          </div>
        </div>
      )}

      <div className="workspace-panel flex-1">
        <div className="workspace-panel-body overflow-y-auto flex-1 p-0">
          {loading ? (
            <div className="flex items-center justify-center h-64">
              <Loader2 className="w-8 h-8 animate-spin text-accent-primary" />
            </div>
          ) : error ? (
            <div className="empty-state flex-1">
              <AlertTriangle className="empty-state-icon" />
              <h3 className="empty-state-title">Error loading evidence</h3>
              <p className="empty-state-description">{error}</p>
            </div>
          ) : filteredItems.length === 0 ? (
            <div className="empty-state flex-1" onDragOver={handleDragOver} onDrop={handleDrop}>
              <Upload className="empty-state-icon" />
              <h3 className="empty-state-title">No evidence yet</h3>
              <p className="empty-state-description">
                Drag and drop files here or click "Import Files" to add evidence.
                <br />
                Supports: Images, PDFs, Documents, Videos, Audio, Archives
              </p>
              <button className="btn btn-primary mt-4" onClick={handleImportFiles}>
                <Upload className="w-4 h-4" />
                <span>Import Files</span>
              </button>
            </div>
          ) : (
            <div className={clsx('p-4', viewMode === 'grid' ? 'grid gap-4' : 'space-y-2')} style={viewMode === 'grid' ? { gridTemplateColumns: 'repeat(auto-fill, minmax(320px, 1fr))' } : undefined}>
              {filteredItems.map((item, index) => (
                <EvidenceCard
                  key={item.id}
                  item={item}
                  index={index}
                  selected={selectedIds.includes(item.id)}
                  onSelect={toggleSelect}
                  onComputeHash={handleComputeHash}
                  onRemove={handleRemove}
                  onViewMetadata={handleViewMetadata}
                  onAddNote={handleAddNote}
                  importProgress={importProgress[item.id] || 0}
                />
              ))}
            </div>
          )}
        </div>
      </div>

      {selectedEvidence && (
        <EvidenceMetadataModal
          evidence={selectedEvidence}
          onClose={() => setSelectedEvidence(null)}
          onAddNote={handleAddNote}
        />
      )}
    </div>
  );
}

function fileToBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.readAsDataURL(file);
    reader.onload = () => resolve(reader.result as string);
    reader.onerror = reject;
  });
}

function EvidenceCard({
  item,
  index,
  selected,
  onSelect,
  onComputeHash,
  onRemove,
  onViewMetadata,
  onAddNote,
  importProgress,
}: {
  item: any;
  index: number;
  selected: boolean;
  onSelect: (id: string) => void;
  onComputeHash: (id: string, algorithm: string) => void;
  onRemove: (id: string) => void;
  onViewMetadata: (item: any) => void;
  onAddNote: (id: string, note: string) => void;
  importProgress: number;
}) {
  const [showActions, setShowActions] = useState(false);
  const [showHashMenu, setShowHashMenu] = useState(false);
  const [noteText, setNoteText] = useState('');
  const [showNoteInput, setShowNoteInput] = useState(false);
  const algorithms = ['Sha256', 'Sha512', 'Sha3_256', 'Blake3'];

  const getIcon = (category: string) => {
    switch (category) {
      case 'Image': return <Image className="w-5 h-5" />;
      case 'Video': return <Video className="w-5 h-5" />;
      case 'Audio': return <Music className="w-5 h-5" />;
      case 'Document': return <FileText className="w-5 h-5" />;
      case 'Archive': return <Archive className="w-5 h-5" />;
      default: return <File className="w-5 h-5" />;
    }
  };

  const getCategoryColor = (category: string) => {
    switch (category) {
      case 'Image': return 'bg-blue-500/20 text-blue-400';
      case 'Video': return 'bg-purple-500/20 text-purple-400';
      case 'Audio': return 'bg-green-500/20 text-green-400';
      case 'Document': return 'bg-orange-500/20 text-orange-400';
      case 'Archive': return 'bg-gray-500/20 text-gray-400';
      default: return 'bg-gray-500/20 text-gray-400';
    }
  };

  const hasHash = (algo: string) => item.hash_records?.some((h: any) => h.algorithm === algo);

  return (
    <div
      className={clsx(
        'card relative overflow-hidden transition-all duration-200',
        selected && 'border-accent-primary/50 ring-1 ring-accent-primary/20',
        importProgress > 0 && 'opacity-75'
      )}
      onMouseEnter={() => setShowActions(true)}
      onMouseLeave={() => setShowActions(false)}
    >
      {importProgress > 0 && (
        <div className="absolute top-0 left-0 right-0 h-1 bg-accent-primary/50">
          <div
            className="h-full bg-accent-primary transition-all duration-300"
            style={{ width: `${importProgress}%` }}
          />
        </div>
      )}

      <div className="card-body p-4">
        <div className="flex items-start gap-3">
          <input
            type="checkbox"
            className="checkbox mt-1"
            checked={selected}
            onChange={() => onSelect(item.id)}
          />
          <div className={clsx('w-12 h-12 rounded-lg flex items-center justify-center flex-shrink-0', getCategoryColor(item.category))}>
            {getIcon(item.category)}
          </div>
          <div className="flex-1 min-w-0">
            <span className="evidence-record-label">EVIDENCE RECORD {String(index + 1).padStart(3, '0')}</span>
            <div className="flex items-center gap-2">
              <h4 className="font-medium truncate">{item.name}</h4>
              <span className={clsx('badge badge-sm', getCategoryColor(item.category))}>
                {item.category}
              </span>
            </div>
            <div className="flex items-center gap-3 mt-1 text-xs text-text-tertiary">
              <span className="flex items-center gap-1">
                <File className="w-3 h-3" />
                {formatBytes(item.size)}
              </span>
              <span className="flex items-center gap-1">
                <Calendar className="w-3 h-3" />
                {formatDateTime(item.created_at)}
              </span>
              <span className="flex items-center gap-1">
                <Tag className="w-3 h-3" />
                {item.mime_type}
              </span>
            </div>
            {item.tags.length > 0 && (
              <div className="flex flex-wrap gap-1 mt-2">
                {item.tags.slice(0, 3).map((tag: string) => (
                  <span key={tag} className="badge badge-neutral badge-sm">{tag}</span>
                ))}
                {item.tags.length > 3 && (
                  <span className="badge badge-neutral badge-sm">+{item.tags.length - 3}</span>
                )}
              </div>
            )}
          </div>
        </div>

        {/* Hash Status */}
        <div className="mt-4 pt-4 border-t border-border-primary">
          <div className="flex items-center justify-between mb-2">
            <span className="text-sm font-medium text-text-secondary">Hashes</span>
            <div className="flex items-center gap-1">
              <button
                className="btn btn-ghost btn-icon btn-sm"
                onClick={() => setShowHashMenu(!showHashMenu)}
              >
                <Hash className="w-4 h-4" />
              </button>
              {showHashMenu && (
                <div className="absolute z-10 mt-1">
                  <div className="card p-2 min-w-[160px] shadow-lg">
                    {algorithms.map(algo => (
                      <button
                        key={algo}
                        className={clsx(
                          'w-full text-left px-2 py-1.5 rounded text-sm transition-colors',
                          hasHash(algo) ? 'text-success' : 'text-text-secondary hover:bg-bg-hover'
                        )}
                        onClick={() => { onComputeHash(item.id, algo); setShowHashMenu(false); }}
                      >
                        <div className="flex items-center gap-2">
                          {hasHash(algo) && <CheckCircle className="w-4 h-4" />}
                          <span>{algo}</span>
                        </div>
                      </button>
                    ))}
                  </div>
                </div>
              )}
            </div>
          </div>
          <div className="flex flex-wrap gap-1">
            {['Sha256', 'Sha512', 'Blake3'].map(algo => {
              const hash = item.hash_records?.find((h: any) => h.algorithm === algo);
              return (
                <span
                  key={algo}
                  className={clsx(
                    'badge badge-sm font-mono px-2 py-1',
                    hash ? 'badge-success' : 'badge-neutral'
                  )}
                  title={hash ? hash.digest : `No ${algo} hash`}
                >
                  {hash ? `${algo}: ${hash.digest.slice(0, 16)}...` : `${algo}: —`}
                </span>
              );
            })}
            {item.hash_records?.length > 3 && (
              <span className="badge badge-neutral badge-sm">+{item.hash_records.length - 3} more</span>
            )}
          </div>
        </div>

        {/* Signatures */}
        {item.signatures && item.signatures.length > 0 && (
          <div className="mt-4 pt-4 border-t border-border-primary">
            <span className="text-sm font-medium text-text-secondary mb-2 block">Signatures</span>
            <div className="flex flex-wrap gap-1">
              {item.signatures.map((sig: any) => (
                <span key={sig.id} className="badge badge-info badge-sm font-mono" title={`${sig.algorithm} by ${sig.signed_by}`}>
                  {sig.algorithm}
                </span>
              ))}
            </div>
          </div>
        )}

        {/* Redactions */}
        {item.redactions && item.redactions.length > 0 && (
          <div className="mt-4 pt-4 border-t border-border-primary">
            <span className="text-sm font-medium text-text-secondary mb-2 block">Redactions</span>
            <div className="flex flex-wrap gap-1">
              {item.redactions.map((red: any) => (
                <span key={red.id} className="badge badge-warning badge-sm">
                  {red.rule_id} ({red.locations?.length || 0})
                </span>
              ))}
            </div>
          </div>
        )}

        {/* Custody / Notes */}
        {item.chain_of_custody && item.chain_of_custody.length > 0 && (
          <div className="mt-4 pt-4 border-t border-border-primary">
            <div className="flex items-center justify-between mb-2">
              <span className="text-sm font-medium text-text-secondary">Chain of Custody</span>
              <button
                className="btn btn-ghost btn-icon btn-sm"
                onClick={() => { setShowNoteInput(true); setNoteText(''); }}
              >
                <MessageSquare className="w-4 h-4" />
              </button>
            </div>
            {showNoteInput && (
              <div className="mb-3">
                <textarea
                  value={noteText}
                  onChange={(e) => setNoteText(e.target.value)}
                  placeholder="Add a note to chain of custody..."
                  className="input w-full text-sm"
                  rows={2}
                />
                <div className="flex justify-end gap-2 mt-2">
                  <button className="btn btn-secondary btn-sm" onClick={() => setShowNoteInput(false)}>Cancel</button>
                  <button className="btn btn-primary btn-sm" onClick={() => { onAddNote(item.id, noteText); setShowNoteInput(false); setNoteText(''); }}>Add Note</button>
                </div>
              </div>
            )}
            <div className="space-y-2 max-h-40 overflow-y-auto">
              {item.chain_of_custody.slice(-5).map((entry: any) => (
                <div key={entry.id} className="text-xs text-text-tertiary p-2 bg-bg-tertiary rounded">
                  <div className="flex items-center gap-2">
                    <span className="font-mono text-text-secondary">{formatDateTime(entry.timestamp)}</span>
                    <span className="badge badge-neutral badge-sm">{entry.action}</span>
                    <span className="text-text-tertiary">{entry.actor}</span>
                  </div>
                  {entry.notes && (
                    <div className="mt-1 text-text-secondary italic">{entry.notes}</div>
                  )}
                </div>
              ))}
            </div>
          </div>
        )}
      </div>

      {/* Actions */}
      <div className={clsx('absolute top-3 right-3 flex items-center gap-1 opacity-0 transition-opacity', showActions && 'opacity-100')}>
        <button
          className="btn btn-ghost btn-icon btn-sm"
          onClick={() => onViewMetadata(item)}
          aria-label="View metadata"
        >
          <Info className="w-4 h-4" />
        </button>
        <button
          className="btn btn-ghost btn-icon btn-sm"
          onClick={() => { /* copy path */ }}
          aria-label="Copy path"
        >
          <Copy className="w-4 h-4" />
        </button>
        <button
          className="btn btn-ghost btn-icon btn-sm text-error"
          onClick={() => onRemove(item.id)}
          aria-label="Remove evidence"
        >
          <Trash2 className="w-4 h-4" />
        </button>
      </div>
    </div>
  );
}

function EvidenceMetadataModal({
  evidence,
  onClose,
  onAddNote,
}: {
  evidence: any;
  onClose: () => void;
  onAddNote: (id: string, note: string) => void;
}) {
  const [activeTab, setActiveTab] = useState<'overview' | 'hashes' | 'custody' | 'metadata'>('overview');
  const [noteText, setNoteText] = useState('');

  return (
    <div className="modal-overlay" onClick={onClose}>
      <div className="modal modal-xl max-w-4xl" onClick={e => e.stopPropagation()}>
        <div className="modal-header">
          <div className="flex items-center gap-3 flex-1">
            <div className="w-10 h-10 rounded-lg bg-accent-muted flex items-center justify-center">
              <FileText className="w-6 h-6 text-accent-primary" />
            </div>
            <div>
              <h2 className="modal-title">{evidence.name}</h2>
              <p className="text-sm text-text-secondary">{evidence.mime_type} • {formatBytes(evidence.size)}</p>
            </div>
          </div>
          <button className="modal-close" onClick={onClose}>
            <X className="w-5 h-5" />
          </button>
        </div>
        <div className="modal-body">
          <div className="flex gap-4 border-b border-border-primary mb-4">
            {['overview', 'hashes', 'custody', 'metadata'].map(tab => (
              <button
                key={tab}
                className={clsx(
                  'px-4 py-2 text-sm font-medium border-b-2 transition-colors',
                  activeTab === tab
                    ? 'border-accent-primary text-accent-primary'
                    : 'border-transparent text-text-tertiary hover:text-text-primary'
                )}
                onClick={() => setActiveTab(tab as typeof activeTab)}
              >
                {tab.charAt(0).toUpperCase() + tab.slice(1)}
              </button>
            ))}
          </div>
          <div className="max-h-[60vh] overflow-y-auto">
            {activeTab === 'overview' && (
              <div className="space-y-4">
                <div className="grid grid-cols-2 gap-4">
                  <div className="space-y-2">
                    <p className="text-xs text-text-tertiary uppercase tracking-wide">File Name</p>
                    <p className="font-mono text-sm break-all">{evidence.name}</p>
                  </div>
                  <div className="space-y-2">
                    <p className="text-xs text-text-tertiary uppercase tracking-wide">Size</p>
                    <p>{formatBytes(evidence.size)}</p>
                  </div>
                  <div className="space-y-2">
                    <p className="text-xs text-text-tertiary uppercase tracking-wide">MIME Type</p>
                    <p className="font-mono text-sm">{evidence.mime_type}</p>
                  </div>
                  <div className="space-y-2">
                    <p className="text-xs text-text-tertiary uppercase tracking-wide">Category</p>
                    <p><span className="badge badge-primary">{evidence.category}</span></p>
                  </div>
                  <div className="space-y-2">
                    <p className="text-xs text-text-tertiary uppercase tracking-wide">Created</p>
                    <p>{formatDateTime(evidence.created_at)}</p>
                  </div>
                  <div className="space-y-2">
                    <p className="text-xs text-text-tertiary uppercase tracking-wide">Modified</p>
                    <p>{formatDateTime(evidence.modified_at)}</p>
                  </div>
                </div>
                {evidence.tags.length > 0 && (
                  <div>
                    <p className="text-xs text-text-tertiary uppercase tracking-wide mb-2">Tags</p>
                    <div className="flex flex-wrap gap-1">
                      {evidence.tags.map((tag: string) => (
                        <span key={tag} className="badge badge-neutral">{tag}</span>
                      ))}
                    </div>
                  </div>
                )}
              </div>
            )}
            {activeTab === 'hashes' && (
              <div className="space-y-3">
                {evidence.hash_records?.length > 0 ? (
                  evidence.hash_records.map((hash: any) => (
                    <div key={hash.id} className="card p-4">
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-3">
                          <Shield className="w-5 h-5 text-success" />
                          <div>
                            <p className="font-medium">{hash.algorithm}</p>
                            <p className="text-xs text-text-tertiary">Computed: {formatDateTime(hash.computed_at)} by {hash.computed_by}</p>
                          </div>
                        </div>
                        <div className="flex items-center gap-2">
                          <code className="font-mono text-sm bg-bg-tertiary px-2 py-1 rounded break-all max-w-[300px]">
                            {hash.digest}
                          </code>
                          <button className="btn btn-ghost btn-icon btn-sm" aria-label="Copy hash">
                            <Copy className="w-4 h-4" />
                          </button>
                        </div>
                      </div>
                    </div>
                  ))
                ) : (
                  <div className="empty-state py-8">
                    <Shield className="empty-state-icon" />
                    <h3 className="empty-state-title">No hashes computed</h3>
                    <p className="empty-state-description">Compute hashes to verify file integrity</p>
                  </div>
                )}
              </div>
            )}
            {activeTab === 'custody' && (
              <div className="space-y-2">
                {evidence.chain_of_custody?.length > 0 ? (
                  evidence.chain_of_custody.map((entry: any) => (
                    <div key={entry.id} className="card p-4">
                      <div className="flex items-start gap-3">
                        <div className="w-8 h-8 rounded-lg bg-accent-muted flex items-center justify-center flex-shrink-0">
                          <MessageSquare className="w-4 h-4 text-accent-primary" />
                        </div>
                        <div className="flex-1">
                          <div className="flex items-center gap-2">
                            <span className="font-medium">{entry.action}</span>
                            <span className="badge badge-neutral badge-sm">{entry.actor}</span>
                            <span className="text-xs text-text-tertiary">{formatDateTime(entry.timestamp)}</span>
                          </div>
                          {entry.location && (
                            <p className="text-sm text-text-secondary mt-1">Location: {entry.location}</p>
                          )}
                          {entry.notes && (
                            <p className="text-sm text-text-secondary mt-1 italic">{entry.notes}</p>
                          )}
                          {entry.signature && (
                            <p className="text-xs font-mono text-text-tertiary mt-1">Signed: {entry.signature.slice(0, 32)}...</p>
                          )}
                        </div>
                      </div>
                    </div>
                  ))
                ) : (
                  <div className="empty-state py-8">
                    <MessageSquare className="empty-state-icon" />
                    <h3 className="empty-state-title">No custody entries</h3>
                    <p className="empty-state-description">Chain of custody will be recorded here</p>
                  </div>
                )}
                <div className="mt-4">
                  <textarea
                    value={noteText}
                    onChange={(e) => setNoteText(e.target.value)}
                    placeholder="Add a note to chain of custody..."
                    className="input w-full text-sm"
                    rows={3}
                  />
                  <div className="flex justify-end gap-2 mt-2">
                    <button className="btn btn-primary btn-sm" onClick={() => { onAddNote(evidence.id, noteText); setNoteText(''); }}>
                      <MessageSquare className="w-4 h-4" />
                      <span>Add Note</span>
                    </button>
                  </div>
                </div>
              </div>
            )}
            {activeTab === 'metadata' && (
              <div className="space-y-4">
                {evidence.metadata.filesystem && (
                  <div className="card p-4">
                    <p className="font-medium mb-2">Filesystem</p>
                    <div className="grid grid-cols-2 gap-2 text-sm">
                      <span className="text-text-tertiary">Permissions</span>
                      <span className="font-mono">{evidence.metadata.filesystem.permissions}</span>
                      <span className="text-text-tertiary">Owner</span>
                      <span>{evidence.metadata.filesystem.owner}</span>
                    </div>
                  </div>
                )}
                {evidence.metadata.exif && (
                  <div className="card p-4">
                    <p className="font-medium mb-2">EXIF Data</p>
                    <div className="grid grid-cols-2 gap-2 text-sm max-h-64 overflow-y-auto">
                      {Object.entries(evidence.metadata.exif).map(([key, value]) => (
                        <div key={key}>
                          <span className="text-text-tertiary">{key}</span>
                          <span className="font-mono break-all">{String(value)}</span>
                        </div>
                      ))}
                    </div>
                  </div>
                )}
                {evidence.metadata.document && (
                  <div className="card p-4">
                    <p className="font-medium mb-2">Document Properties</p>
                    <div className="grid grid-cols-2 gap-2 text-sm">
                      {Object.entries(evidence.metadata.document).map(([key, value]) => (
                        value ? (
                          <div key={key}>
                            <span className="text-text-tertiary">{key}</span>
                            <span>{String(value)}</span>
                          </div>
                        ) : null
                      ))}
                    </div>
                  </div>
                )}
                {evidence.metadata.custom && Object.keys(evidence.metadata.custom).length > 0 && (
                  <div className="card p-4">
                    <p className="font-medium mb-2">Custom Metadata</p>
                    <div className="grid grid-cols-2 gap-2 text-sm">
                      {Object.entries(evidence.metadata.custom).map(([key, value]) => (
                        <div key={key}>
                          <span className="text-text-tertiary">{key}</span>
                          <span className="font-mono break-all">{JSON.stringify(value)}</span>
                        </div>
                      ))}
                    </div>
                  </div>
                )}
                {!evidence.metadata.filesystem && !evidence.metadata.exif && !evidence.metadata.document && !Object.keys(evidence.metadata.custom || {}).length && (
                  <div className="empty-state py-8">
                    <Info className="empty-state-icon" />
                    <h3 className="empty-state-title">No metadata available</h3>
                  </div>
                )}
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}