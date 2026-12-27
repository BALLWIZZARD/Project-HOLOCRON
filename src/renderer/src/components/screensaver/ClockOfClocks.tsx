import { useCallback, useEffect, useRef, useState } from 'react';
import { ClockCell } from './ClockCell';
import { buildDigitGrid, targetAnglesFor } from './digits';
import type { CellKind } from './digits';

interface CellAngle {
  hour: number;
  minute: number;
}

interface ClockOfClocksProps {
  isActive: boolean;
  onExit: () => void;
  morph?: boolean;
  handColor?: string;
  cellSize?: number;
}

export function ClockOfClocks({ isActive, onExit, morph = false, handColor = '#F4F1EA', cellSize = 44 }: ClockOfClocksProps) {
  const [grid, setGrid] = useState<CellKind[][]>([]);
  const anglesRef = useRef<CellAngle[][]>([]);
  const renderRef = useRef(0);
  const [, forceRender] = useState(0);
  const rafRef = useRef<number | null>(null);
  const timeRef = useRef({ h: 0, m: 0, s: 0 });
  const gap = 10;

  const now = () => {
    const d = new Date();
    return { h: d.getHours(), m: d.getMinutes(), s: d.getSeconds() };
  };

  const initializeAngles = useCallback((g: CellKind[][]) => {
    const next: CellAngle[][] = g.map((row) => row.map(() => ({ hour: 0, minute: 0 })));
    anglesRef.current = next;
  }, []);

  const step = useCallback(() => {
    let changed = false;
    const next: CellAngle[][] = anglesRef.current.map((row, r) =>
      row.map((cell, c) => {
        const kind = grid[r]?.[c];
        const [th, tm] = targetAnglesFor(kind);
        let h = cell.hour;
        let m = cell.minute;
        const hDiff = ((th - h + 540) % 360) - 180;
        const mDiff = ((tm - m + 540) % 360) - 180;
        const stepAmt = 1.8;
        if (Math.abs(hDiff) > 0.5) {
          h += Math.sign(hDiff) * Math.min(stepAmt, Math.abs(hDiff));
          changed = true;
        }
        if (Math.abs(mDiff) > 0.5) {
          m += Math.sign(mDiff) * Math.min(stepAmt, Math.abs(mDiff));
          changed = true;
        }
        return { hour: h, minute: m };
      })
    );
    anglesRef.current = next;
    if (changed) {
      renderRef.current += 1;
      forceRender(renderRef.current);
    }
    rafRef.current = requestAnimationFrame(step);
  }, [grid]);

  useEffect(() => {
    if (!isActive) {
      if (rafRef.current) cancelAnimationFrame(rafRef.current);
      return;
    }
    const g = buildDigitGrid(now());
    setGrid(g);
    initializeAngles(g);
    rafRef.current = requestAnimationFrame(step);
    return () => {
      if (rafRef.current) cancelAnimationFrame(rafRef.current);
    };
  }, [isActive, step, initializeAngles]);

  useEffect(() => {
    const timer = setInterval(() => {
      const t = now();
      if (t.h !== timeRef.current.h || t.m !== timeRef.current.m || t.s !== timeRef.current.s) {
        timeRef.current = t;
        const g = buildDigitGrid(t);
        setGrid(g);
      }
    }, 1000);
    return () => clearInterval(timer);
  }, []);

  const handleClick = () => onExit();

  const totalCols = grid[0]?.length ?? 0;
  const totalRows = grid.length ?? 0;
  const wrapperW = totalCols * (cellSize + gap) - gap;
  const wrapperH = totalRows * (cellSize + gap) - gap;

  return (
    <div
      className="screensaver-root"
      onClick={handleClick}
      style={{ width: `${wrapperW}px`, height: `${wrapperH}px` }}
    >
      {grid.map((row, r) => (
        <div key={r} className="clock-row" style={{ gap: `${gap}px` }}>
          {row.map((kind, c) => {
            const cell = anglesRef.current[r]?.[c] ?? { hour: 0, minute: 0 };
            return (
              <ClockCell
                key={c}
                kind={kind}
                hourAngle={cell.hour}
                minuteAngle={cell.minute}
                size={cellSize}
                morph={morph}
                handColor={handColor}
              />
            );
          })}
        </div>
      ))}
    </div>
  );
}
