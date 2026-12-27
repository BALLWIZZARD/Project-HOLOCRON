import { Modal } from '../components/common/Modal';
import { 
  Shield, 
  Search, 
  Eye, 
  Edit, 
  Plus, 
  Trash2,
  Loader2,
  FileText,
  Image
} from 'lucide-react';
import { useState, useEffect } from 'react';
import { useRedaction, useEvidence, useProject } from '../hooks';
import { useUIStore } from '../state';
import { ImageRedactionStudio } from '../components/ImageRedactionStudio';
import type { RedactionRule } from '../types';
import clsx from 'clsx';
import { PageHeader } from '../components/common/PageHeader';

export function RedactionWorkspace() {
  const { rules, loading: rulesLoading, loadRules, detectPii, applyRedaction, previewRedaction, addRule, updateRule, removeRule } = useRedaction();
  const { items, loading: evidenceLoading, loadEvidence } = useEvidence();
  const { activeProject } = useProject();
  const { addNotification } = useUIStore();
  const [activeTab, setActiveTab] = useState<'image' | 'text'>('image');

  useEffect(() => {
    void loadRules();
    if (activeProject) void loadEvidence(activeProject.id);
  }, [activeProject?.id, loadEvidence, loadRules]);
  const [selectedEvidenceId, setSelectedEvidenceId] = useState<string>('');
  const [detections, setDetections] = useState<any[]>([]);
  const [preview, setPreview] = useState<string>('');
  const [showPreview, setShowPreview] = useState(false);
  const [showRuleModal, setShowRuleModal] = useState(false);
  const [editingRule, setEditingRule] = useState<any>(null);
  const [newRule, setNewRule] = useState({
    name: '',
    description: '',
    rule_type: 'Regex',
    pattern: '',
    mime_types: ['text/plain'],
    action: 'Replace',
    replacement: '[REDACTED]',
    enabled: true,
    priority: 0,
  });

  const handleDetect = async () => {
    if (!selectedEvidenceId) return;
    try {
      const result = await detectPii(selectedEvidenceId);
      setDetections(result.detections);
      setShowPreview(false);
    } catch {
      addNotification({ type: 'error', title: 'PII detection failed' });
    }
  };

  const handlePreview = async () => {
    if (!selectedEvidenceId) return;
    try {
      const text = await previewRedaction(selectedEvidenceId);
      setPreview(text);
      setShowPreview(true);
    } catch {
      addNotification({ type: 'error', title: 'Preview failed' });
    }
  };

  const handleApply = async () => {
    if (!selectedEvidenceId || detections.length === 0) return;
    try {
      const ruleIds = [...new Set(detections.map(d => d.rule_id))];
      await applyRedaction(selectedEvidenceId, ruleIds, 'user');
      addNotification({ type: 'success', title: 'Redaction applied', message: `${detections.length} items redacted` });
      setDetections([]);
      setShowPreview(false);
    } catch {
      addNotification({ type: 'error', title: 'Redaction failed' });
    }
  };

  const handleSaveRule = async (e: React.FormEvent) => {
    e.preventDefault();
    try {
      if (editingRule) {
        await updateRule({ ...editingRule, ...newRule });
        addNotification({ type: 'success', title: 'Rule updated' });
      } else {
        await addRule({ ...newRule, id: crypto.randomUUID() } as unknown as RedactionRule);
        addNotification({ type: 'success', title: 'Rule created' });
      }
      setShowRuleModal(false);
      setEditingRule(null);
      setNewRule({
        name: '',
        description: '',
        rule_type: 'Regex',
        pattern: '',
        mime_types: ['text/plain'],
        action: 'Replace',
        replacement: '[REDACTED]',
        enabled: true,
        priority: 0,
      });
    } catch {
      addNotification({ type: 'error', title: 'Failed to save rule' });
    }
  };

  const evidenceWithText = items.filter(item => 
    item.mime_type.startsWith('text/') || 
    item.mime_type === 'application/json' ||
    item.mime_type === 'application/xml'
  );

  const imageEvidence = items.filter(item => item.mime_type.startsWith('image/'));

  return (
    <div className="workspace">
      <div className="workspace-header">
        <PageHeader index="03" kicker="Privacy Studio" title="Privacy Studio" />
        <div className="workspace-toolbar">
          <div className="flex items-center gap-2">
            <select 
              className="input select w-64" 
              value={selectedEvidenceId} 
              onChange={(e) => setSelectedEvidenceId(e.target.value)}
              disabled={evidenceLoading}
            >
              <option value="">Select evidence...</option>
              {evidenceWithText.map(item => (
                <option key={item.id} value={item.id}>{item.name}</option>
              ))}
            </select>
            <button className="btn btn-primary" onClick={handleDetect} disabled={!selectedEvidenceId || evidenceLoading}>
              <Search className="w-4 h-4" />
              <span>Detect PII</span>
            </button>
            <button className="btn btn-secondary" onClick={handlePreview} disabled={!selectedEvidenceId || detections.length === 0}>
              <Eye className="w-4 h-4" />
              <span>Preview</span>
            </button>
            <button className="btn btn-danger" onClick={handleApply} disabled={!selectedEvidenceId || detections.length === 0}>
              <Shield className="w-4 h-4" />
              <span>Apply Redaction</span>
            </button>
          </div>
        </div>
      </div>

      <div className="flex items-center gap-2 pb-3" role="tablist" aria-label="Redaction studio mode">
        <button role="tab" aria-selected={activeTab === 'image'}
          className={clsx('btn btn-sm', activeTab === 'image' ? 'btn-primary' : 'btn-secondary')}
          onClick={() => setActiveTab('image')}>
          <Image className="w-4 h-4" /><span>Image Studio</span>
        </button>
        <button role="tab" aria-selected={activeTab === 'text'}
          className={clsx('btn btn-sm', activeTab === 'text' ? 'btn-primary' : 'btn-secondary')}
          onClick={() => setActiveTab('text')}>
          <FileText className="w-4 h-4" /><span>Text PII &amp; Rules</span>
        </button>
        <span className="text-xs text-text-tertiary ml-2">100% local processing — originals are never modified.</span>
      </div>

      {activeTab === 'image' ? (
        <div className="flex-1 min-h-0">
          <ImageRedactionStudio
            projectId={activeProject?.id ?? null}
            images={imageEvidence}
            onExported={() => { if (activeProject) void loadEvidence(activeProject.id); }}
          />
        </div>
      ) : (
      <>
      <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
        {/* Rules Panel */}
        <div className="workspace-panel flex-1">
          <div className="workspace-panel-header">
            <h2 className="font-semibold">Redaction Rules</h2>
            <button className="btn btn-primary btn-sm" onClick={() => { setEditingRule(null); setShowRuleModal(true); }}>
              <Plus className="w-4 h-4" />
            </button>
          </div>
          <div className="workspace-panel-body overflow-y-auto flex-1">
            {rulesLoading ? (
              <div className="flex items-center justify-center h-64">
                <Loader2 className="w-8 h-8 animate-spin text-accent-primary" />
              </div>
            ) : rules.length === 0 ? (
              <div className="empty-state flex-1">
                <Shield className="empty-state-icon" />
                <h3 className="empty-state-title">No rules</h3>
                <p className="empty-state-description">Create rules to detect and redact sensitive information.</p>
                <button className="btn btn-primary" onClick={() => { setEditingRule(null); setShowRuleModal(true); }}>
                  <Plus className="w-4 h-4" />
                  <span>Create Rule</span>
                </button>
              </div>
            ) : (
              <div className="space-y-2">
                {rules.map(rule => (
                  <RuleCard 
                    key={rule.id} 
                    rule={rule} 
                    onEdit={() => { setEditingRule(rule); setNewRule(rule); setShowRuleModal(true); }}
                    onDelete={() => removeRule(rule.id)}
                    onToggle={() => updateRule({ ...rule, enabled: !rule.enabled })}
                  />
                ))}
              </div>
            )}
          </div>
        </div>

        {/* Detections Panel */}
        <div className="workspace-panel flex-1">
          <div className="workspace-panel-header">
            <h2 className="font-semibold">Detections</h2>
            <span className="badge badge-primary">{detections.length}</span>
          </div>
          <div className="workspace-panel-body overflow-y-auto flex-1">
            {detections.length === 0 ? (
              <div className="empty-state flex-1">
                <Search className="empty-state-icon" />
                <h3 className="empty-state-title">No detections</h3>
                <p className="empty-state-description">Select evidence and click "Detect PII" to find sensitive data.</p>
              </div>
            ) : (
              <div className="space-y-2">
                {detections.map((detection, index) => (
                  <DetectionCard key={`${detection.rule_id}-${index}`} detection={detection} index={index} />
                ))}
              </div>
            )}
          </div>
        </div>
      </div>

      {/* Preview Modal */}
      {showPreview && (
        <Modal isOpen onClose={() => setShowPreview(false)} title="Redaction Preview" size="lg">
          <div className="max-h-96 overflow-auto font-mono text-sm whitespace-pre-wrap border border-border-primary rounded p-4 bg-bg-tertiary">
            {preview}
          </div>
        </Modal>
      )}

      {/* Rule Modal */}
      {showRuleModal && (
        <Modal isOpen onClose={() => { setShowRuleModal(false); setEditingRule(null); }} title={editingRule ? 'Edit Rule' : 'Create Rule'}>
          <form onSubmit={handleSaveRule}>
            <div className="space-y-4">
              <div className="input-wrapper">
                <label className="input-label">Name</label>
                <input
                  type="text"
                  className="input"
                  value={newRule.name}
                  onChange={(e) => setNewRule({ ...newRule, name: e.target.value })}
                  placeholder="Rule name"
                  required
                />
              </div>
              <div className="input-wrapper">
                <label className="input-label">Description</label>
                <textarea
                  className="input"
                  value={newRule.description}
                  onChange={(e) => setNewRule({ ...newRule, description: e.target.value })}
                  placeholder="Rule description"
                  rows={3}
                />
              </div>
              <div className="input-wrapper">
                <label className="input-label">Type</label>
                <select className="input select" value={newRule.rule_type} onChange={(e) => setNewRule({ ...newRule, rule_type: e.target.value })}>
                  <option value="Regex">Regex</option>
                  <option value="NER">NER</option>
                  <option value="Metadata">Metadata</option>
                  <option value="Custom">Custom</option>
                </select>
              </div>
              {newRule.rule_type === 'Regex' && (
                <div className="input-wrapper">
                  <label className="input-label">Pattern</label>
                  <input
                    type="text"
                    className="input font-mono"
                    value={newRule.pattern}
                    onChange={(e) => setNewRule({ ...newRule, pattern: e.target.value })}
                    placeholder="Regular expression pattern"
                  />
                </div>
              )}
              <div className="input-wrapper">
                <label className="input-label">MIME Types (comma separated)</label>
                <input
                  type="text"
                  className="input"
                  value={newRule.mime_types.join(', ')}
                  onChange={(e) => setNewRule({ ...newRule, mime_types: e.target.value.split(',').map(s => s.trim()) })}
                  placeholder="text/plain, application/pdf"
                />
              </div>
              <div className="input-wrapper">
                <label className="input-label">Action</label>
                <select className="input select" value={newRule.action} onChange={(e) => setNewRule({ ...newRule, action: e.target.value })}>
                  <option value="Replace">Replace</option>
                  <option value="Remove">Remove</option>
                  <option value="Mask">Mask</option>
                  <option value="Pixelate">Pixelate</option>
                  <option value="Blur">Blur</option>
                </select>
              </div>
              {newRule.action === 'Replace' && (
                <div className="input-wrapper">
                  <label className="input-label">Replacement Text</label>
                  <input
                    type="text"
                    className="input"
                    value={newRule.replacement}
                    onChange={(e) => setNewRule({ ...newRule, replacement: e.target.value })}
                    placeholder="[REDACTED]"
                  />
                </div>
              )}
              <div className="input-wrapper">
                <label className="input-label">Priority</label>
                <input
                  type="number"
                  className="input"
                  value={newRule.priority}
                  onChange={(e) => setNewRule({ ...newRule, priority: Number(e.target.value) })}
                />
              </div>
              <div className="flex items-center gap-2">
                <input
                  type="checkbox"
                  className="checkbox"
                  checked={newRule.enabled}
                  onChange={(e) => setNewRule({ ...newRule, enabled: e.target.checked })}
                />
                <span className="text-sm">Enabled</span>
              </div>
            </div>
            <div className="modal-footer">
              <button type="button" className="btn btn-secondary" onClick={() => { setShowRuleModal(false); setEditingRule(null); }}>Cancel</button>
              <button type="submit" className="btn btn-primary">{editingRule ? 'Update' : 'Create'}</button>
            </div>
          </form>
        </Modal>
      )}
      </>
      )}
    </div>
  );
}

