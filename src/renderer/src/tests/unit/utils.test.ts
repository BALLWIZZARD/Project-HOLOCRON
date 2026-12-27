import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { cn, formatBytes, formatDate, formatDateTime, formatRelativeTime, truncate, getMimeIcon, getCategoryFromMime, generateId, debounce, throttle } from '../../utils/index';

describe('utils/index', () => {
  beforeEach(() => { vi.useFakeTimers(); });
  afterEach(() => { vi.useRealTimers(); });

  it('cn merges conflicting tailwind classes', () => {
    expect(cn('p-2', false && 'x', 'p-4')).toBe('p-4');
  });
  it('formatBytes scales units', () => {
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(2048)).toBe('2 KB');
    expect(formatBytes(1024 * 1024)).toBe('1 MB');
  });
  it('formatDate/formatDateTime produce localized strings', () => {
    expect(formatDate('2024-01-02T00:00:00Z')).toContain('2024');
    expect(formatDateTime(new Date('2024-01-02T03:04:05Z'))).toContain('2024');
  });
  it('formatRelativeTime buckets', () => {
    vi.setSystemTime(new Date('2024-01-10T12:00:00Z'));
    expect(formatRelativeTime('2024-01-10T11:59:30Z')).toBe('just now');
    expect(formatRelativeTime('2024-01-10T11:30:00Z')).toBe('30m ago');
    expect(formatRelativeTime('2024-01-10T10:00:00Z')).toBe('2h ago');
    expect(formatRelativeTime('2024-01-09T12:00:00Z')).toBe('1d ago');
    expect(formatRelativeTime('2023-01-01T00:00:00Z')).toContain('2023');
  });
  it('truncate shortens only when needed', () => {
    expect(truncate('short', 10)).toBe('short');
    expect(truncate('a'.repeat(20), 10)).toBe(`${'a'.repeat(7)}...`);
  });
  it('mime helpers classify common types', () => {
    expect(getMimeIcon('image/png')).toBe('image');
    expect(getMimeIcon('video/mp4')).toBe('video');
    expect(getMimeIcon('application/pdf')).toBe('file-text');
    expect(getMimeIcon('application/zip')).toBe('archive');
    expect(getMimeIcon('application/octet-stream')).toBe('file');
    expect(getCategoryFromMime('image/png')).toBe('Image');
    expect(getCategoryFromMime('application/pdf')).toBe('Document');
    expect(getCategoryFromMime('application/x-sqlite3')).toBe('Database');
    expect(getCategoryFromMime('text/plain')).toBe('Document');
    expect(getCategoryFromMime('application/octet-stream')).toBe('Other');
    expect(getCategoryFromMime('audio/mpeg')).toBe('Audio');
    expect(getCategoryFromMime('application/zip')).toBe('Archive');
    expect(getMimeIcon('audio/mpeg')).toBe('music');
  });
  it('generateId returns uuid-like strings', () => {
    expect(generateId()).toMatch(/^[0-9a-f-]{36}$/);
  });
  it('debounce delays and collapses calls', () => {
    const fn = vi.fn();
    const d = debounce(fn, 100);
    d(); d(); d();
    expect(fn).not.toHaveBeenCalled();
    vi.advanceTimersByTime(100);
    expect(fn).toHaveBeenCalledTimes(1);
  });
  it('throttle fires immediately then suppresses until window passes', () => {
    const fn = vi.fn();
    const t = throttle(fn, 100);
    t(); t();
    expect(fn).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(100);
    t();
    expect(fn).toHaveBeenCalledTimes(2);
  });
});
