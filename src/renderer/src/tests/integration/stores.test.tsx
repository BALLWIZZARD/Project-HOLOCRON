import { describe, it, expect, vi, beforeEach } from 'vitest';
import { render, screen, renderHook, act } from '@testing-library/react';
import { Dashboard } from '../../pages/Dashboard';
import { useEvidenceStore, useProjectStore, useUIStore } from '../../state';

vi.mock('../../hooks', () => ({
  useEvidence: () => ({
    items: [], loading: false, error: null,
    loadEvidence: vi.fn(), addEvidence: vi.fn(), removeEvidence: vi.fn(), computeHash: vi.fn(),
    selectedIds: [], setSelected: vi.fn(), toggleSelect: vi.fn(), clearSelection: vi.fn(),
  }),
  useProject: () => ({
    projects: [], activeProject: { id: 'p1', name: 'Test Project' }, loading: false, error: null,
    loadProjects: vi.fn(), createProject: vi.fn(), switchProject: vi.fn(),
  }),
  useUIStore: () => ({ addNotification: vi.fn() }),
}));

vi.mock('react-router-dom', () => ({ Link: ({ children }: any) => <span>{children}</span> }));

describe('Dashboard Integration', () => {
  beforeEach(() => { vi.clearAllMocks(); });
  it('renders dashboard with empty state when no evidence', () => {
    render(<Dashboard />);
    expect(screen.getByText('Dashboard')).toBeInTheDocument();
    expect(screen.getByText('No evidence yet')).toBeInTheDocument();
  });
  it('shows stats cards', () => {
    render(<Dashboard />);
    expect(screen.getByText('Total Evidence')).toBeInTheDocument();
    expect(screen.getByText('Hashed')).toBeInTheDocument();
    expect(screen.getByText('Signed')).toBeInTheDocument();
    expect(screen.getByText('Redacted')).toBeInTheDocument();
  });
});

describe('State Stores', () => {
  beforeEach(() => {
    useEvidenceStore.setState({ items: [], selectedIds: [] });
    useProjectStore.setState({ activeProject: null } as any);
    useUIStore.setState({ theme: 'dark' } as any);
  });
  it('evidence store manages items correctly', () => {
    const { result } = renderHook(() => useEvidenceStore());
    expect(result.current.items).toEqual([]);
    act(() => { result.current.setItems([{ id: '1', name: 'test.txt' } as any]); });
    expect(result.current.items).toHaveLength(1);
    expect(result.current.items[0].name).toBe('test.txt');
  });
  it('project store manages active project', () => {
    const { result } = renderHook(() => useProjectStore());
    expect(result.current.activeProject).toBeNull();
    act(() => { result.current.setActiveProject({ id: '1', name: 'Test Project' } as any); });
    expect(result.current.activeProject?.name).toBe('Test Project');
  });
  it('ui store manages theme', () => {
    const { result } = renderHook(() => useUIStore());
    expect(result.current.theme).toBe('dark');
    act(() => { result.current.setTheme('light'); });
    expect(result.current.theme).toBe('light');
  });
});