function RuleCard({ rule, onEdit, onDelete, onToggle }: any) {
  return (
    <div className="card">
      <div className="card-body p-4">
        <div className="flex items-start justify-between">
          <div className="flex-1">
            <div className="flex items-center gap-2">
              <input
                type="checkbox"
                className="checkbox"
                checked={rule.enabled}
                onChange={onToggle}
              />
              <span className="font-medium">{rule.name}</span>
              <span className="badge badge-neutral">{rule.rule_type}</span>
              <span className="badge badge-neutral">{rule.action}</span>
            </div>
            {rule.description && <p className="text-sm text-text-secondary mt-1">{rule.description}</p>}
            <div className="flex items-center gap-2 mt-2 text-xs text-text-tertiary">
              <span>Pattern: <code className="font-mono">{rule.pattern || 'N/A'}</code></span>
              <span>Priority: {rule.priority}</span>
            </div>
          </div>
          <div className="flex items-center gap-1">
            <button className="btn btn-ghost btn-icon btn-sm" onClick={onEdit}><Edit className="w-4 h-4" /></button>
            <button className="btn btn-ghost btn-icon btn-sm text-error" onClick={onDelete}><Trash2 className="w-4 h-4" /></button>
          </div>
        </div>
      </div>
    </div>
  );
}

function DetectionCard({ detection, index }: any) {
  return (
    <div className="card">
      <div className="card-body p-4">
        <div className="flex items-start justify-between">
          <div className="flex-1">
            <div className="flex items-center gap-2">
              <span className="font-medium">{detection.rule_name}</span>
              <span className="badge badge-primary">{Math.round(detection.confidence * 100)}%</span>
            </div>
            <p className="text-sm font-mono mt-1 bg-bg-tertiary px-2 py-1 rounded">{detection.matched_text}</p>
            <div className="flex items-center gap-2 mt-1 text-xs text-text-tertiary">
              <span>Offset: {detection.location.offset}</span>
              <span>Length: {detection.location.length}</span>
            </div>
          </div>
          <span className="text-lg font-bold text-text-tertiary">#{index + 1}</span>
        </div>
      </div>
    </div>
  );
}
