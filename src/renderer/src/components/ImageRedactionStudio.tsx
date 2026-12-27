import {
  MousePointer2, Square, Droplets, Eraser, Hand, Undo2, Redo2, Trash2, Copy,
  Download, FolderOpen, ShieldCheck, ZoomIn, ZoomOut, Maximize, Loader2,
  Image as ImageIcon, Check,
} from 'lucide-react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import clsx from 'clsx';
import { evidenceApi } from '../api';
import { useRedaction } from '../hooks';
import { useUIStore } from '../state';
import type { EvidenceItem } from '../types';
import type { ApplyImageRedactionResponse, ImageRedactionMode, ImageRedactionRect } from '../types/redaction';

/**
 * Privacy Redaction Studio — 100% local canvas image editor.
 * Rectangles are normalized (0..=1) so they are resolution independent.
 * Preview and export share renderScene(), so what you see is what exports.
 * Export persists a brand-new evidence item; the original is never modified.
 */

type Tool = 'select' | 'black' | 'blur' | 'remove' | 'pan';
type Handle = 'nw' | 'n' | 'ne' | 'e' | 'se' | 's' | 'sw' | 'w';
const HANDLES: Handle[] = ['nw', 'n', 'ne', 'e', 'se', 's', 'sw', 'w'];
const HANDLE_SIZE = 9; // css px
const MIN_RECT_NORM = 0.004;

interface NormPoint { x: number; y: number }
interface DragState {
  kind: 'draw' | 'move' | 'resize' | 'erase' | 'pan';
  start: NormPoint;
  last: NormPoint;
  id?: string;
  handle?: Handle;
  orig?: ImageRedactionRect;
  startClientX?: number;
  startClientY?: number;
  scrollLeft?: number;
  scrollTop?: number;
  snapshot: ImageRedactionRect[];
  erasedAny: boolean;
}

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));
const cloneRects = (rects: ImageRedactionRect[]) => rects.map((r) => ({ ...r }));
const sameRects = (a: ImageRedactionRect[], b: ImageRedactionRect[]) => JSON.stringify(a) === JSON.stringify(b);

function normRectFromPoints(a: NormPoint, b: NormPoint): Omit<ImageRedactionRect, 'id' | 'mode'> {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(b.x - a.x),
    height: Math.abs(b.y - a.y),
  };
}
function pointInRect(p: NormPoint, r: ImageRedactionRect): boolean {
  return p.x >= r.x && p.x <= r.x + r.width && p.y >= r.y && p.y <= r.y + r.height;
}

/** Resolution-independent blur: downscale the region hard, upscale smoothly. */
function drawBlurRegion(
  ctx: CanvasRenderingContext2D,
  source: CanvasImageSource,
  sx: number, sy: number, sw: number, sh: number,
  dx: number, dy: number, dw: number, dh: number,
  strength: number,
) {
  if (dw <= 0 || dh <= 0 || sw <= 0 || sh <= 0) return;
  const factor = Math.max(2, Math.round(strength * 2));
  const tw = Math.max(1, Math.round(dw / factor));
  const th = Math.max(1, Math.round(dh / factor));
  const tmp = document.createElement('canvas');
  tmp.width = tw; tmp.height = th;
  const tctx = tmp.getContext('2d');
  if (!tctx) return;
  tctx.imageSmoothingEnabled = true;
  tctx.imageSmoothingQuality = 'high';
  tctx.drawImage(source, sx, sy, sw, sh, 0, 0, tw, th);
  ctx.save();
  ctx.beginPath();
  ctx.rect(dx, dy, dw, dh);
  ctx.clip();
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(tmp, dx, dy, dw, dh);
  ctx.restore();
}

/** Single rendering path for preview canvas AND natural-resolution export. */
function renderScene(
  ctx: CanvasRenderingContext2D,
  img: HTMLImageElement,
  outW: number,
  outH: number,
  rects: ImageRedactionRect[],
  blurStrength: number,
) {
  const iw = img.naturalWidth;
  const ih = img.naturalHeight;
  ctx.imageSmoothingEnabled = true;
  ctx.imageSmoothingQuality = 'high';
  ctx.drawImage(img, 0, 0, outW, outH);
  for (const r of rects) {
    const dx = r.x * outW; const dy = r.y * outH;
    const dw = r.width * outW; const dh = r.height * outH;
    if (dw <= 0 || dh <= 0) continue;
    if (r.mode === 'Black') {
      ctx.fillStyle = '#000000';
      ctx.fillRect(dx, dy, dw, dh);
    } else {
      drawBlurRegion(ctx, img, r.x * iw, r.y * ih, r.width * iw, r.height * ih, dx, dy, dw, dh, blurStrength);
    }
  }
}

function canvasToBlob(canvas: HTMLCanvasElement, mime: string, quality?: number): Promise<Blob> {
  return new Promise((resolve, reject) => {
    canvas.toBlob((b) => (b ? resolve(b) : reject(new Error('Failed to render image'))), mime, quality);
  });
}

function blobToBase64(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const result = String(reader.result ?? '');
      const comma = result.indexOf(',');
      resolve(comma >= 0 ? result.slice(comma + 1) : result);
    };
    reader.onerror = () => reject(new Error('Failed to read rendered image'));
    reader.readAsDataURL(blob);
  });
}

function handleCursor(handle: Handle): string {
  switch (handle) {
    case 'nw': case 'se': return 'nwse-resize';
    case 'ne': case 'sw': return 'nesw-resize';
    case 'n': case 's': return 'ns-resize';
    default: return 'ew-resize';
  }
}

interface Props {
  projectId: string | null;
  images: EvidenceItem[];
  onExported?: (evidence: EvidenceItem) => void;
}

