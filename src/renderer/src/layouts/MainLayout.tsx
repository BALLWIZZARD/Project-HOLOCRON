import type { CSSProperties, ReactNode } from 'react';
import { Sidebar } from './Sidebar';
import { Header } from './Header';
import { Footer } from './Footer';
import { useUIStore } from '../state';

interface MainLayoutProps {
  children: ReactNode;
}

export function MainLayout({ children }: MainLayoutProps) {
  const { sidebarCollapsed, sidebarWidth } = useUIStore();

  return (
    <div
      className={`layout${sidebarCollapsed ? ' sidebar-collapsed' : ''}`}
      data-sidebar-collapsed={sidebarCollapsed}
      style={{ '--sidebar-width': `${sidebarWidth}px` } as CSSProperties}
    >
      <Sidebar />
      <main className="layout-main">
        <Header />
        <div className="layout-content">{children}</div>
        <Footer />
      </main>
    </div>
  );
}