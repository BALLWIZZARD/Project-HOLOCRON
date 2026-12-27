import { useCallback } from 'react';
import { useEvidenceStore, useProjectStore, useTimelineStore, useGapsStore, useRedactionStore, useDossierStore, useKeysStore } from '../state';
import { evidenceApi, hashingApi, signingApi, timelineApi, gapsApi, redactionApi, dossierApi, projectApi } from '../api';
import type { ReadinessAssessment, TimelineGroupBy, TimelineSortMode } from '../types';

export function useEvidence() {
  const { items, selectedIds, loading, error, setItems, addItems, removeItem, updateItem, setSelected, toggleSelect, clearSelection, setLoading, setError } = useEvidenceStore();
  
  const loadEvidence = useCallback(async (projectId: string) => {
    setLoading(true);
    setError(null);
    try {
      const data = await evidenceApi.list(projectId);
      setItems(data);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to load evidence');
    } finally {
      setLoading(false);
    }
  }, [setItems, setLoading, setError]);
  
  const addEvidence = useCallback(async (projectId: string, paths: string[]) => {
    setLoading(true);
    setError(null);
    try {
      const data = await evidenceApi.add(projectId, paths);
      addItems(data);
      return data;
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to add evidence');
      throw e;
    } finally {
      setLoading(false);
    }
  }, [addItems, setLoading, setError]);
  
  const removeEvidence = useCallback(async (id: string) => {
    setError(null);
    try {
      await evidenceApi.remove(id);
      removeItem(id);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to remove evidence');
      throw e;
    }
  }, [removeItem, setError]);
  
  const computeHash = useCallback(async (evidenceId: string, algorithm: string) => {
    setError(null);
    try {
      const hash = await hashingApi.compute(evidenceId, algorithm);
      // Update local evidence item
      const item = items.find(i => i.id === evidenceId);
      if (item) {
        updateItem({ ...item, hash_records: [...item.hash_records, hash] });
      }
      return hash;
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to compute hash');
      throw e;
    }
  }, [items, updateItem, setError]);
  
  return {
    items,
    selectedIds,
    loading,
    error,
    loadEvidence,
    addEvidence,
    removeEvidence,
    computeHash,
    setSelected,
    toggleSelect,
    clearSelection,
  };
}

export function useProject() {
  const { projects, activeProject, loading, error, setProjects, addProject, removeProject, setActiveProject, setLoading, setError } = useProjectStore();
  
  const loadProjects = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await projectApi.list();
      setProjects(data);
      if (data.length > 0 && !activeProject) {
        setActiveProject(data[0]);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to load projects');
    } finally {
      setLoading(false);
    }
  }, [setProjects, setActiveProject, activeProject, setLoading, setError]);
  
  const createProject = useCallback(async (name: string) => {
    setLoading(true);
    setError(null);
    try {
      const project = await projectApi.create(name);
      addProject(project);
      setActiveProject(project);
      return project;
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to create project');
      throw e;
    } finally {
      setLoading(false);
    }
  }, [addProject, setActiveProject, setLoading, setError]);
  
  const switchProject = useCallback(async (projectId: string) => {
    setLoading(true);
    setError(null);
    try {
      await projectApi.setActive(projectId);
      const project = projects.find(p => p.id === projectId);
      if (project) setActiveProject(project);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to switch project');
    } finally {
      setLoading(false);
    }
  }, [projects, setActiveProject, setLoading, setError]);

  const deleteProject = useCallback(async (projectId: string) => {
    setLoading(true);
    setError(null);
    try {
      await projectApi.delete(projectId);
      const wasActive = activeProject?.id === projectId;
      removeProject(projectId);
      // Refresh from the backend so the list always reflects persisted state
      const data = await projectApi.list();
      setProjects(data);
      if (wasActive) {
        const next = data[0] ?? null;
        if (next) {
          await projectApi.setActive(next.id);
          setActiveProject(next);
        } else {
          setActiveProject(null);
        }
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to delete project');
      throw e;
    } finally {
      setLoading(false);
    }
  }, [activeProject, removeProject, setProjects, setActiveProject, setLoading, setError]);

  return {
    projects,
    activeProject,
    loading,
    error,
    loadProjects,
    createProject,
    switchProject,
    deleteProject,
  };
}

export function useTimeline() {
  const { timeline, filteredEvents, filters, setTimeline, setFilters, applyFilters } = useTimelineStore();
  
  const loadTimeline = useCallback(async (projectId: string, sortMode?: TimelineSortMode, groupBy?: TimelineGroupBy) => {
    try {
      const data = await timelineApi.get(projectId, sortMode, groupBy);
      setTimeline(data);
      applyFilters();
    } catch (e) {
      console.error('Failed to load timeline:', e);
    }
  }, [setTimeline, applyFilters]);
  
  const updateFilters = useCallback((newFilters: Partial<typeof filters>) => {
    setFilters({ ...filters, ...newFilters });
    applyFilters();
  }, [filters, setFilters, applyFilters]);
  
  return {
    timeline,
    events: filteredEvents,
    filters,
    loadTimeline,
    updateFilters,
  };
}