export function ImageRedactionStudio({ projectId, images, onExported }: Props) {
  const { applyImageRedaction } = useRedaction();
  const { addNotification } = useUIStore();

  const containerRef = useRef<HTMLDivElement | null>(null);
  const stageRef = useRef<HTMLDivElement | null>(null);
  const baseCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const overlayCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const dragRef = useRef<DragState | null>(null);
  const spaceDownRef = useRef(false);
  const localUrlRef = useRef<string | null>(null);
  const autoLoadedForRef = useRef<string | null>(null);

  const [sourceImage, setSourceImage] = useState<HTMLImageElement | null>(null);
  const [sourceEvidenceId, setSourceEvidenceId] = useState<string>('');
  const [sourceName, setSourceName] = useState('');
  const [imageLoading, setImageLoading] = useState(false);
  const [containerSize, setContainerSize] = useState({ w: 900, h: 560 });
  const [tool, setTool] = useState<Tool>('black');
  const [rects, setRects] = useState<ImageRedactionRect[]>([]);
  const rectsRef = useRef<ImageRedactionRect[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [draft, setDraft] = useState<Omit<ImageRedactionRect, 'id' | 'mode'> | null>(null);
  const [past, setPast] = useState<ImageRedactionRect[][]>([]);
  const [future, setFuture] = useState<ImageRedactionRect[][]>([]);
  const [zoom, setZoom] = useState(1);
  const [blurStrength, setBlurStrength] = useState(5);
  const [exportFormat, setExportFormat] = useState<'png' | 'jpeg'>('png');
  const [exporting, setExporting] = useState(false);
  const [result, setResult] = useState<ApplyImageRedactionResponse | null>(null);
  const [cursorNorm, setCursorNorm] = useState<NormPoint | null>(null);

  useEffect(() => { rectsRef.current = rects; }, [rects]);

  const imageSize = useMemo(
    () => (sourceImage ? { w: sourceImage.naturalWidth, h: sourceImage.naturalHeight } : { w: 0, h: 0 }),
    [sourceImage],
  );
  const fitScale = useMemo(() => {
    if (!imageSize.w || !containerSize.w) return 1;
    return Math.min(containerSize.w / imageSize.w, containerSize.h / imageSize.h);
  }, [imageSize, containerSize]);
  const displaySize = useMemo(() => {
    if (!imageSize.w) return { w: 0, h: 0 };
    const s = fitScale * zoom;
    return { w: Math.max(1, Math.round(imageSize.w * s)), h: Math.max(1, Math.round(imageSize.h * s)) };
  }, [imageSize, fitScale, zoom]);
  const selectedRect = useMemo(() => rects.find((r) => r.id === selectedId) ?? null, [rects, selectedId]);

  // ---- history -------------------------------------------------------------
  const commit = useCallback((next: ImageRedactionRect[], prev: ImageRedactionRect[]) => {
    setPast((p) => [...p.slice(-99), cloneRects(prev)]);
    setFuture([]);
    setRects(next);
    rectsRef.current = next;
  }, []);
  const undo = useCallback(() => {
    setPast((p) => {
      if (p.length === 0) return p;
      const prev = p[p.length - 1];
      setFuture((f) => [...f.slice(-99), cloneRects(rectsRef.current)]);
      setRects(prev);
      rectsRef.current = prev;
      setSelectedId((sel) => (sel && prev.some((r) => r.id === sel) ? sel : null));
      return p.slice(0, -1);
    });
  }, []);
  const redo = useCallback(() => {
    setFuture((f) => {
      if (f.length === 0) return f;
      const next = f[f.length - 1];
      setPast((p) => [...p.slice(-99), cloneRects(rectsRef.current)]);
      setRects(next);
      rectsRef.current = next;
      setSelectedId((sel) => (sel && next.some((r) => r.id === sel) ? sel : null));
      return f.slice(0, -1);
    });
  }, []);

  // ---- measured container --------------------------------------------------
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;
    const ro = new ResizeObserver((entries) => {
      const r = entries[0]?.contentRect;
      if (r && r.width > 0 && r.height > 0) setContainerSize({ w: r.width, h: r.height });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  // ---- source loading --------------------------------------------------------
  const resetForNewSource = useCallback((img: HTMLImageElement, name: string, evidenceId: string) => {
    setSourceImage(img);
    setSourceName(name);
    setSourceEvidenceId(evidenceId);
    setRects([]); rectsRef.current = [];
    setPast([]); setFuture([]);
    setSelectedId(null);
    setDraft(null);
    setResult(null);
    setZoom(1);
    setImageLoading(false);
  }, []);

  const loadFromImageElement = useCallback((img: HTMLImageElement, name: string, evidenceId: string) => {
    if (localUrlRef.current) { URL.revokeObjectURL(localUrlRef.current); localUrlRef.current = null; }
    resetForNewSource(img, name, evidenceId);
  }, [resetForNewSource]);

  const loadEvidenceImage = useCallback(async (evidence: EvidenceItem) => {
    setImageLoading(true);
    try {
      const preview = await evidenceApi.getPreview(evidence.id);
      if (!preview) throw new Error('No preview available for this evidence');
      const img = new window.Image();
      img.onload = () => loadFromImageElement(img, evidence.name, evidence.id);
      img.onerror = () => { setImageLoading(false); addNotification({ type: 'error', title: 'Could not load image', message: evidence.name }); };
      img.src = preview;
    } catch {
      setImageLoading(false);
      addNotification({ type: 'error', title: 'Could not load image', message: evidence.name });
    }
  }, [loadFromImageElement, addNotification]);

  const loadLocalFile = useCallback((file: File) => {
    if (!file.type.startsWith('image/')) {
      addNotification({ type: 'error', title: 'Not an image file', message: file.name });
      return;
    }
    setImageLoading(true);
    const url = URL.createObjectURL(file);
    localUrlRef.current = url;
    const img = new window.Image();
    img.onload = () => resetForNewSource(img, file.name, '');
    img.onerror = () => { setImageLoading(false); URL.revokeObjectURL(url); addNotification({ type: 'error', title: 'Could not load image', message: file.name }); };
    img.src = url;
  }, [resetForNewSource, addNotification]);

  useEffect(() => () => { if (localUrlRef.current) URL.revokeObjectURL(localUrlRef.current); }, []);

  // Auto-load the first image evidence once the list arrives.
  useEffect(() => {
    if (!sourceImage && !imageLoading && images.length > 0) {
      const first = images[0];
      if (autoLoadedForRef.current !== first.id) {
        autoLoadedForRef.current = first.id;
        void loadEvidenceImage(first);
      }
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [images, sourceImage]);

  // ---- rendering -------------------------------------------------------------
  const renderBase = useCallback(() => {
    const canvas = baseCanvasRef.current;
    if (!canvas || !sourceImage || displaySize.w === 0) return;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.round(displaySize.w * dpr);
    canvas.height = Math.round(displaySize.h * dpr);
    canvas.style.width = `${displaySize.w}px`;
    canvas.style.height = `${displaySize.h}px`;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, displaySize.w, displaySize.h);
    renderScene(ctx, sourceImage, displaySize.w, displaySize.h, rects, blurStrength);
  }, [sourceImage, displaySize, rects, blurStrength]);

  const renderOverlay = useCallback(() => {
    const canvas = overlayCanvasRef.current;
    if (!canvas || !sourceImage || displaySize.w === 0) return;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    canvas.width = Math.round(displaySize.w * dpr);
    canvas.height = Math.round(displaySize.h * dpr);
    canvas.style.width = `${displaySize.w}px`;
    canvas.style.height = `${displaySize.h}px`;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, displaySize.w, displaySize.h);
    const drawRectChrome = (r: ImageRedactionRect, isSelected: boolean, isDraftRect: boolean) => {
      const x = r.x * displaySize.w; const y = r.y * displaySize.h;
      const w = r.width * displaySize.w; const h = r.height * displaySize.h;
      ctx.save();
      if (isDraftRect) {
        ctx.setLineDash([6, 4]);
        ctx.strokeStyle = '#5b9dff';
        ctx.lineWidth = 1.5;
        ctx.strokeRect(x, y, w, h);
        ctx.fillStyle = r.mode === 'Black' ? 'rgba(0,0,0,0.55)' : 'rgba(91,157,255,0.18)';
        ctx.fillRect(x, y, w, h);
      } else {
        ctx.strokeStyle = isSelected ? '#5b9dff' : 'rgba(255,255,255,0.85)';
        ctx.lineWidth = isSelected ? 2 : 1.25;
        ctx.strokeRect(x, y, w, h);
        if (!isSelected) {
          ctx.strokeStyle = 'rgba(0,0,0,0.45)';
          ctx.setLineDash([4, 3]);
          ctx.strokeRect(x + 1.5, y + 1.5, Math.max(0, w - 3), Math.max(0, h - 3));
        }
        // mode tag
        ctx.setLineDash([]);
        const label = r.mode === 'Black' ? 'BLACK' : 'BLUR';
        ctx.font = '600 9px system-ui, sans-serif';
        const tw = ctx.measureText(label).width + 8;
        ctx.fillStyle = isSelected ? '#5b9dff' : 'rgba(0,0,0,0.65)';
        ctx.beginPath();
        ctx.rect(x, y - 14 >= 0 ? y - 14 : y + h + 1, tw, 13);
        ctx.fill();
        ctx.fillStyle = '#ffffff';
        ctx.fillText(label, x + 4, (y - 14 >= 0 ? y - 14 : y + h + 1) + 10);
      }
      ctx.restore();
    };
    for (const r of rects) drawRectChrome(r, r.id === selectedId, false);
    if (draft) drawRectChrome({ ...draft, id: 'draft', mode: tool === 'blur' ? 'Blur' : 'Black' }, true, true);
    if (selectedRect) {
      const x = selectedRect.x * displaySize.w; const y = selectedRect.y * displaySize.h;
      const w = selectedRect.width * displaySize.w; const h = selectedRect.height * displaySize.h;
      const pts: Record<Handle, [number, number]> = {
        nw: [x, y], n: [x + w / 2, y], ne: [x + w, y], e: [x + w, y + h / 2],
        se: [x + w, y + h], s: [x + w / 2, y + h], sw: [x, y + h], w: [x, y + h / 2],
      };
      ctx.save();
      ctx.fillStyle = '#ffffff';
      ctx.strokeStyle = '#5b9dff';
      ctx.lineWidth = 1.5;
      for (const handle of HANDLES) {
        const [hx, hy] = pts[handle];
        ctx.beginPath();
        ctx.rect(hx - HANDLE_SIZE / 2, hy - HANDLE_SIZE / 2, HANDLE_SIZE, HANDLE_SIZE);
        ctx.fill();
        ctx.stroke();
      }
      ctx.restore();
    }
  }, [sourceImage, displaySize, rects, selectedId, selectedRect, draft, tool]);

  useEffect(() => { renderBase(); }, [renderBase]);
  useEffect(() => { renderOverlay(); }, [renderOverlay]);

  // ---- pointer helpers ---------------------------------------------------------
  const toNorm = useCallback((clientX: number, clientY: number): NormPoint | null => {
    const el = stageRef.current;
    if (!el) return null;
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.height === 0) return null;
    return { x: clamp01((clientX - r.left) / r.width), y: clamp01((clientY - r.top) / r.height) };
  }, []);

  const hitHandle = useCallback((p: NormPoint): Handle | null => {
    if (!selectedRect || displaySize.w === 0) return null;
    const tolX = (HANDLE_SIZE + 4) / displaySize.w;
    const tolY = (HANDLE_SIZE + 4) / displaySize.h;
    const x = selectedRect.x; const y = selectedRect.y;
    const xr = x + selectedRect.width; const yb = y + selectedRect.height;
    const pts: Record<Handle, [number, number]> = {
      nw: [x, y], n: [(x + xr) / 2, y], ne: [xr, y], e: [xr, (y + yb) / 2],
      se: [xr, yb], s: [(x + xr) / 2, yb], sw: [x, yb], w: [x, (y + yb) / 2],
    };
    for (const h of HANDLES) {
      const [hx, hy] = pts[h];
      if (Math.abs(p.x - hx) <= tolX && Math.abs(p.y - hy) <= tolY) return h;
    }
    return null;
  }, [selectedRect, displaySize]);

  const rectAt = useCallback((p: NormPoint): ImageRedactionRect | null => {
    // topmost = last drawn
    for (let i = rectsRef.current.length - 1; i >= 0; i--) {
      if (pointInRect(p, rectsRef.current[i])) return rectsRef.current[i];
    }
    return null;
  }, []);

  const updateRect = useCallback((id: string, patch: Partial<ImageRedactionRect>) => {
    setRects((prev) => {
      const next = prev.map((r) => (r.id === id ? { ...r, ...patch } : r));
      rectsRef.current = next;
      return next;
    });
  }, []);

  const deleteRect = useCallback((id: string) => {
    const prev = rectsRef.current;
    commit(prev.filter((r) => r.id !== id), prev);
    if (selectedId === id) setSelectedId(null);
  }, [commit, selectedId]);

  const finishDrag = useCallback(() => {
    const drag = dragRef.current;
    dragRef.current = null;
    setDraft(null);
    if (!drag) return;
    const current = rectsRef.current;
    if (drag.kind === 'draw' && drag.last) {
      // handled in pointer-up creation below via draft state captured in drag.last
    }
    if (!sameRects(current, drag.snapshot)) {
      setPast((p) => [...p.slice(-99), cloneRects(drag.snapshot)]);
      setFuture([]);
    }
  }, []);

  // ---- pointer events ------------------------------------------------------------
  const onPointerDown = (e: React.PointerEvent) => {
    if (!sourceImage) return;
    const p = toNorm(e.clientX, e.clientY);
    if (!p) return;
    stageRef.current?.setPointerCapture?.(e.pointerId);
    stageRef.current?.focus();
    const container = containerRef.current;
    const wantPan = tool === 'pan' || e.button === 1 || spaceDownRef.current;
    if (wantPan && container) {
      dragRef.current = {
        kind: 'pan', start: p, last: p, startClientX: e.clientX, startClientY: e.clientY,
        scrollLeft: container.scrollLeft, scrollTop: container.scrollTop,
        snapshot: cloneRects(rectsRef.current), erasedAny: false,
      };
      return;
    }
    if (e.button !== 0) return;
    const snapshot = cloneRects(rectsRef.current);

    if (tool === 'remove') {
      dragRef.current = { kind: 'erase', start: p, last: p, snapshot, erasedAny: false };
      const eraseAt = (pt: NormPoint) => {
        const hits = rectsRef.current.filter((r) => pointInRect(pt, r));
        if (hits.length === 0) return;
        const next = rectsRef.current.filter((r) => !hits.some((h) => h.id === r.id));
        setRects(next); rectsRef.current = next;
        if (dragRef.current) dragRef.current.erasedAny = true;
        setSelectedId((sel) => (sel && hits.some((h) => h.id === sel) ? null : sel));
      };
      eraseAt(p);
      return;
    }

    if (tool === 'black' || tool === 'blur') {
      dragRef.current = { kind: 'draw', start: p, last: p, snapshot, erasedAny: false };
      setDraft(normRectFromPoints(p, p));
      return;
    }

    // select tool
    const handle = hitHandle(p);
    if (handle && selectedRect) {
      dragRef.current = { kind: 'resize', start: p, last: p, id: selectedRect.id, handle, orig: { ...selectedRect }, snapshot, erasedAny: false };
      return;
    }
    const hit = rectAt(p);
    if (hit) {
      setSelectedId(hit.id);
      dragRef.current = { kind: 'move', start: p, last: p, id: hit.id, orig: { ...hit }, snapshot, erasedAny: false };
    } else {
      setSelectedId(null);
    }
  };

  const onPointerMove = (e: React.PointerEvent) => {
    const p = toNorm(e.clientX, e.clientY);
    if (p) setCursorNorm(p);
    const drag = dragRef.current;
    const stage = stageRef.current;
    if (!drag) {
      if (stage && p && sourceImage) {
        if (tool === 'pan' || spaceDownRef.current) stage.style.cursor = 'grab';
        else if (tool === 'remove') stage.style.cursor = 'cell';
        else if (tool === 'select') {
          const h = hitHandle(p);
          stage.style.cursor = h ? handleCursor(h) : rectAt(p) ? 'move' : 'default';
        } else stage.style.cursor = 'crosshair';
      }
      return;
    }
    if (!p) return;
    if (drag.kind === 'pan' && containerRef.current && drag.startClientX !== undefined && drag.startClientY !== undefined) {
      containerRef.current.scrollLeft = (drag.scrollLeft ?? 0) - (e.clientX - drag.startClientX);
      containerRef.current.scrollTop = (drag.scrollTop ?? 0) - (e.clientY - drag.startClientY);
      if (stage) stage.style.cursor = 'grabbing';
      return;
    }
    if (drag.kind === 'draw') {
      drag.last = p;
      let end = p;
      if (e.shiftKey && imageSize.w && imageSize.h) {
        const dwNorm = Math.abs(p.x - drag.start.x);
        const dhNorm = dwNorm * (imageSize.w / imageSize.h);
        end = {
          x: p.x >= drag.start.x ? drag.start.x + dwNorm : drag.start.x - dwNorm,
          y: p.y >= drag.start.y ? drag.start.y + dhNorm : drag.start.y - dhNorm,
        };
        end = { x: clamp01(end.x), y: clamp01(end.y) };
        drag.last = end;
      }
      setDraft(normRectFromPoints(drag.start, end));
      return;
    }
    if (drag.kind === 'erase') {
      drag.last = p;
      const hits = rectsRef.current.filter((r) => pointInRect(p, r));
      if (hits.length > 0) {
        const next = rectsRef.current.filter((r) => !hits.some((h) => h.id === r.id));
        setRects(next); rectsRef.current = next;
        drag.erasedAny = true;
        setSelectedId((sel) => (sel && hits.some((h) => h.id === sel) ? null : sel));
      }
      return;
    }
    if (drag.kind === 'move' && drag.id && drag.orig) {
      const dx = p.x - drag.start.x; const dy = p.y - drag.start.y;
      const o = drag.orig;
      updateRect(drag.id, {
        x: clamp01(Math.min(Math.max(o.x + dx, 0), 1 - o.width)),
        y: clamp01(Math.min(Math.max(o.y + dy, 0), 1 - o.height)),
      });
      drag.last = p;
      return;
    }
    if (drag.kind === 'resize' && drag.id && drag.orig && drag.handle) {
      const o = drag.orig;
      const { width, height } = o;
      let { x, y } = o;
      let right = x + width; let bottom = y + height;
      const hnd = drag.handle;
      if (hnd.includes('w') || hnd === 'nw' || hnd === 'sw') x = clamp01(p.x);
      if (hnd.includes('e') || hnd === 'ne' || hnd === 'se') right = clamp01(p.x);
      if (hnd === 'n' || hnd === 'nw' || hnd === 'ne') y = clamp01(p.y);
      if (hnd === 's' || hnd === 'sw' || hnd === 'se') bottom = clamp01(p.y);
      if (hnd === 'w') x = clamp01(p.x);
      if (hnd === 'e') right = clamp01(p.x);
      // enforce minimum size by pinning the moving edge
      if (right - x < MIN_RECT_NORM) { if (hnd.includes('w')) x = right - MIN_RECT_NORM; else right = x + MIN_RECT_NORM; }
      if (bottom - y < MIN_RECT_NORM) { if (hnd === 'n' || hnd === 'nw' || hnd === 'ne') y = bottom - MIN_RECT_NORM; else bottom = y + MIN_RECT_NORM; }
      updateRect(drag.id, { x: clamp01(x), y: clamp01(y), width: clamp01(right) - clamp01(x), height: clamp01(bottom) - clamp01(y) });
      drag.last = p;
    }
  };

  const onPointerUp = (e: React.PointerEvent) => {
    const drag = dragRef.current;
    if (!drag) return;
    if (drag.kind === 'draw') {
      const p = toNorm(e.clientX, e.clientY) ?? drag.last;
      const r = normRectFromPoints(drag.start, p);
      const mode: ImageRedactionMode = tool === 'blur' ? 'Blur' : 'Black';
      dragRef.current = null;
      setDraft(null);
      if (r.width >= MIN_RECT_NORM && r.height >= MIN_RECT_NORM) {
        const rect: ImageRedactionRect = { ...r, id: crypto.randomUUID(), mode };
        commit([...rectsRef.current, rect], drag.snapshot);
        setSelectedId(rect.id);
      }
      return;
    }
    finishDrag();
  };

  const onWheel = (e: React.WheelEvent) => {
    if (!(e.ctrlKey || e.metaKey)) return;
    e.preventDefault();
    const container = containerRef.current;
    const stage = stageRef.current;
    const factor = e.deltaY < 0 ? 1.12 : 1 / 1.12;
    setZoom((z) => {
      const next = Math.min(8, Math.max(0.1, z * factor));
      if (container && stage) {
        const cr = container.getBoundingClientRect();
        const sr = stage.getBoundingClientRect();
        const px = (e.clientX - sr.left) / Math.max(1, sr.width);
        const py = (e.clientY - sr.top) / Math.max(1, sr.height);
        requestAnimationFrame(() => {
          const nr = stageRef.current?.getBoundingClientRect();
          if (!nr) return;
          container.scrollLeft += cr.left + px * nr.width - e.clientX;
          container.scrollTop += cr.top + py * nr.height - e.clientY;
        });
      }
      return next;
    });
  };

  // ---- keyboard ------------------------------------------------------------------
  useEffect(() => {
    const isFormTarget = (t: EventTarget | null) =>
      t instanceof HTMLInputElement || t instanceof HTMLTextAreaElement || t instanceof HTMLSelectElement;
    const onKeyDown = (e: KeyboardEvent) => {
      if (isFormTarget(e.target)) return;
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === 'z' && !e.shiftKey) { e.preventDefault(); undo(); return; }
      if ((mod && e.key.toLowerCase() === 'z' && e.shiftKey) || (mod && e.key.toLowerCase() === 'y')) { e.preventDefault(); redo(); return; }
      if (e.code === 'Space') { spaceDownRef.current = true; if (stageRef.current) stageRef.current.style.cursor = 'grab'; return; }
      if ((e.key === 'Delete' || e.key === 'Backspace') && selectedId) { e.preventDefault(); deleteRect(selectedId); return; }
      if (mod || e.altKey) return;
      const k = e.key.toLowerCase();
      if (k === 'v') setTool('select');
      else if (k === 'b') setTool('black');
      else if (k === 'l') setTool('blur');
      else if (k === 'e') setTool('remove');
      else if (k === 'h') setTool('pan');
      else if (selectedId && imageSize.w && e.key.startsWith('Arrow')) {
        e.preventDefault();
        const stepX = (e.shiftKey ? 10 : 1) / imageSize.w;
        const stepY = (e.shiftKey ? 10 : 1) / imageSize.h;
        const dx = e.key === 'ArrowLeft' ? -stepX : e.key === 'ArrowRight' ? stepX : 0;
        const dy = e.key === 'ArrowUp' ? -stepY : e.key === 'ArrowDown' ? stepY : 0;
        const prev = cloneRects(rectsRef.current);
        const next = rectsRef.current.map((r) => r.id === selectedId
          ? { ...r, x: clamp01(Math.min(Math.max(r.x + dx, 0), 1 - r.width)), y: clamp01(Math.min(Math.max(r.y + dy, 0), 1 - r.height)) }
          : r);
        commit(next, prev);
      }
    };
    const onKeyUp = (e: KeyboardEvent) => { if (e.code === 'Space') spaceDownRef.current = false; };
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('keyup', onKeyUp);
    return () => { window.removeEventListener('keydown', onKeyDown); window.removeEventListener('keyup', onKeyUp); };
  }, [undo, redo, deleteRect, selectedId, imageSize]);

  // ---- discrete ops ----------------------------------------------------------------
  const duplicateRect = (id: string) => {
    const src = rectsRef.current.find((r) => r.id === id);
    if (!src) return;
    const copy: ImageRedactionRect = {
      ...src,
      id: crypto.randomUUID(),
      x: clamp01(Math.min(src.x + 0.02, 1 - src.width)),
      y: clamp01(Math.min(src.y + 0.02, 1 - src.height)),
    };
    commit([...rectsRef.current, copy], rectsRef.current);
    setSelectedId(copy.id);
  };
  const setRectMode = (id: string, mode: ImageRedactionMode) => {
    commit(rectsRef.current.map((r) => (r.id === id ? { ...r, mode } : r)), rectsRef.current);
  };
  const clearAll = () => {
    if (rectsRef.current.length === 0) return;
    commit([], rectsRef.current);
    setSelectedId(null);
  };

  // ---- export ------------------------------------------------------------------------
  const buildExportCanvas = useCallback((forExport: boolean) => {
    if (!sourceImage) return null;
    const canvas = document.createElement('canvas');
    canvas.width = imageSize.w;
    canvas.height = imageSize.h;
    const ctx = canvas.getContext('2d');
    if (!ctx) return null;
    renderScene(ctx, sourceImage, imageSize.w, imageSize.h, forExport ? rects : [], blurStrength);
    return canvas;
  }, [sourceImage, imageSize, rects, blurStrength]);

  const redactedFileName = useCallback((ext: string) => {
    const base = sourceName.replace(/\.[^.]+$/, '') || 'image';
    return `${base}-redacted${ext}`;
  }, [sourceName]);

  const handleDownload = async () => {
    const canvas = buildExportCanvas(true);
    if (!canvas) return;
    const mime = exportFormat === 'png' ? 'image/png' : 'image/jpeg';
    const blob = await canvasToBlob(canvas, mime, 0.92);
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = redactedFileName(exportFormat === 'png' ? '.png' : '.jpg');
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleExportSave = async () => {
    if (!projectId) {
      addNotification({ type: 'error', title: 'No active project', message: 'Select a project before saving the redacted image as evidence.' });
      return;
    }
    if (rects.length === 0) {
      addNotification({ type: 'warning', title: 'Nothing to redact', message: 'Draw at least one redaction rectangle first.' });
      return;
    }
    const canvas = buildExportCanvas(true);
    if (!canvas) return;
    setExporting(true);
    try {
      const mime = exportFormat === 'png' ? 'image/png' : 'image/jpeg';
      const blob = await canvasToBlob(canvas, mime, 0.92);
      const base64Data = await blobToBase64(blob);
      let originalBase64: string | null = null;
      if (!sourceEvidenceId) {
        const origCanvas = buildExportCanvas(false);
        if (origCanvas) originalBase64 = await blobToBase64(await canvasToBlob(origCanvas, 'image/png'));
      }
      const res = await applyImageRedaction({
        evidenceId: sourceEvidenceId || null,
        projectId,
        fileName: redactedFileName(exportFormat === 'png' ? '.png' : '.jpg'),
        mimeType: mime,
        base64Data,
        originalBase64,
        rects,
        appliedBy: 'user',
      });
      setResult(res);
      onExported?.(res.evidence);
      addNotification({
        type: 'success',
        title: 'Redacted image saved as new evidence',
        message: `${res.evidence.name} · ${res.rect_count} rectangle(s). Original preserved unchanged.`,
      });
    } catch {
      addNotification({ type: 'error', title: 'Export failed', message: 'Could not save the redacted image.' });
    } finally {
      setExporting(false);
    }
  };

  const toolBtn = (t: Tool, icon: React.ReactNode, label: string, shortcut: string) => (
    <button key={t} className={clsx('btn btn-sm', tool === t ? 'btn-primary' : 'btn-secondary')}
      onClick={() => setTool(t)} title={`${label} (${shortcut})`} aria-label={label} aria-pressed={tool === t}>
      {icon}<span className="hidden xl:inline">{label}</span>
    </button>
  );

  return (
    <div className="flex flex-col h-full min-h-0">
      {/* toolbar */}
      <div className="flex items-center gap-2 flex-wrap pb-3">
        {toolBtn('select', <MousePointer2 className="w-4 h-4" />, 'Select', 'V')}
        {toolBtn('black', <Square className="w-4 h-4" fill="currentColor" />, 'Black box', 'B')}
        {toolBtn('blur', <Droplets className="w-4 h-4" />, 'Blur', 'L')}
        {toolBtn('remove', <Eraser className="w-4 h-4" />, 'Remove', 'E')}
        {toolBtn('pan', <Hand className="w-4 h-4" />, 'Pan', 'H')}
        <span className="w-px h-6 bg-border-primary mx-1" />
        <button className="btn btn-secondary btn-sm" onClick={undo} disabled={past.length === 0} title="Undo (Ctrl+Z)" aria-label="Undo"><Undo2 className="w-4 h-4" /></button>
        <button className="btn btn-secondary btn-sm" onClick={redo} disabled={future.length === 0} title="Redo (Ctrl+Y)" aria-label="Redo"><Redo2 className="w-4 h-4" /></button>
        <button className="btn btn-secondary btn-sm" onClick={clearAll} disabled={rects.length === 0} title="Remove all rectangles" aria-label="Clear all redactions"><Trash2 className="w-4 h-4" /></button>
        <span className="w-px h-6 bg-border-primary mx-1" />
        <button className="btn btn-secondary btn-sm" onClick={() => setZoom((z) => Math.max(0.1, z / 1.25))} title="Zoom out" aria-label="Zoom out"><ZoomOut className="w-4 h-4" /></button>
        <span className="text-xs text-text-secondary w-12 text-center">{Math.round(fitScale * zoom * 100)}%</span>
        <button className="btn btn-secondary btn-sm" onClick={() => setZoom((z) => Math.min(8, z * 1.25))} title="Zoom in (Ctrl+wheel)" aria-label="Zoom in"><ZoomIn className="w-4 h-4" /></button>
        <button className="btn btn-secondary btn-sm" onClick={() => setZoom(1)} title="Fit to view" aria-label="Fit to view"><Maximize className="w-4 h-4" /></button>
        <span className="w-px h-6 bg-border-primary mx-1" />
        <label className="text-sm text-text-secondary" htmlFor="blur-strength">Blur</label>
        <input id="blur-strength" type="range" min={1} max={10} step={1} value={blurStrength}
          onChange={(e) => setBlurStrength(Number(e.target.value))} className="w-24" title="Blur strength" />
        <span className="text-xs text-text-tertiary w-4">{blurStrength}</span>
        <span className="flex-1" />
        <span className="text-xs text-text-tertiary hidden lg:inline">
          {sourceImage ? `${sourceName} · ${imageSize.w}×${imageSize.h}` : 'No image loaded'}
          {cursorNorm ? ` · ${Math.round(cursorNorm.x * 100)}%, ${Math.round(cursorNorm.y * 100)}%` : ''}
        </span>
      </div>

      <div className="flex gap-4 flex-1 min-h-0">
        {/* canvas area */}
        <div className="flex-1 min-w-0 flex flex-col min-h-0">
          <div className="flex items-center gap-2 pb-2 flex-wrap">
            <select className="input select w-72" value={sourceEvidenceId}
              onChange={(e) => {
                const id = e.target.value;
                if (!id) return;
                const ev = images.find((i) => i.id === id);
                if (ev) void loadEvidenceImage(ev);
              }} aria-label="Select image evidence">
              <option value="">{sourceEvidenceId ? 'Local file image' : 'Select image evidence…'}</option>
              {images.map((i) => <option key={i.id} value={i.id}>{i.name}</option>)}
            </select>
            <button className="btn btn-secondary btn-sm" onClick={() => fileInputRef.current?.click()}>
              <FolderOpen className="w-4 h-4" /><span>Open local image…</span>
            </button>
            <input ref={fileInputRef} type="file" accept="image/*" className="hidden"
              onChange={(e) => { const f = e.target.files?.[0]; if (f) loadLocalFile(f); e.target.value = ''; }} />
            <span className="text-xs text-text-tertiary">or drag &amp; drop an image onto the canvas</span>
          </div>

          <div ref={containerRef} className="flex-1 min-h-0 overflow-auto rounded-lg border border-border-primary bg-bg-tertiary"
            onDragOver={(e) => e.preventDefault()}
            onDrop={(e) => { e.preventDefault(); const f = e.dataTransfer.files?.[0]; if (f) loadLocalFile(f); }}>
            {imageLoading ? (
              <div className="flex items-center justify-center h-full"><Loader2 className="w-8 h-8 animate-spin text-accent-primary" /></div>
            ) : !sourceImage ? (
              <div className="empty-state h-full">
                <ImageIcon className="empty-state-icon" />
                <h3 className="empty-state-title">No image loaded</h3>
                <p className="empty-state-description">Choose image evidence above, open a local image, or drop one here. Everything is processed on this device — nothing leaves the app.</p>
              </div>
            ) : (
              <div className="flex min-w-full min-h-full w-max h-max">
                <div ref={stageRef} tabIndex={0} role="application"
                  aria-label="Image redaction canvas. Draw rectangles to redact. Keyboard: B black box, L blur, E remove, V select, H pan, Ctrl+Z undo, Delete removes selected rectangle."
                  className="relative m-auto outline-none"
                  style={{ width: displaySize.w, height: displaySize.h, touchAction: 'none' }}
                  onPointerDown={onPointerDown} onPointerMove={onPointerMove} onPointerUp={onPointerUp}
                  onPointerLeave={() => setCursorNorm(null)} onWheel={onWheel}
                  onDoubleClick={() => { if (selectedId) duplicateRect(selectedId); }}>
                  <canvas ref={baseCanvasRef} className="absolute inset-0" />
                  <canvas ref={overlayCanvasRef} className="absolute inset-0 pointer-events-none" />
                </div>
              </div>
            )}
          </div>

          <div className="flex items-center gap-2 pt-2 text-xs text-text-tertiary flex-wrap">
            <ShieldCheck className="w-4 h-4 text-success" />
            <span>Original preserved — export always creates a <strong>new</strong> evidence item. All processing is local; no cloud, no network.</span>
            <span className="flex-1" />
            <span>{rects.length} rectangle(s)</span>
            {selectedRect && <span>· selected {Math.round(selectedRect.width * 100)}% × {Math.round(selectedRect.height * 100)}%</span>}
          </div>
        </div>

        {/* side panel */}
        <aside className="w-72 flex-shrink-0 flex flex-col gap-3 min-h-0 overflow-y-auto pr-1">
          <div className="card">
            <div className="card-body">
              <h3 className="font-semibold text-sm mb-2">Redactions ({rects.length})</h3>
              {rects.length === 0 ? (
                <p className="text-sm text-text-tertiary">No rectangles yet. Pick Black box or Blur and drag on the image.</p>
              ) : (
                <ul className="space-y-1.5">
                  {rects.map((r, idx) => (
                    <li key={r.id}>
                      <button className={clsx('w-full flex items-center gap-2 p-2 rounded-md text-left text-sm',
                        r.id === selectedId ? 'bg-accent-muted/50 border border-accent-primary' : 'hover:bg-bg-hover border border-transparent')}
                        onClick={() => setSelectedId(r.id)}>
                        {r.mode === 'Black' ? <Square className="w-3.5 h-3.5" fill="currentColor" /> : <Droplets className="w-3.5 h-3.5" />}
                        <span className="font-medium">#{idx + 1} {r.mode === 'Black' ? 'Black box' : 'Blur'}</span>
                        <span className="text-text-tertiary text-xs ml-auto">{Math.round(r.width * 100)}% × {Math.round(r.height * 100)}%</span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
              {selectedRect && (
                <div className="mt-3 pt-3 border-t border-border-primary space-y-2">
                  <p className="text-xs text-text-tertiary">Selected rectangle</p>
                  <div className="flex gap-1.5 flex-wrap">
                    <button className={clsx('btn btn-sm', selectedRect.mode === 'Black' ? 'btn-primary' : 'btn-secondary')}
                      onClick={() => setRectMode(selectedRect.id, 'Black')}><Square className="w-3 h-3" fill="currentColor" />Black</button>
                    <button className={clsx('btn btn-sm', selectedRect.mode === 'Blur' ? 'btn-primary' : 'btn-secondary')}
                      onClick={() => setRectMode(selectedRect.id, 'Blur')}><Droplets className="w-3 h-3" />Blur</button>
                    <button className="btn btn-secondary btn-sm" onClick={() => duplicateRect(selectedRect.id)} title="Duplicate (or double-click canvas)"><Copy className="w-3 h-3" /></button>
                    <button className="btn btn-danger btn-sm" onClick={() => deleteRect(selectedRect.id)} title="Remove rectangle (Delete)"><Trash2 className="w-3 h-3" /></button>
                  </div>
                  <p className="text-xs text-text-tertiary">Arrow keys nudge · Shift = ×10 · drag handles to resize</p>
                </div>
              )}
            </div>
          </div>

          <div className="card">
            <div className="card-body space-y-3">
              <h3 className="font-semibold text-sm">Export redacted image</h3>
              <div className="flex items-center gap-2">
                <label className="text-sm text-text-secondary" htmlFor="export-format">Format</label>
                <select id="export-format" className="input select w-auto" value={exportFormat}
                  onChange={(e) => setExportFormat(e.target.value as 'png' | 'jpeg')}>
                  <option value="png">PNG (lossless)</option>
                  <option value="jpeg">JPEG</option>
                </select>
              </div>
              <button className="btn btn-primary w-full" disabled={!sourceImage || rects.length === 0 || exporting}
                onClick={() => void handleExportSave()}>
                {exporting ? <Loader2 className="w-4 h-4 animate-spin" /> : <ShieldCheck className="w-4 h-4" />}
                <span>{exporting ? 'Saving…' : 'Save as new evidence'}</span>
              </button>
              <button className="btn btn-secondary w-full" disabled={!sourceImage || rects.length === 0}
                onClick={() => void handleDownload()}>
                <Download className="w-4 h-4" /><span>Download copy</span>
              </button>
              {!projectId && <p className="text-xs text-warning">Select a project to save evidence. Download still works.</p>}
              {rects.length === 0 && <p className="text-xs text-text-tertiary">Draw at least one rectangle to enable export.</p>}
              {result && (
                <div className="p-2.5 rounded-md bg-success/10 border border-success/40 text-xs space-y-1">
                  <p className="flex items-center gap-1.5 font-medium text-success"><Check className="w-3.5 h-3.5" />Saved: {result.evidence.name}</p>
                  <p className="font-mono break-all">original {result.original_hash.slice(0, 16)}…</p>
                  <p className="font-mono break-all">redacted {result.redacted_hash.slice(0, 16)}…</p>
                  <p className="text-text-tertiary">Original evidence file untouched.</p>
                </div>
              )}
            </div>
          </div>

          <div className="card">
            <div className="card-body text-xs text-text-tertiary space-y-1">
              <p><strong className="text-text-secondary">Shortcuts:</strong> V select · B black box · L blur · E remove · H pan</p>
              <p>Ctrl+Z undo · Ctrl+Y redo · Delete remove · arrows nudge</p>
              <p>Ctrl+wheel zoom · Shift while drawing = square · double-click duplicates selection</p>
            </div>
          </div>
        </aside>
      </div>
    </div>
  );
}
