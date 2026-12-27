import { create } from 'zustand';
import { persist, devtools } from 'zustand/middleware';
import type { 
  EvidenceItem, Project, Timeline, TimelineEvent, 
  GapReport, RedactionRule, DossierExport, KeyRecord 
} from '../types';

interface EvidenceState {
  items: EvidenceItem[];
  selectedIds: string[];
  loading: boolean;
  error: string | null;
  setItems: (items: EvidenceItem[]) => void;
  addItems: (items: EvidenceItem[]) => void;
  removeItem: (id: string) => void;
  updateItem: (item: EvidenceItem) => void;
  setSelected: (ids: string[]) => void;
  toggleSelect: (id: string) => void;
  clearSelection: () => void;
  setLoading: (loading: boolean) => void;
  setError: (error: string | null) => void;
}

export const useEvidenceStore = create<EvidenceState>()(
  devtools(
    (set) => ({
      items: [],
      selectedIds: [],
      loading: false,
      error: null,
      setItems: (items) => set({ items }),
      addItems: (items) => set((state) => ({ items: [...state.items, ...items] })),
      removeItem: (id) => set((state) => ({ 
        items: state.items.filter((i) => i.id !== id),
        selectedIds: state.selectedIds.filter((s) => s !== id),
      })),
      updateItem: (item) => set((state) => ({ 
        items: state.items.map((i) => i.id === item.id ? item : i) 
      })),
      setSelected: (ids) => set({ selectedIds: ids }),
      toggleSelect: (id) => set((state) => ({ 
        selectedIds: state.selectedIds.includes(id) 
          ? state.selectedIds.filter((s) => s !== id) 
          : [...state.selectedIds, id] 
      })),
      clearSelection: () => set({ selectedIds: [] }),
      setLoading: (loading) => set({ loading }),
      setError: (error) => set({ error }),
    }),
    { name: 'evidence-store' }
  )
);

interface ProjectState {
  projects: Project[];
  activeProject: Project | null;
  loading: boolean;
  error: string | null;
  setProjects: (projects: Project[]) => void;
  addProject: (project: Project) => void;
  removeProject: (id: string) => void;
  setActiveProject: (project: Project | null) => void;
  setLoading: (loading: boolean) => void;
  setError: (error: string | null) => void;
}

export const useProjectStore = create<ProjectState>()(
  devtools(
    persist(
      (set) => ({
        projects: [],
        activeProject: null,
        loading: false,
        error: null,
        setProjects: (projects) => set({ projects }),
        addProject: (project) => set((state) => ({ projects: [...state.projects, project] })),
        removeProject: (id) => set((state) => ({ 
          projects: state.projects.filter((p) => p.id !== id),
          activeProject: state.activeProject?.id === id ? null : state.activeProject,
        })),
        setActiveProject: (project) => set({ activeProject: project }),
        setLoading: (loading) => set({ loading }),
        setError: (error) => set({ error }),
      }),
      { name: 'project-store', partialize: (state) => ({ activeProject: state.activeProject }) }
    ),
    { name: 'project-store' }
  )
);

interface TimelineState {
  timeline: Timeline | null;
  filteredEvents: TimelineEvent[];
  filters: {
    start?: string;
    end?: string;
    eventTypes?: string[];
    evidenceIds?: string[];
  };
  setTimeline: (timeline: Timeline) => void;
  setFilters: (filters: TimelineState['filters']) => void;
  applyFilters: () => void;
}

