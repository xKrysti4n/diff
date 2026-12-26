import { useRef, type HTMLAttributes, type MouseEvent, type ReactNode } from "react";

interface SpotlightCardProps extends HTMLAttributes<HTMLDivElement> {
  children: ReactNode;
  spotlightColor?: string;
}

/**
 * Obsidian card with a subtle cursor-tracked specular glow on its 1px border & surface.
 * Updates CSS custom properties directly on the DOM node (zero React re-renders on mousemove).
 */
export function SpotlightCard({
  children,
  className = "",
  spotlightColor = "rgba(255, 255, 255, 0.08)",
  onMouseMove,
  onMouseLeave,
  ...rest
}: SpotlightCardProps) {
  const ref = useRef<HTMLDivElement>(null);

  const handleMove = (e: MouseEvent<HTMLDivElement>) => {
    const el = ref.current;
    if (el) {
      const rect = el.getBoundingClientRect();
      el.style.setProperty("--mx", `${e.clientX - rect.left}px`);
      el.style.setProperty("--my", `${e.clientY - rect.top}px`);
      el.style.setProperty("--spot-o", "1");
    }
    onMouseMove?.(e);
  };

  const handleLeave = (e: MouseEvent<HTMLDivElement>) => {
    const el = ref.current;
    if (el) {
      el.style.setProperty("--spot-o", "0");
    }
    onMouseLeave?.(e);
  };

  return (
    <div
      ref={ref}
      onMouseMove={handleMove}
      onMouseLeave={handleLeave}
      className={`spotlight-card relative overflow-hidden ${className}`}
      style={
        {
          "--spot-color": spotlightColor,
        } as React.CSSProperties
      }
      {...rest}
    >
      <div
        aria-hidden="true"
        className="pointer-events-none absolute inset-0 transition-opacity duration-200"
        style={{
          opacity: "var(--spot-o, 0)",
          background:
            "radial-gradient(240px circle at var(--mx, 50%) var(--my, 50%), var(--spot-color), transparent 70%)",
        }}
      />
      <div className="relative z-10">{children}</div>
    </div>
  );
}
