import type { ReactNode } from 'react';
import { useUIStore } from '../../state';
import { AsciiDisplay } from './AsciiDisplay';

interface PageHeaderProps {
  /** Section number, e.g. "01" */
  index: string;
  /** Kicker label, e.g. "Evidence Workspace" */
  kicker: string;
  /** Display title (may contain line breaks) */
  title: ReactNode;
  /** Optional mono subtitle line */
  subtitle?: string;
}

/**
 * Editorial page header: numbered mono kicker with rule,
 * large Space Grotesk display title.
 * In the Ascii Art theme, string titles render as SVG segmented
 * lettering with the real text kept for assistive technology.
 */
export function PageHeader({ index, kicker, title, subtitle }: PageHeaderProps) {
  const { theme } = useUIStore();
  const asciiTitle = theme === 'ascii' && typeof title === 'string' ? title : null;
  return (
    <div className="page-header">
      <div className="page-kicker">
        <span>{index} / {kicker}</span>
        <span className="page-kicker-rule" aria-hidden="true" />
      </div>
      <h1 className="page-title">
        {asciiTitle ? (
          <>
            <span className="sr-only">{asciiTitle}</span>
            <AsciiDisplay text={asciiTitle} height={40} />
          </>
        ) : title}
      </h1>
      {subtitle && <p className="page-subtitle">{subtitle}</p>}
    </div>
  );
}
