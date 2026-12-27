import { useEffect, useRef, type ReactNode } from "react";
import { atmosphere, drawRift } from "../features/tierlist/riftScene";

interface ViewMastheadProps {
  title: string;
  patch?: string;
  /** Optional override hour (0-24). When null/undefined, uses live local wall-clock time. */
  landscapeHour?: number | null;
  children?: ReactNode;
}

export function ViewMasthead({
  title,
  patch,
  landscapeHour,
  children,
}: ViewMastheadProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    let timerId: number | undefined;

    const paint = () => {
      window.clearTimeout(timerId);
      const now = new Date();
      const hour =
        landscapeHour != null
          ? landscapeHour
          : now.getHours() + now.getMinutes() / 60;
      if (canvasRef.current) {
        drawRift(canvasRef.current, atmosphere(hour));
      }
      if (landscapeHour == null && !document.hidden) {
        const delay = 60026 - (now.getSeconds() * 1000 + now.getMilliseconds());
        timerId = window.setTimeout(paint, delay);
      }
    };

    paint();
    window.addEventListener("focus", paint);
    return () => {
      window.clearTimeout(timerId);
      window.removeEventListener("focus", paint);
    };
  }, [landscapeHour]);

  return (
    <div className="ds-mast">
      <canvas ref={canvasRef} aria-hidden="true" className="ds-mast-canvas" />
      <div className="ds-mast-in">
        <div className="ds-mast-title">
          <h1>{title}</h1>
          {patch && (
            <span className="ds-patch-pill">
              Patch <b>{patch}</b>
            </span>
          )}
        </div>
        {children && <div className="ds-mast-controls">{children}</div>}
      </div>
    </div>
  );
}
