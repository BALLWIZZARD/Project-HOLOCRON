import { 
  FileCheck, 
  Shield, 
  CheckCircle, 
  XCircle,
  Loader2,
  RefreshCw,
  Download,
  Hash,
} from 'lucide-react';
import { useState } from 'react';
import { useEvidence, useProject } from '../hooks';
import { useUIStore } from '../state';
import { verificationApi } from '../api';
import { VerificationStatus } from '../types/project';
import clsx from 'clsx';
import { PageHeader } from '../components/common/PageHeader';

export function VerifyWorkspace() {
  const { items, loading: evidenceLoading } = useEvidence();
  const { activeProject } = useProject();
  const { theme, addNotification } = useUIStore();
  const [selectedEvidenceId, setSelectedEvidenceId] = useState<string>('');
  const [verifying, setVerifying] = useState(false);
  const [report, setReport] = useState<any>(null);

  const handleVerify = async () => {
    if (!selectedEvidenceId) return;
    setVerifying(true);
    try {
      const result = await verificationApi.verifyEvidence(selectedEvidenceId);
      setReport(result);
      addNotification({ 
        type: result.overall_status === VerificationStatus.Verified ? 'success' : 'warning', 
        title: 'Verification complete', 
        message: `Status: ${result.overall_status}` 
      });
    } catch {
      addNotification({ type: 'error', title: 'Verification failed' });
    } finally {
      setVerifying(false);
    }
  };

  const handleVerifyProject = async () => {
    if (!activeProject) return;
    setVerifying(true);
    try {
      const result = await verificationApi.verifyProject(activeProject.id);
      setReport(result);
      addNotification({ 
        type: result.overall_status === VerificationStatus.Verified ? 'success' : 'warning', 
        title: 'Project verification complete', 
        message: `Status: ${result.overall_status}` 
      });
    } catch {
      addNotification({ type: 'error', title: 'Project verification failed' });
    } finally {
      setVerifying(false);
    }
  };

  const handleExportReport = () => {
    if (!report) return;
    const blob = new Blob([JSON.stringify(report, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = 'verification-report.json';
    a.click();
    URL.revokeObjectURL(url);
    addNotification({ type: 'success', title: 'Report exported', message: 'Verification report JSON downloaded.' });
  };

  const evidenceWithHashes = items.filter(item => item.hash_records.length > 0);

  const isAscii = theme === 'ascii';
  const hasSignatureIssue = Array.isArray(report?.issues) && report.issues.some((issue: { issue_type?: string; description?: string }) =>
    /signat/i.test(String(issue.issue_type ?? '')) || /signat/i.test(String(issue.description ?? '')));
  const verdictLabel = !report ? '' : report.overall_status === 'Verified'
    ? (isAscii ? '[ Integrity Confirmed ]' : 'Integrity Confirmed')
    : report.overall_status === 'Failed'
      ? (isAscii ? (hasSignatureIssue ? '[ Signature Mismatch ]' : '[ Tamper Detected ]') : 'Integrity Compromised')
      : (isAscii ? '[ Integrity Partial ]' : 'Integrity Partial');

  return (
    <div className="workspace">
      <div className="workspace-header">
        <PageHeader index="05" kicker="Integrity Verification" title="Integrity Verification" />
        <div className="workspace-toolbar">
          <div className="flex items-center gap-2">
            <select 
              className="input select w-64" 
              value={selectedEvidenceId} 
              onChange={(e) => setSelectedEvidenceId(e.target.value)}
            >
              <option value="">Verify entire project</option>
              {evidenceWithHashes.map(item => (
                <option key={item.id} value={item.id}>{item.name}</option>
              ))}
            </select>
            <button className="btn btn-primary" onClick={selectedEvidenceId ? handleVerify : handleVerifyProject} disabled={verifying || (!selectedEvidenceId && !activeProject)}>
              <RefreshCw className={clsx('w-4 h-4', verifying && 'animate-spin')} />
              <span>{verifying ? 'Verifying...' : selectedEvidenceId ? 'Verify File' : 'Verify Project'}</span>
            </button>
            {report && (
              <button className="btn btn-secondary" onClick={handleExportReport}>
                <Download className="w-4 h-4" />
                <span>Export</span>
              </button>
            )}
          </div>
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-4 gap-4">
        {/* Evidence Selector */}
        <div className="lg:col-span-1 workspace-panel flex-1">
          <div className="workspace-panel-header">
            <h2 className="font-semibold">Evidence</h2>
          </div>
          <div className="workspace-panel-body overflow-y-auto flex-1">
            {evidenceLoading ? (
              <div className="flex items-center justify-center h-64">
                <Loader2 className="w-8 h-8 animate-spin text-accent-primary" />
              </div>
            ) : evidenceWithHashes.length === 0 ? (
              <div className="empty-state flex-1">
                <Hash className="empty-state-icon" />
                <h3 className="empty-state-title">No hashed evidence</h3>
                <p className="empty-state-description">Compute hashes on the Hashing tab to enable verification.</p>
              </div>
            ) : (
              <div className="space-y-2">
                {evidenceWithHashes.map(item => (
                  <button
                    key={item.id}
                    className={clsx(
                      'w-full text-left p-3 rounded-lg transition-colors',
                      { 'bg-accent-muted/50 border border-accent-primary': selectedEvidenceId === item.id, 'hover:bg-bg-hover': selectedEvidenceId !== item.id }
                    )}
                    onClick={() => setSelectedEvidenceId(item.id)}
                  >
                    <div className="flex items-center gap-2">
                      <div className="w-8 h-8 rounded-lg bg-accent-muted flex items-center justify-center">
                        <FileCheck className="w-4 h-4 text-accent-primary" />
                      </div>
                      <div className="flex-1 min-w-0">
                        <p className="font-medium truncate">{item.name}</p>
                        <p className="text-xs text-text-tertiary">{item.hash_records.length} hashes</p>
                      </div>
                    </div>
                  </button>
                ))}
              </div>
            )}
          </div>
        </div>

        {/* Report Panel */}
        <div className="lg:col-span-3 workspace-panel flex-1">
          <div className="workspace-panel-header">
            <h2 className="font-semibold">Verification Report</h2>
            {report && (
              <div className="flex items-center gap-2">
                <span className={clsx('badge', {
                  'badge-success': report.overall_status === 'Verified',
                  'badge-warning': report.overall_status === 'Partial',
                  'badge-error': report.overall_status === 'Failed',
                })}>
                  {report.overall_status}
                </span>
              </div>
            )}
          </div>
          <div className="workspace-panel-body overflow-y-auto flex-1">
            {verifying ? (
              <div className="flex items-center justify-center h-64">
                <Loader2 className="w-8 h-8 animate-spin text-accent-primary" />
              </div>
            ) : !report ? (
              <div className="empty-state flex-1">
                <Shield className="empty-state-icon" />
                <h3 className="empty-state-title">No verification run</h3>
                <p className="empty-state-description">Select evidence or project and click Verify to check integrity.</p>
              </div>
            ) : (
              <>
                {report?.overall_status && (
                  <p className={clsx('verdict-display mb-6', {
                    'verdict-confirmed': report.overall_status === 'Verified',
                    'verdict-compromised': report.overall_status === 'Failed',
                    'verdict-partial': report.overall_status === 'Partial',
                  })}>
                    {verdictLabel}
                  </p>
                )}
                <VerificationReport report={report} evidenceId={selectedEvidenceId} />
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

function VerificationReport({ report, evidenceId }: any) {
  if (evidenceId) {
    // Single evidence report
    const evidence = report;
    return (
      <div className="space-y-6">
        <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
          <StatCard title="Total Hashes" value={evidence.total_hashes_checked} icon={<Hash className="w-6 h-6" />} />
          <StatCard title="Passed" value={evidence.hashes_passed} icon={<CheckCircle className="w-6 h-6" />} color="success" />
          <StatCard title="Failed" value={evidence.hashes_failed} icon={<XCircle className="w-6 h-6" />} color="error" />
        </div>

        {evidence.issues.length > 0 && (
          <div>
            <h3 className="font-semibold mb-3">Issues Found</h3>
            <div className="space-y-2">
              {evidence.issues.map((issue: any) => (
                <IssueCard key={issue.evidence_id + issue.issue_type} issue={issue} />
              ))}
            </div>
          </div>
        )}

        {evidence.issues.length === 0 && evidence.total_hashes_checked > 0 && (
          <div className="text-center py-12 text-success">
            <CheckCircle className="w-16 h-16 mx-auto mb-4" />
            <h3 className="text-lg font-semibold">All hashes verified</h3>
            <p className="text-text-secondary mt-1">{evidence.total_hashes_checked} hash checks passed</p>
          </div>
        )}
      </div>
    );
  }

  // Project report
  return (
    <div className="space-y-6">
      <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
        <StatCard title="Total Evidence" value={report.total_evidence} icon={<FileCheck className="w-6 h-6" />} />
        <StatCard title="Hashes Checked" value={report.total_hashes_checked} icon={<Hash className="w-6 h-6" />} />
        <StatCard title="Passed" value={report.hashes_passed} icon={<CheckCircle className="w-6 h-6" />} color="success" />
        <StatCard title="Failed" value={report.hashes_failed} icon={<XCircle className="w-6 h-6" />} color="error" />
      </div>

      {report.issues.length > 0 && (
        <div>
          <h3 className="font-semibold mb-3">Issues Found</h3>
          <div className="space-y-2">
            {report.issues.map((issue: any) => (
              <IssueCard key={issue.evidence_id + issue.issue_type} issue={issue} />
            ))}
          </div>
        </div>
      )}

      {report.issues.length === 0 && report.total_hashes_checked > 0 && (
        <div className="text-center py-12 text-success">
          <CheckCircle className="w-16 h-16 mx-auto mb-4" />
          <h3 className="text-lg font-semibold">Project fully verified</h3>
          <p className="text-text-secondary mt-1">{report.total_hashes_checked} hash checks passed across {report.total_evidence} evidence items</p>
        </div>
      )}
    </div>
  );
}

function IssueCard({ issue }: any) {
  const severityColors = {
    Critical: 'border-error bg-error/10',
    High: 'border-error/50 bg-error/5',
    Medium: 'border-warning bg-warning/10',
    Low: 'border-info bg-info/10',
    Info: 'border-border-secondary bg-bg-tertiary',
  };

  return (
    <div className={clsx('card p-4', severityColors[issue.severity as keyof typeof severityColors])}>
      <div className="flex items-start justify-between">
        <div className="flex-1">
          <div className="flex items-center gap-2">
            <span className="font-medium">{issue.evidence_id.slice(0, 12)}...</span>
            <span className={clsx('badge', `badge-${issue.severity.toLowerCase()}`)}>{issue.severity}</span>
            <span className="badge badge-neutral">{issue.issue_type}</span>
          </div>
          <p className="text-sm text-text-secondary mt-1">{issue.description}</p>
        </div>
      </div>
    </div>
  );
}

function StatCard({ title, value, icon, color = 'primary' }: { title: string; value: React.ReactNode; icon: React.ReactNode; color?: 'primary' | 'success' | 'warning' | 'error' }) {
  const colors = {
    primary: 'text-accent-primary',
    success: 'text-success',
    warning: 'text-warning',
    error: 'text-error',
  };
  return (
    <div className="card">
      <div className="card-body">
        <div className="flex items-center justify-between">
          <div>
            <p className="text-sm text-text-secondary">{title}</p>
            <p className="text-3xl font-bold text-text-primary mt-1">{value}</p>
          </div>
          <div className={clsx('w-12 h-12 rounded-lg flex items-center justify-center', `bg-${color}-muted`, colors[color])}>
            {icon}
          </div>
        </div>
      </div>
    </div>
  );
}