export const useTimelineStore = create<TimelineState>()(
  devtools(
    (set, get) => ({
      timeline: null,
      filteredEvents: [],
      filters: {},
      setTimeline: (timeline) => set({ timeline, filteredEvents: timeline.events }),
      setFilters: (filters) => set({ filters }, false, 'setFilters'),
      applyFilters: () => {
        const { timeline, filters } = get();
        if (!timeline) return;
        
        let events = timeline.events;
        
        if (filters.start) {
          events = events.filter((e) => e.timestamp >= filters.start!);
        }
        if (filters.end) {
          events = events.filter((e) => e.timestamp <= filters.end!);
        }
        if (filters.eventTypes?.length) {
          events = events.filter((e) => filters.eventTypes!.includes(e.event_type));
        }
        if (filters.evidenceIds?.length) {
          events = events.filter((e) => e.evidence_id && filters.evidenceIds!.includes(e.evidence_id));
        }
        
        set({ filteredEvents: events });
      },
    }),
    { name: 'timeline-store' }
  )
);

interface GapsState {
  report: GapReport | null;
  loading: boolean;
  error: string | null;
  setReport: (report: GapReport) => void;
  setLoading: (loading: boolean) => void;
  setError: (error: string | null) => void;
  resolveGap: (gapId: string) => void;
}

export const useGapsStore = create<GapsState>()(
  devtools(
    (set) => ({
      report: null,
      loading: false,
      error: null,
      setReport: (report) => set({ report }),
      setLoading: (loading) => set({ loading }),
      setError: (error) => set({ error }),
      resolveGap: (gapId) => set((state) => ({
        report: state.report ? {
          ...state.report,
          gaps: state.report.gaps.map((g) => 
            g.id === gapId ? { ...g, resolved: true, resolved_at: new Date().toISOString() } : g
          ),
        } : null,
      })),
    }),
    { name: 'gaps-store' }
  )
);

interface RedactionState {
  rules: RedactionRule[];
  loading: boolean;
  error: string | null;
  setRules: (rules: RedactionRule[]) => void;
  addRule: (rule: RedactionRule) => void;
  updateRule: (rule: RedactionRule) => void;
  removeRule: (id: string) => void;
  setLoading: (loading: boolean) => void;
  setError: (error: string | null) => void;
}

export const useRedactionStore = create<RedactionState>()(
  devtools(
    persist(
      (set) => ({
        rules: [],
        loading: false,
        error: null,
        setRules: (rules) => set({ rules }),
        addRule: (rule) => set((state) => ({ rules: [...state.rules, rule] })),
        updateRule: (rule) => set((state) => ({ 
          rules: state.rules.map((r) => r.id === rule.id ? rule : r) 
        })),
        removeRule: (id) => set((state) => ({ 
          rules: state.rules.filter((r) => r.id !== id) 
        })),
        setLoading: (loading) => set({ loading }),
        setError: (error) => set({ error }),
      }),
      { name: 'redaction-store' }
    ),
    { name: 'redaction-store' }
  )
);

interface DossierState {
  exports: DossierExport[];
  templates: DossierTemplate[];
  loading: boolean;
  error: string | null;
  setExports: (exports: DossierExport[]) => void;
  addExport: (exportItem: DossierExport) => void;
  removeExport: (id: string) => void;
  setTemplates: (templates: DossierTemplate[]) => void;
  setLoading: (loading: boolean) => void;
  setError: (error: string | null) => void;
}

interface DossierTemplate {
  id: string;
  name: string;
  description: string;
  format: string;
  handlebars_template: string;
  css: string | null;
  sections: DossierSection[];
}

interface DossierSection {
  id: string;
  title: string;
  section_type: string;
  template: string | null;
  order: number;
  required: boolean;
  condition: string | null;
}

export const useDossierStore = create<DossierState>()(
  devtools(
    (set) => ({
      exports: [],
      templates: [],
      loading: false,
      error: null,
      setExports: (exports) => set({ exports }),
      addExport: (exportItem) => set((state) => ({ exports: [...state.exports, exportItem] })),
      removeExport: (id) => set((state) => ({ 
        exports: state.exports.filter((e) => e.id !== id) 
      })),
      setTemplates: (templates) => set({ templates }),
      setLoading: (loading) => set({ loading }),
      setError: (error) => set({ error }),
    }),
    { name: 'dossier-store' }
  )
);

