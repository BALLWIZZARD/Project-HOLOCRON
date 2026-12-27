import { useCallback, useEffect, useRef, useState } from 'react';
import { ClockOfClocks } from './ClockOfClocks';

const DEFAULT_IDLE_TIMEOUT = 2 * 60 * 1000;

interface ScreensaverProps {
  children: React.ReactNode;
  idleTimeout?: number;
  handColor?: string;
  morph?: boolean;
}

export function Screensaver({ children, idleTimeout = DEFAULT_IDLE_TIMEOUT, handColor, morph }: ScreensaverProps) {
  const [isActive, setIsActive] = useState(false);
  const lastActivityRef = useRef(Date.now());
  const timerRef = useRef<number | null>(null);
  const timeoutRef = useRef(idleTimeout);

  const exit = useCallback(() => {
    setIsActive(false);
    lastActivityRef.current = Date.now();
  }, []);

  const wake = useCallback(() => {
    if (isActive) {
      setIsActive(false);
    }
    lastActivityRef.current = Date.now();
  }, [isActive]);

  const startChecking = useCallback(() => {
    if (timerRef.current) clearInterval(timerRef.current);
    timerRef.current = window.setInterval(() => {
      if (!isActive && Date.now() - lastActivityRef.current >= timeoutRef.current) {
        setIsActive(true);
      }
    }, 1000);
  }, [isActive]);

  const bind = useCallback(() => {
    const events = ['mousemove', 'keydown', 'mousedown', 'touchstart', 'scroll'];
    events.forEach((e) => window.addEventListener(e, wake, true));
    return () => {
      events.forEach((e) => window.removeEventListener(e, wake, true));
    };
  }, [wake]);

  useEffect(() => {
    const unbind = bind();
    startChecking();
    return () => {
      if (timerRef.current) clearInterval(timerRef.current);
      unbind();
    };
  }, [bind, startChecking]);

  useEffect(() => {
    timeoutRef.current = idleTimeout;
  }, [idleTimeout]);

  return (
    <div className="screensaver-container" style={{ position: 'relative', width: '100%', height: '100%' }}>
      {children}
      {isActive && (
        <div className="screensaver-overlay" onClick={exit}>
          <div className="screensaver-hint">Move mouse or press any key to exit</div>
          <ClockOfClocks isActive={true} onExit={exit} handColor={handColor} morph={morph} />
          <div className="screensaver-control-bar">
            <button type="button" onClick={(e) => { e.stopPropagation(); exit(); }}>Exit</button>
          </div>
        </div>
      )}
    </div>
  );
}
