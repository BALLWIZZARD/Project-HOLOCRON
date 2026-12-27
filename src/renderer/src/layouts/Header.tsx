import { Sun, Moon, Bell, HelpCircle, ChevronDown, User, FolderTree, Plus, Check, Settings, X, Terminal } from 'lucide-react';
import { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { useUIStore } from '../state';
import { useProject } from '../hooks';
import { useHotkeys } from 'react-hotkeys-hook';
import { Modal } from '../components/common/Modal';
import clsx from 'clsx';

export function Header() {
  const { theme, setTheme, notifications, removeNotification, markAllNotificationsRead } = useUIStore();
  const { activeProject, projects, switchProject } = useProject();
  const [showNotifications, setShowNotifications] = useState(false);
  const [showUserMenu, setShowUserMenu] = useState(false);
  const [showProjectMenu, setShowProjectMenu] = useState(false);
  const [showHelp, setShowHelp] = useState(false);
  const navigate = useNavigate();

  const cycleTheme = () => setTheme(theme === 'light' ? 'dark' : theme === 'dark' ? 'ascii' : 'light');

  useHotkeys('ctrl+shift+d', cycleTheme);

  const unreadCount = notifications.filter(n => !n.read).length;

  return (
    <header className="layout-header" role="banner">
      <div className="flex items-center gap-4">
        <h1 className="text-xl font-bold text-text-primary hidden sm:block">
          {activeProject?.name || 'Project Holocron'}
        </h1>
      </div>

      <div className="flex items-center gap-2">
        {/* Project Switcher */}
        <div className="relative">
          <button
            className="btn btn-ghost px-3 py-2"
            onClick={() => setShowProjectMenu(!showProjectMenu)}
            aria-haspopup="true"
            aria-expanded={showProjectMenu}
          >
            <div className="flex items-center gap-2">
              <span className="text-sm font-medium text-text-primary truncate max-w-[150px]">
                {activeProject?.name || 'Select Project'}
              </span>
              <ChevronDown className="w-4 h-4 text-text-tertiary" />
            </div>
          </button>
          
          {showProjectMenu && (
            <div className="dropdown-menu absolute right-0 mt-1 min-w-[200px]">
              {projects.map(project => (
                <button
                  key={project.id}
                  className="dropdown-item w-full justify-start"
                  onClick={() => { switchProject(project.id); setShowProjectMenu(false); }}
                >
                  <FolderTree className="w-4 h-4" />
                  <span>{project.name}</span>
                  {activeProject?.id === project.id && (
                    <Check className="w-4 h-4 text-accent-primary ml-auto" />
                  )}
                </button>
              ))}
              <div className="dropdown-divider" />
              <button className="dropdown-item w-full justify-start" onClick={() => setShowProjectMenu(false)}>
                <Plus className="w-4 h-4" />
                <span>New Project</span>
              </button>
            </div>
          )}
        </div>

        <span className="header-status-ascii">SYS: READY</span>
        <span className="header-status-ascii">MODE: OFFLINE</span>

        {/* Theme Toggle */}
        <button
          className="btn btn-ghost btn-icon"
          onClick={cycleTheme}
          aria-label={theme === 'light' ? 'Switch to dark mode' : theme === 'dark' ? 'Switch to Ascii Art theme' : 'Switch to light mode'}
        >
          {theme === 'dark' ? <Sun className="w-5 h-5" /> : theme === 'ascii' ? <Terminal className="w-5 h-5" /> : <Moon className="w-5 h-5" />}
        </button>

        {/* Notifications */}
        <div className="relative">
          <button
            className="btn btn-ghost btn-icon relative"
            onClick={() => { if (!showNotifications) markAllNotificationsRead(); setShowNotifications(!showNotifications); }}
            aria-label={`Notifications${unreadCount > 0 ? `, ${unreadCount} unread` : ''}`}
          >
            <Bell className="w-5 h-5" />
            {unreadCount > 0 && (
              <span className="absolute -top-1 -right-1 w-5 h-5 rounded-full bg-error text-xs font-bold flex items-center justify-center text-white">
                {unreadCount > 9 ? '9+' : unreadCount}
              </span>
            )}
          </button>

          {showNotifications && (
            <div className="absolute right-0 mt-2 w-80 bg-bg-secondary border border-border-primary rounded-lg shadow-xl z-popover">
              <div className="p-3 border-b border-border-primary flex items-center justify-between">
                <h3 className="font-semibold">Notifications</h3>
                {notifications.length > 0 && (
                  <button className="text-xs text-accent-primary hover:underline" onClick={() => notifications.forEach(n => removeNotification(n.id))}>
                    Clear all
                  </button>
                )}
              </div>
              <div className="max-h-96 overflow-y-auto">
                {notifications.length === 0 ? (
                  <div className="p-6 text-center text-text-tertiary">No notifications</div>
                ) : (
                  notifications.map(notification => (
                    <div 
                      key={notification.id} 
                      className={clsx('p-3 border-b border-border-primary', { 'bg-accent-muted/50': !notification.read })}
                    >
                      <div className="flex items-start gap-2">
                        <div className={clsx('w-2 h-2 rounded-full mt-1.5 flex-shrink-0', {
                          'bg-success': notification.type === 'success',
                          'bg-error': notification.type === 'error',
                          'bg-warning': notification.type === 'warning',
                          'bg-info': notification.type === 'info',
                        })} />
                        <div className="flex-1 min-w-0">
                          <p className="text-sm font-medium text-text-primary">{notification.title}</p>
                          {notification.message && (
                            <p className="text-xs text-text-secondary mt-0.5">{notification.message}</p>
                          )}
                        </div>
                        <button 
                          className="text-text-tertiary hover:text-text-primary"
                          onClick={() => removeNotification(notification.id)}
                        >
                          <X className="w-4 h-4" />
                        </button>
                      </div>
                    </div>
                  )))
                }
              </div>
            </div>
          )}
        </div>

        {/* User Menu */}
        <div className="relative">
          <button
            className="btn btn-ghost px-3 py-2"
            onClick={() => setShowUserMenu(!showUserMenu)}
            aria-haspopup="true"
            aria-expanded={showUserMenu}
          >
            <div className="flex items-center gap-2">
              <div className="w-8 h-8 rounded-full bg-accent-primary flex items-center justify-center">
                <User className="w-4 h-4 text-bg-primary" />
              </div>
              <span className="hidden md:block text-sm font-medium text-text-primary">User</span>
              <ChevronDown className="w-4 h-4 text-text-tertiary hidden md:block" />
            </div>
          </button>

          {showUserMenu && (
            <div className="dropdown-menu absolute right-0 mt-1 min-w-[180px]">
              <button className="dropdown-item w-full justify-start" onClick={() => { setShowUserMenu(false); navigate('/settings'); }}>
                <Settings className="w-4 h-4" />
                <span>Settings</span>
              </button>
              <button className="dropdown-item w-full justify-start" onClick={() => { setShowUserMenu(false); setShowHelp(true); }}>
                <HelpCircle className="w-4 h-4" />
                <span>Help & Documentation</span>
              </button>
            </div>
          )}
        </div>
      </div>
      <Modal isOpen={showHelp} onClose={() => setShowHelp(false)} title="Help & Keyboard Shortcuts">
        <div className="space-y-4 text-sm">
          <div>
            <h3 className="font-semibold mb-2">Keyboard shortcuts</h3>
            <ul className="space-y-1 text-text-secondary">
              <li><strong>Ctrl+B</strong> — Toggle sidebar</li>
              <li><strong>Ctrl+Shift+D</strong> — Cycle theme (light / dark / Ascii Art)</li>
              <li><strong>Alt+1</strong> — Evidence workspace</li>
              <li><strong>Alt+2</strong> — Timeline</li>
              <li><strong>Alt+3</strong> — Privacy redactor</li>
              <li><strong>Alt+4</strong> — Export dossier</li>
              <li><strong>Alt+5</strong> — Verify integrity</li>
              <li><strong>Ctrl+,</strong> — Settings</li>
            </ul>
          </div>
          <div>
            <h3 className="font-semibold mb-2">About Project Holocron</h3>
            <p className="text-text-secondary">
              Preserving Evidence. Protecting Truth. Project Holocron is an offline-first
              evidence verification system: hashing, signing, sealing, timeline, readiness
              checks, redaction, and dossier export all run locally with no server required.
            </p>
          </div>
        </div>
        <div className="modal-footer">
          <button type="button" className="btn btn-primary" onClick={() => setShowHelp(false)}>Close</button>
        </div>
      </Modal>
    </header>
  );
}