export function useGaps() {
  const { report, loading, error, setReport, setLoading, setError, resolveGap } = useGapsStore();
  
  const detectGaps = useCallback(async (projectId: string, threshold?: number) => {
    setLoading(true);
    setError(null);
    try {
      const data = await gapsApi.detect(projectId, threshold);
      setReport(data);
      return data;
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to detect gaps');
      throw e;
    } finally {
      setLoading(false);
    }
  }, [setReport, setLoading, setError]);
  
  const loadReport = useCallback(async (projectId: string) => {
    try {
      const data = await gapsApi.getReport(projectId);
      if (data) { setReport(data); return data; }
      return null;
    } catch {
      return null;
    }
  }, [setReport]);

  const getReadiness = useCallback(async (projectId: string, threshold?: number): Promise<ReadinessAssessment> => {
    return gapsApi.getReadiness(projectId, threshold);
  }, []);

  const resolveGapRemote = useCallback(async (gapId: string, resolvedBy = 'user') => {
    try { await gapsApi.resolve(gapId, resolvedBy, 'Resolved from Readiness & Gap Checker'); } catch { /* optimistic local resolve below */ }
    resolveGap(gapId);
  }, [resolveGap]);

  return {
    report,
    loading,
    error,
    detectGaps,
    resolveGap: resolveGapRemote,
    loadReport,
    getReadiness,
  };
}

export function useRedaction() {
  const { rules, loading, error, setRules, addRule, updateRule, removeRule, setLoading, setError } = useRedactionStore();
  
  const loadRules = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await redactionApi.getRules();
      setRules(data);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to load redaction rules');
    } finally {
      setLoading(false);
    }
  }, [setRules, setLoading, setError]);
  
  const detectPii = useCallback(async (evidenceId: string) => {
    setError(null);
    try {
      return await redactionApi.detectPii(evidenceId);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to detect PII');
      throw e;
    }
  }, [setError]);
  
  const applyRedaction = useCallback(async (evidenceId: string, ruleIds: string[], appliedBy: string) => {
    setError(null);
    try {
      return await redactionApi.apply(evidenceId, ruleIds, appliedBy);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to apply redaction');
      throw e;
    }
  }, [setError]);
  
  const previewRedaction = useCallback(async (evidenceId: string) => {
    setError(null);
    try {
      return await redactionApi.preview(evidenceId);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to preview redaction');
      throw e;
    }
  }, [setError]);

  const applyImageRedaction = useCallback(async (params: Parameters<typeof redactionApi.applyImageRedaction>[0]) => {
    setError(null);
    try {
      return await redactionApi.applyImageRedaction(params);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to export redacted image');
      throw e;
    }
  }, [setError]);

  return {
    rules,
    loading,
    error,
    loadRules,
    detectPii,
    applyRedaction,
    applyImageRedaction,
    previewRedaction,
    addRule,
    updateRule,
    removeRule,
  };
}

export function useDossier() {
  const { exports, templates, loading, error, addExport, setTemplates, setLoading, setError } = useDossierStore();
  
  const loadTemplates = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await dossierApi.getTemplates();
      setTemplates(data);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to load templates');
    } finally {
      setLoading(false);
    }
  }, [setTemplates, setLoading, setError]);
  
  const createDossier = useCallback(async (params: {
    projectId: string;
    name: string;
    templateId: string;
    format: string;
    createdBy: string;
    outputPath: string;
    evidenceIds: string[];
  }) => {
    setLoading(true);
    setError(null);
    try {
      const dossier = await dossierApi.create(
        params.projectId,
        params.name,
        params.templateId,
        params.format,
        params.createdBy,
        params.outputPath,
        params.evidenceIds
      );
      addExport(dossier);
      return dossier;
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to create dossier');
      throw e;
    } finally {
      setLoading(false);
    }
  }, [addExport, setLoading, setError]);
  
  const exportDossier = useCallback(async (dossierId: string) => {
    setError(null);
    try {
      await dossierApi.export(dossierId);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to export dossier');
      throw e;
    }
  }, [setError]);
  
  return {
    exports,
    templates,
    loading,
    error,
    loadTemplates,
    createDossier,
    exportDossier,
  };
}

export function useKeys() {
  const { keys, loading, error, setKeys, addKey, removeKey, setLoading, setError } = useKeysStore();
  
  const loadKeys = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await signingApi.listKeys();
      setKeys(data);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to load keys');
    } finally {
      setLoading(false);
    }
  }, [setKeys, setLoading, setError]);
  
  const generateKey = useCallback(async (name: string, algorithm: string, createdBy: string) => {
    setLoading(true);
    setError(null);
    try {
      const key = await signingApi.generateKey(name, algorithm, createdBy);
      addKey(key);
      return key;
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to generate key');
      throw e;
    } finally {
      setLoading(false);
    }
  }, [addKey, setLoading, setError]);
  
  return {
    keys,
    loading,
    error,
    loadKeys,
    generateKey,
    removeKey,
  };
}
