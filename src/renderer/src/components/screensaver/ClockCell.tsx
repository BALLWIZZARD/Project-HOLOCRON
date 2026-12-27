import type { CellKind } from './digits';

interface ClockCellProps {
  kind: CellKind;
  hourAngle: number;
  minuteAngle: number;
  size?: number;
  morph?: boolean;
  handColor?: string;
}

export function ClockCell({ kind, hourAngle, minuteAngle, size = 44, morph = false, handColor = '#F4F1EA' }: ClockCellProps) {
  const rotateCSS = (angle: number) => `rotate(${angle - 90}deg)`;
  const handThickness = morph ? 5 : 3;
  const handLength = '46%';
  const active = kind !== null;

  const cellStyle: Record<string, string | number> = {
    width: `${size}px`,
    height: `${size}px`,
    '--hour-rot': rotateCSS(hourAngle),
    '--minute-rot': rotateCSS(minuteAngle),
    '--hand-thickness': `${handThickness}px`,
    '--hand-color': handColor,
    '--morph-radius': morph ? '50%' : '0%',
    opacity: active ? 1 : 0.15,
  };

  const handStyle: Record<string, string | number> = {
    height: handLength,
    width: `var(--hand-thickness)`,
    background: `var(--hand-color)`,
    borderRadius: `var(--morph-radius)`,
  };

  return (
    <div
      className={['clock-cell', active ? 'clock-cell-active' : ''].join(' ')}
      style={cellStyle as React.CSSProperties}
    >
      <div className="clock-face" />
      {active && (
        <>
          <div
            className="clock-hand hour"
            style={{ ...handStyle, transform: `var(--hour-rot)` } as React.CSSProperties}
          />
          <div
            className="clock-hand minute"
            style={{ ...handStyle, transform: `var(--minute-rot)`, opacity: '0.85' } as React.CSSProperties}
          />
        </>
      )}
      <div className="clock-center" />
    </div>
  );
}