interface KeysState {
  keys: KeyRecord[];
  loading: boolean;
  error: string | null;
  setKeys: (keys: KeyRecord[]) => void;
  addKey: (key: KeyRecord) => void;
  removeKey: (id: string) => void;
  setLoading: (loading: boolean) => void;
  setError: (error: string | null) => void;
}

export const useKeysStore = create<KeysState>()(
  devtools(
    (set) => ({
      keys: [],
      loading: false,
      error: null,
      setKeys: (keys) => set({ keys }),
      addKey: (key) => set((state) => ({ keys: [...state.keys, key] })),
      removeKey: (id) => set((state) => ({ 
        keys: state.keys.filter((k) => k.id !== id) 
      })),
      setLoading: (loading) => set({ loading }),
      setError: (error) => set({ error }),
    }),
    { name: 'keys-store' }
  )
);

interface UIState {
  sidebarCollapsed: boolean;
  sidebarWidth: number;
  theme: 'dark' | 'light' | 'ascii';
  activeWorkspace: string;
  notifications: Notification[];
  updateAvailable: boolean;
  updateVersion: string | null;
  updateNotes: string | null;
  updateUrl: string | null;
  updateProgress: number | null;
  checkingForUpdate: boolean;
  setSidebarCollapsed: (collapsed: boolean) => void;
  setSidebarWidth: (width: number) => void;
  setTheme: (theme: 'dark' | 'light' | 'ascii') => void;
  setActiveWorkspace: (workspace: string) => void;
  addNotification: (notification: Omit<Notification, 'id' | 'read'> & { read?: boolean }) => void;
  markAllNotificationsRead: () => void;
  removeNotification: (id: string) => void;
  setUpdateAvailable: (available: boolean, version?: string, notes?: string, url?: string) => void;
  setUpdateProgress: (progress: number | null) => void;
  setCheckingForUpdate: (checking: boolean) => void;
  dismissUpdate: () => void;
}

export interface Notification {
  id: string;
  type: 'info' | 'success' | 'warning' | 'error';
  title: string;
  message?: string;
  duration?: number;
  read: boolean;
}

export const useUIStore = create<UIState>()(
  devtools(
    persist(
      (set) => ({
        sidebarCollapsed: false,
        sidebarWidth: 260,
        theme: 'light',
        activeWorkspace: 'evidence',
        notifications: [],
        updateAvailable: false,
        updateVersion: null,
        updateNotes: null,
        updateUrl: null,
        updateProgress: null,
        checkingForUpdate: false,
        setSidebarCollapsed: (collapsed) => set({ sidebarCollapsed: collapsed }),
        setSidebarWidth: (width) => set({ sidebarWidth: width }),
        setTheme: (theme) => set({ theme }),
        setActiveWorkspace: (workspace) => set({ activeWorkspace: workspace }),
        addNotification: (notification) => set((state) => ({
          notifications: [...state.notifications, { ...notification, read: notification.read ?? false, id: crypto.randomUUID() }]
        })),
        markAllNotificationsRead: () => set((state) => ({
          notifications: state.notifications.map((n) => ({ ...n, read: true }))
        })),
        removeNotification: (id) => set((state) => ({ 
          notifications: state.notifications.filter((n) => n.id !== id) 
        })),
        setUpdateAvailable: (available, version, notes, url) => set({
          updateAvailable: available,
          updateVersion: version ?? null,
          updateNotes: notes ?? null,
          updateUrl: url ?? null,
        }),
        setUpdateProgress: (progress) => set({ updateProgress: progress }),
        setCheckingForUpdate: (checking) => set({ checkingForUpdate: checking }),
        dismissUpdate: () => set({
          updateAvailable: false,
          updateVersion: null,
          updateNotes: null,
          updateUrl: null,
          updateProgress: null,
        }),
      }),
      { name: 'ui-store' }
    ),
    { name: 'ui-store' }
  )
);