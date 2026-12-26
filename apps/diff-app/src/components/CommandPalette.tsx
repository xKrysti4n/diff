import { useEffect, useMemo, useRef, useState } from "react";
import { Search, X } from "lucide-react";
import type { ChampionId } from "../bindings";
import type { CatalogIndex } from "../lib/catalog";

export interface CommandPaletteProps {
  open: boolean;
  catalog: CatalogIndex;
  title?: string;
  placeholder?: string;
  allowClear?: boolean;
  onClose: () => void;
  onSelectChampion: (id: ChampionId) => void;
  onClearSelection?: () => void;
}

export function CommandPalette({
  open,
  catalog,
  title,
  placeholder = "Search champion...",
  allowClear = false,
  onClose,
  onSelectChampion,
  onClearSelection,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [activeIdx, setActiveIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (open) {
      setQuery("");
      setActiveIdx(0);
      setTimeout(() => inputRef.current?.focus(), 16);
    }
  }, [open]);

  const champions = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return catalog.championList.slice(0, 20);
    return catalog.championList
      .filter(
        (c) =>
          c.name.toLowerCase().includes(q) ||
          c.title.toLowerCase().includes(q) ||
          c.tags.some((t) => t.toLowerCase().includes(q))
      )
      .slice(0, 28);
  }, [query, catalog.championList]);

  useEffect(() => {
    setActiveIdx(0);
  }, [query]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setActiveIdx((i) => Math.min(Math.max(0, champions.length - 1), i + 1));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setActiveIdx((i) => Math.max(0, i - 1));
      } else if (e.key === "Enter" && champions[activeIdx]) {
        e.preventDefault();
        onSelectChampion(champions[activeIdx].id);
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, champions, activeIdx, onSelectChampion, onClose]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/65 pt-24 backdrop-blur-[2px]"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="w-full max-w-lg overflow-hidden rounded-xl border border-white/[0.1] bg-[#141417] shadow-[0_24px_70px_rgba(0,0,0,0.75)] animate-fade">
        {title && (
          <div className="flex items-center justify-between border-b border-white/[0.06] px-4 py-2 text-xs text-[#a1a1aa]">
            <span className="font-medium text-[#e4e4e7]">{title}</span>
            {allowClear && onClearSelection && (
              <button
                onClick={() => {
                  onClearSelection();
                  onClose();
                }}
                className="inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px] text-[#a1a1aa] hover:bg-white/[0.06] hover:text-white"
              >
                <X className="h-3 w-3" /> Clear
              </button>
            )}
          </div>
        )}

        <div className="flex items-center gap-2.5 border-b border-white/[0.07] px-4 py-3">
          <Search className="h-4 w-4 shrink-0 text-[#71717a]" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={placeholder}
            className="w-full bg-transparent text-sm text-[#f2f2f3] placeholder:text-[#71717a] outline-none"
          />
          <kbd className="rounded bg-white/[0.06] px-1.5 py-0.5 font-mono text-[10px] text-[#71717a]">
            ESC
          </kbd>
        </div>

        <div className="max-h-80 overflow-y-auto p-1.5">
          {champions.length === 0 ? (
            <div className="py-10 text-center text-xs text-[#71717a]">
              No champions matching &ldquo;{query}&rdquo;
            </div>
          ) : (
            champions.map((c, idx) => {
              const selected = idx === activeIdx;
              return (
                <button
                  key={c.id}
                  onMouseEnter={() => setActiveIdx(idx)}
                  onClick={() => {
                    onSelectChampion(c.id);
                    onClose();
                  }}
                  className={`flex w-full items-center justify-between rounded-lg px-2.5 py-2 text-left transition-colors ${
                    selected ? "bg-white/[0.08]" : "hover:bg-white/[0.04]"
                  }`}
                >
                  <div className="flex min-w-0 items-center gap-3">
                    <img
                      src={c.iconUrl}
                      alt={c.name}
                      className="h-8 w-8 shrink-0 rounded-md object-cover"
                    />
                    <div className="min-w-0">
                      <div className="truncate text-[13px] font-medium text-[#f2f2f3]">
                        {c.name}
                      </div>
                      <div className="truncate text-[11px] text-[#71717a]">{c.title}</div>
                    </div>
                  </div>
                  {c.tags[0] && (
                    <span className="text-[11px] text-[#71717a]">{c.tags[0]}</span>
                  )}
                </button>
              );
            })
          )}
        </div>
      </div>
    </div>
  );
}
