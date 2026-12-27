import { useEffect } from 'react';
import { Routes, Route, Navigate } from 'react-router-dom';
import { check } from '@tauri-apps/plugin-updater';
import { useUIStore } from './state';
import { useProject } from './hooks';
import { projectApi } from './api';
import { MainLayout as Layout } from './layouts/MainLayout';
import { Dashboard } from './pages/Dashboard';
import { Home } from './pages/Home';
import { EvidenceWorkspace } from './pages/EvidenceWorkspace';
import { TimelineWorkspace } from './pages/TimelineWorkspace';
import { GapsWorkspace } from './pages/GapsWorkspace';
import { RedactionWorkspace } from './pages/RedactionWorkspace';
import { VerifyWorkspace } from './pages/VerifyWorkspace';
import { DossierWorkspace } from './pages/DossierWorkspace';
import { SettingsPage } from './pages/Settings';
import { Screensaver } from './components/screensaver';

function App() {
  const { theme, notifications, removeNotification, setUpdateAvailable } = useUIStore();
  const { loadProjects, activeProject } = useProject();

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', theme);
  }, [theme]);

  useEffect(() => {
    loadProjects();
  }, [loadProjects]);

  useEffect(() => {
    if (activeProject) {
      projectApi.setActive(activeProject.id).catch(console.error);
    }
  }, [activeProject]);

  // Silent background update check on startup (no UI notification unless update found)
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const result = await check();
        if (result && !cancelled) {
          setUpdateAvailable(true, result.version, result.body ?? undefined, undefined);
        }
      } catch {
        // Silent failure: offline or network issues are not user-facing
      }
    })();
    return () => { cancelled = true; };
  }, [setUpdateAvailable]);

  // Auto-dismiss notifications
  useEffect(() => {
    const timers = notifications.map((notification) => {
      if (notification.duration !== 0) {
        return setTimeout(() => removeNotification(notification.id), notification.duration || 5000);
      }
      return null;
    });
    return () => timers.forEach((t) => t && clearTimeout(t));
  }, [notifications, removeNotification]);

  return (
    <Layout>
      <Screensaver idleTimeout={120000} handColor="#F4F1EA" morph={false}>
        <Routes>
          <Route path="/" element={<Navigate to="/home" replace />} />
          <Route path="/home" element={<Home />} />
          <Route path="/dashboard" element={<Dashboard />} />
          <Route path="/evidence" element={<EvidenceWorkspace />} />
          <Route path="/timeline" element={<TimelineWorkspace />} />
          <Route path="/gaps" element={<GapsWorkspace />} />
          <Route path="/redaction" element={<RedactionWorkspace />} />
          <Route path="/verify" element={<VerifyWorkspace />} />
          <Route path="/dossier" element={<DossierWorkspace />} />
          <Route path="/settings" element={<SettingsPage />} />
        </Routes>
      </Screensaver>
    </Layout>
  );
}

export default App;