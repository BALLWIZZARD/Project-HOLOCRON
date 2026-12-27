import { useEffect } from 'react';
import {
  FolderTree,
  GitBranch,
  Shield,
  FileCheck,
  FileText,
  Settings,
  ChevronLeft,
  ChevronRight,
  Home,
} from 'lucide-react';
import { useUIStore } from '../state';
import { useHotkeys } from 'react-hotkeys-hook';
import { NavLink, useLocation, useNavigate } from 'react-router-dom';
import clsx from 'clsx';
import holocronLogo from '../assets/holocron-logo.png';

const workspaces = [
  { id: 'home', num: '00', label: 'HOME', fullLabel: 'Home', icon: Home, shortcut: '0' },
  { id: 'evidence', num: '01', label: 'WORKSPACE', fullLabel: 'Workspace / Evidence', icon: FolderTree, shortcut: '1' },
  { id: 'timeline', num: '02', label: 'TIMELINE', fullLabel: 'Timeline & Gaps', icon: GitBranch, shortcut: '2' },
  { id: 'redaction', num: '03', label: 'REDACTOR', fullLabel: 'Privacy Redactor', icon: Shield, shortcut: '3' },
  { id: 'dossier', num: '04', label: 'EXPORT', fullLabel: 'Export Dossier', icon: FileText, shortcut: '4' },
  { id: 'verify', num: '05', label: 'VERIFY', fullLabel: 'Verify Integrity', icon: FileCheck, shortcut: '5' },
  { id: 'settings', num: '06', label: 'SETTINGS', fullLabel: 'Settings', icon: Settings, shortcut: ',' },
];

export function Sidebar() {
  const { sidebarCollapsed, setSidebarCollapsed, activeWorkspace, setActiveWorkspace } = useUIStore();
  const location = useLocation();
  const navigate = useNavigate();

  useHotkeys('ctrl+b', () => setSidebarCollapsed(!sidebarCollapsed));
  useHotkeys('alt+0', () => navigate('/home'));
  useHotkeys('alt+1', () => navigate('/evidence'));
  useHotkeys('alt+2', () => navigate('/timeline'));
  useHotkeys('alt+3', () => navigate('/redaction'));
  useHotkeys('alt+4', () => navigate('/dossier'));
  useHotkeys('alt+5', () => navigate('/verify'));
  useHotkeys('ctrl+,', () => navigate('/settings'));

  useEffect(() => {
    const path = location.pathname.slice(1) || 'home';
    const workspace = workspaces.find(w => w.id === path);
    if (workspace) setActiveWorkspace(workspace.id);
    else setActiveWorkspace('home');
  }, [location, setActiveWorkspace]);

  const toggleCollapse = () => setSidebarCollapsed(!sidebarCollapsed);

  return (
    <aside
      className={clsx('sidebar', { collapsed: sidebarCollapsed })}
      role="navigation"
      aria-label="Main navigation"
    >
      <div className="sidebar-header">
        <div className="sidebar-brand-row">
          <img
            className="sidebar-logo"
            src={holocronLogo}
            alt="Project Holocron logo"
            width={40}
            height={40}
            draggable={false}
          />
          {!sidebarCollapsed && (
            <div className="sidebar-brand">
              <span className="sidebar-brand-name">PROJECT</span>
              <span className="sidebar-brand-name">HOLOCRON</span>
              <span className="sidebar-brand-tagline">
                Preserving Evidence.
                <br />
                Protecting Truth.
              </span>
            </div>
          )}
        </div>
        <button
          type="button"
          className="sidebar-toggle"
          onClick={toggleCollapse}
          title={sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
          aria-label={sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
          aria-expanded={!sidebarCollapsed}
        >
          {sidebarCollapsed ? <ChevronRight aria-hidden="true" /> : <ChevronLeft aria-hidden="true" />}
        </button>
      </div>

      <nav className="sidebar-nav" role="menu">
        {workspaces.map(({ id, num, label, fullLabel, icon: Icon, shortcut }) => {
          const isActive = activeWorkspace === id;
          return (
            <NavLink
              key={id}
              to={`/${id}`}
              className={({ isActive: active }) => clsx(
                'sidebar-nav-item',
                { active, collapsed: sidebarCollapsed }
              )}
              role="menuitem"
              aria-current={isActive ? 'page' : undefined}
              aria-label={sidebarCollapsed ? fullLabel : undefined}
              title={sidebarCollapsed ? fullLabel : undefined}
            >
              <Icon
                className="sidebar-nav-icon"
                size={sidebarCollapsed ? 24 : 22}
                strokeWidth={1.75}
                aria-hidden="true"
              />
              {!sidebarCollapsed && (
                <>
                  <span className="sidebar-nav-num">{num}</span>
                  <span className="sidebar-nav-label">{label}</span>
                  <kbd className="sidebar-nav-shortcut">{shortcut}</kbd>
                </>
              )}
            </NavLink>
          );
        })}
      </nav>

      <div className="sidebar-footer">
        {!sidebarCollapsed && (
          <>
            <div className="sidebar-status">
              <span>SYS.STATUS — OFFLINE</span>
              <span>STORAGE — LOCAL</span>
            </div>
            <div className="sidebar-footer-hint">
              Press <kbd className="sidebar-nav-shortcut">Ctrl+B</kbd> to toggle sidebar
            </div>
          </>
        )}
      </div>
    </aside>
  );
}
