import { useCallback, useRef, useState, type CSSProperties, type MouseEvent } from "react";
import { createPortal } from "react-dom";

export interface GameTooltipData {
  title: string;
  subtitle?: string;
  badge?: string;
  description?: string;
  iconUrl?: string;
}

interface TooltipState {
  data: GameTooltipData;
  x: number;
  y: number;
  warm: boolean;
}

/**
 * High-craft game tooltip hook with an instant-scan "warm" window (320ms):
 * moving the cursor across adjacent items/runes switches content instantaneously
 * without re-triggering entrance animations, just like the LoL client & Linear.
 */
export function useGameTooltip() {
  const [state, setState] = useState<TooltipState | null>(null);
  const lastClosedAtRef = useRef<number>(0);

  const show = useCallback((e: MouseEvent, data: GameTooltipData) => {
    const now = performance.now();
    const isWarm = now - lastClosedAtRef.current < 320;
    setState((prev) => ({
      data,
      x: e.clientX,
      y: e.clientY,
      warm: Boolean(prev) || isWarm,
    }));
  }, []);

  const move = useCallback((e: MouseEvent) => {
    setState((prev) => (prev ? { ...prev, x: e.clientX, y: e.clientY } : null));
  }, []);

  const hide = useCallback(() => {
    lastClosedAtRef.current = performance.now();
    setState(null);
  }, []);

  return { state, show, move, hide };
}

export function GameTooltip({ state }: { state: TooltipState | null }) {
  if (!state || typeof document === "undefined") return null;

  const { data, x, y, warm } = state;
  const maxWidth = 274;
  const left = Math.min(window.innerWidth - maxWidth - 16, Math.max(12, x + 14));
  const placeAbove = y > 136;
  const top = placeAbove ? y - 14 : y + 20;

  const tipStyle: CSSProperties = {
    left,
    top,
    transform: placeAbove ? "translateY(-100%)" : "none",
    transformOrigin: placeAbove ? "bottom left" : "top left",
    ["--tip-from" as string]: placeAbove
      ? "translateY(calc(-100% + 5px)) scale(0.96)"
      : "translateY(-5px) scale(0.96)",
    ["--tip-to" as string]: placeAbove
      ? "translateY(-100%) scale(1)"
      : "translateY(0) scale(1)",
  };

  return createPortal(
    <div
      className={`pointer-events-none fixed z-[9999] w-max max-w-[274px] rounded-xl border border-white/[0.15] bg-[#0e0f15]/96 px-3 py-2.5 shadow-[0_18px_44px_rgba(0,0,0,0.75),inset_0_1px_0_rgba(255,255,255,0.1)] backdrop-blur-xl ${
        warm ? "" : "animate-tooltip-pop"
      }`}
      style={tipStyle}
    >
      <div className="flex items-start gap-2.5">
        {data.iconUrl && (
          <div className="h-8 w-8 shrink-0 overflow-hidden rounded-lg border border-white/[0.16] bg-[#161822]">
            <img
              src={data.iconUrl}
              alt=""
              className="h-full w-full object-cover"
            />
          </div>
        )}
        <div className="min-w-0 flex-1">
          <div className="flex items-center justify-between gap-2">
            <span className="truncate text-xs font-bold text-white">
              {data.title}
            </span>
            {data.badge && (
              <span className="shrink-0 font-mono text-[10.5px] font-bold text-[#f6d78a] tabular-nums">
                {data.badge}
              </span>
            )}
          </div>
          {data.subtitle && (
            <div className="mt-0.5 text-[10px] font-medium text-[#7d8399]">
              {data.subtitle}
            </div>
          )}
          {data.description && (
            <p className="mt-1 text-[11px] leading-relaxed text-[#a1a6ba]">
              {data.description}
            </p>
          )}
        </div>
      </div>
    </div>,
    document.body
  );
}
