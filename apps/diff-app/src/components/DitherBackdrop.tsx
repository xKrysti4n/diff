import { useEffect, useRef, useState } from "react";

interface DitherBackdropProps {
  imageUrl: string | null;
  tintRgb: [number, number, number];
  /** Screen pixel size per dither cell (keeps every Bayer dot perfectly square, zero stretching). */
  pixelSize?: number;
  opacity?: number;
  className?: string;
}

// Classic 4x4 Bayer ordered dithering matrix
const BAYER4 = [
  [0, 8, 2, 10],
  [12, 4, 14, 6],
  [3, 11, 1, 9],
  [15, 7, 13, 5],
];

/**
 * Renders any splash-art image through a real 4x4 Bayer ordered dithering pass
 * with 1:1 square pixels matched to the container's real aspect ratio and a
 * crisp ~220ms luminance reveal transition on image swap.
 */
export function DitherBackdrop({
  imageUrl,
  tintRgb,
  pixelSize = 2,
  opacity = 0.62,
  className = "",
}: DitherBackdropProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [fallback, setFallback] = useState(false);
  const [box, setBox] = useState<{ w: number; h: number }>({ w: 0, h: 0 });

  const [tr, tg, tb] = tintRgb;

  // Measure real rendered container so dither pixels are always 1:1 square
  useEffect(() => {
    const el = containerRef.current;
    if (!el) return;

    const update = () => {
      const rect = el.getBoundingClientRect();
      const w = Math.max(64, Math.round(rect.width / pixelSize));
      const h = Math.max(32, Math.round(rect.height / pixelSize));
      setBox((prev) => (prev.w === w && prev.h === h ? prev : { w, h }));
    };

    update();
    const ro = new ResizeObserver(update);
    ro.observe(el);
    return () => ro.disconnect();
  }, [pixelSize]);

  useEffect(() => {
    if (!imageUrl || box.w === 0 || box.h === 0) return;
    let cancelled = false;
    let rafId = 0;

    setFallback(false);
    const img = new Image();
    img.crossOrigin = "anonymous";

    img.onload = () => {
      if (cancelled) return;
      const canvas = canvasRef.current;
      if (!canvas) return;
      const width = box.w;
      const height = box.h;
      canvas.width = width;
      canvas.height = height;
      const ctx = canvas.getContext("2d", { willReadFrequently: true });
      if (!ctx) return;

      try {
        // Cover-crop preserving natural splash proportions, focused on upper-center portrait area
        const imgR = img.width / img.height;
        const bufR = width / height;
        let sx = 0;
        let sy = 0;
        let sw = img.width;
        let sh = img.height;
        if (imgR > bufR) {
          sw = img.height * bufR;
          sx = (img.width - sw) * 0.54;
        } else {
          sh = img.width / bufR;
          sy = (img.height - sh) * 0.14;
        }

        ctx.drawImage(img, sx, sy, sw, sh, 0, 0, width, height);
        const srcFrame = ctx.getImageData(0, 0, width, height);
        const src = srcFrame.data;

        // Perceptual luminance with gentle contrast curve so champion silhouette & face read clearly
        const lums = new Float32Array(width * height);
        for (let i = 0, p = 0; p < lums.length; i += 4, p += 1) {
          const lum = (0.299 * src[i] + 0.587 * src[i + 1] + 0.114 * src[i + 2]) / 255;
          // Mild S-curve / contrast lift keeps shadows clean and highlights crisp
          const contrasted = Math.max(0, Math.min(1, (lum - 0.08) * 1.28));
          lums[p] = Math.pow(contrasted, 0.82);
        }

        const outFrame = ctx.createImageData(width, height);
        const out = outFrame.data;

        const prefersReduced =
          typeof window !== "undefined" &&
          window.matchMedia("(prefers-reduced-motion: reduce)").matches;

        const drawPass = (progress: number) => {
          const eased = 1 - Math.pow(1 - progress, 3);
          const lumScale = 0.25 + 0.75 * eased;

          for (let y = 0; y < height; y++) {
            const row = BAYER4[y & 3];
            const rowOff = y * width;
            for (let x = 0; x < width; x++) {
              const p = rowOff + x;
              const i = p * 4;
              const thr = (row[x & 3] + 0.5) / 16;
              if (lums[p] * lumScale > thr) {
                out[i] = tr;
                out[i + 1] = tg;
                out[i + 2] = tb;
                out[i + 3] = 255;
              } else {
                out[i] = 0;
                out[i + 1] = 0;
                out[i + 2] = 0;
                out[i + 3] = 0;
              }
            }
          }
          ctx.putImageData(outFrame, 0, 0);
        };

        if (prefersReduced) {
          drawPass(1);
          return;
        }

        const start = performance.now();
        const duration = 220;
        const tick = (now: number) => {
          if (cancelled) return;
          const t = Math.min(1, (now - start) / duration);
          drawPass(t);
          if (t < 1) {
            rafId = requestAnimationFrame(tick);
          }
        };
        rafId = requestAnimationFrame(tick);
      } catch {
        setFallback(true);
      }
    };

    img.onerror = () => {
      if (!cancelled) setFallback(true);
    };

    img.src = imageUrl;

    return () => {
      cancelled = true;
      if (rafId) cancelAnimationFrame(rafId);
    };
  }, [imageUrl, tr, tg, tb, box.w, box.h]);

  if (!imageUrl) return null;

  return (
    <div
      ref={containerRef}
      aria-hidden="true"
      className={`pointer-events-none absolute inset-0 overflow-hidden ${className}`}
    >
      {!fallback ? (
        <canvas
          ref={canvasRef}
          className="h-full w-full"
          style={{
            opacity,
            imageRendering: "pixelated",
          }}
        />
      ) : (
        <div
          className="h-full w-full bg-cover bg-[center_18%] grayscale contrast-125"
          style={{
            backgroundImage: `url('${imageUrl}')`,
            opacity: 0.22,
          }}
        />
      )}
    </div>
  );
}
