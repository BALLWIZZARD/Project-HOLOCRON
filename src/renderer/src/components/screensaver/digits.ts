export type CellKind = 'V' | 'H' | 'TL' | 'TR' | 'BL' | 'BR' | 'DOT' | null;

export const CELL_ANGLES: Record<string, [number, number]> = {
  V: [0, 180],
  H: [90, 270],
  TL: [0, 90],
  TR: [0, 270],
  BL: [180, 90],
  BR: [180, 270],
  DOT: [0, 0],
};

const DIGITS: Record<string, CellKind[][]> = {
  0: [
    ['TL', 'H', 'H', 'TR'],
    ['V', null, null, 'V'],
    ['V', null, null, 'V'],
    ['V', null, null, 'V'],
    ['V', null, null, 'V'],
    ['BL', 'H', 'H', 'BR'],
  ],
  1: [
    [null, null, null, 'V'],
    [null, null, null, 'V'],
    [null, null, null, 'V'],
    [null, null, null, 'V'],
    [null, null, null, 'V'],
    [null, null, null, 'V'],
  ],
  2: [
    ['TL', 'H', 'H', 'TR'],
    [null, null, null, 'V'],
    [null, 'H', 'H', null],
    ['V', null, null, null],
    ['V', null, null, null],
    ['BL', 'H', 'H', 'BR'],
  ],
  3: [
    ['TL', 'H', 'H', 'TR'],
    [null, null, null, 'V'],
    [null, 'H', 'H', null],
    [null, null, null, 'V'],
    [null, null, null, 'V'],
    ['BL', 'H', 'H', 'BR'],
  ],
  4: [
    [null, null, null, 'TR'],
    ['V', null, 'V', null],
    ['BL', 'H', 'H', null],
    [null, null, null, 'V'],
    [null, null, null, 'V'],
    [null, null, null, 'V'],
  ],
  5: [
    ['TL', 'H', 'H', 'TR'],
    ['V', null, null, null],
    ['V', null, null, null],
    [null, 'H', 'H', null],
    [null, null, null, 'V'],
    ['BL', 'H', 'H', 'BR'],
  ],
  6: [
    ['TL', 'H', 'H', 'TR'],
    ['V', null, null, 'V'],
    ['V', null, null, 'V'],
    [null, 'H', 'H', null],
    ['V', null, null, 'V'],
    ['BL', 'H', 'H', 'BR'],
  ],
  7: [
    ['TL', 'H', 'H', 'TR'],
    [null, null, null, 'V'],
    [null, null, null, 'V'],
    [null, null, null, 'V'],
    [null, null, null, 'V'],
    [null, null, null, 'V'],
  ],
  8: [
    ['TL', 'H', 'H', 'TR'],
    ['V', null, null, 'V'],
    [null, 'H', 'H', null],
    ['V', null, null, 'V'],
    ['V', null, null, 'V'],
    ['BL', 'H', 'H', 'BR'],
  ],
  9: [
    ['TL', 'H', 'H', 'TR'],
    ['V', null, null, 'V'],
    [null, 'H', 'H', null],
    [null, null, null, 'V'],
    [null, null, null, 'V'],
    ['BL', 'H', 'H', 'BR'],
  ],
};

const COLON: CellKind[][] = [
  [null, 'DOT', null],
  [null, null, null],
  [null, 'DOT', null],
  [null, null, null],
  [null, null, null],
  [null, null, null],
];

const DIGIT_COLS = 4;
const DIGIT_ROWS = 6;
const GAP_COLS = 3;

export function buildDigitGrid(time: { h: number; m: number; s: number }): CellKind[][] {
  const pad = (n: number): string => String(n).padStart(2, '0');
  const digits = `${pad(time.h)}${pad(time.m)}${pad(time.s)}`;
  const grid: CellKind[][] = [];
  const separatorPos = [2, 5];

  let col = 0;
  for (let i = 0; i < digits.length; i++) {
    const digit = DIGITS[digits[i]];
    for (let r = 0; r < DIGIT_ROWS; r++) {
      if (!grid[r]) grid[r] = [];
      for (let c = 0; c < DIGIT_COLS; c++) {
        grid[r][col + c] = digit[r][c] ?? null;
      }
    }
    col += DIGIT_COLS;
    if (separatorPos.includes(i + 1)) {
      for (let r = 0; r < DIGIT_ROWS; r++) {
        if (!grid[r]) grid[r] = [];
        for (let c = 0; c < GAP_COLS; c++) {
          grid[r][col + c] = COLON[r]?.[c] ?? null;
        }
      }
      col += GAP_COLS;
    }
  }
  return grid;
}

export function targetAnglesFor(kind: CellKind | null): [number, number] {
  if (!kind) return [0, 0];
  return CELL_ANGLES[kind];
}

export { DIGIT_ROWS, DIGIT_COLS, GAP_COLS };
