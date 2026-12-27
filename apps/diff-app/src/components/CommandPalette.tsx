import { useEffect, useMemo, useRef, useState } from "react";
import {
  Anvil,
  ChartNoAxesColumn,
  ChevronRight,
  DiamondPlus,
  Pin,
  PinOff,
  Plus,
  Search,
  Settings,
  Swords,
  X,
} from "lucide-react";
import type { AppTab } from "../App";
import type { ChampionId } from "../bindings";
import type { CatalogIndex } from "../lib/catalog";

export interface CommandPaletteProps {
  open: boolean;
  catalog: CatalogIndex;
  mode?: "find" | "pin";
  pinnedChampions?: ChampionId[];
  title?: string;
  placeholder?: string;
  allowClear?: boolean;
  onClose: () => void;
  onSelectChampion: (id: ChampionId) => void;
  onSelectPage?: (tab: AppTab) => void;
  onClearSelection?: () => void;
}

const PAGE_ITEMS: Array<{ id: AppTab; name: string; Icon: typeof ChartNoAxesColumn }> = [
  { id: "tierlist", name: "Tier List", Icon: ChartNoAxesColumn },
  { id: "champion", name: "Builds", Icon: Anvil },
  { id: "draft", name: "Draft", Icon: Swords },
  { id: "augments", name: "Augments", Icon: DiamondPlus },
  { id: "settings", name: "Settings", Icon: Settings },
];

type PaletteItem =
  | { kind: "page"; id: AppTab; name: string; Icon: typeof ChartNoAxesColumn }
  | {
      kind: "champion";
      id: ChampionId;
      name: string;
      title: string;
      iconUrl: string;
      tag?: string;
      pinned: boolean;
    };

export function CommandPalette({
  open,
  catalog,
  mode = "find",
  pinnedChampions = [],
  title,
  placeholder = "Search champions...",
  allowClear = false,
  onClose,
  onSelectChampion,
  onSelectPage,
  onClearSelection,
}: CommandPaletteProps) {
  const [query, setQuery] = useState("");
  const [activeIdx, setActiveIdx] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (open) {
      setQuery("");
      setActiveIdx(0);
      setTimeout(() => inputRef.current?.focus(), 16);
    }
  }, [open]);

  const pinnedSet = useMemo(() => new Set(pinnedChampions), [pinnedChampions]);

  const items = useMemo<PaletteItem[]>(() => {
    const q = query.trim().toLowerCase();
    const norm = q.replace(/[^a-z0-9]/g, "");

    const matchedPages: PaletteItem[] =
      mode === "find" && onSelectPage && norm
        ? PAGE_ITEMS.filter((p) =>
            p.name.toLowerCase().replace(/\s+/g, "").includes(norm)
          ).map((p) => ({ kind: "page", ...p }))
        : [];

    const matchedChamps = catalog.championList
      .filter((c) => {
        if (!q) return true;
        return (
          c.name.toLowerCase().includes(q) ||
          c.name.toLowerCase().replace(/[^a-z0-9]/g, "").includes(norm) ||
          c.title.toLowerCase().includes(q) ||
          c.tags.some((t) => t.toLowerCase().includes(q))
        );
      })
      .sort((a, b) => {
        if (norm) {
          const aStarts = a.name.toLowerCase().replace(/[^a-z0-9]/g, "").startsWith(norm) ? 1 : 0;
          const bStarts = b.name.toLowerCase().replace(/[^a-z0-9]/g, "").startsWith(norm) ? 1 : 0;
          if (aStarts !== bStarts) return bStarts - aStarts;
        } else {
          const aPinned = pinnedSet.has(a.id) ? 1 : 0;
          const bPinned = pinnedSet.has(b.id) ? 1 : 0;
          if (aPinned !== bPinned) return bPinned - aPinned;
        }
        return a.name.localeCompare(b.name);
      })
      .slice(0, 32)
      .map<PaletteItem>((c) => ({
        kind: "champion",
        id: c.id,
        name: c.name,
        title: c.title,
        iconUrl: c.iconUrl,
        tag: c.tags[0],
        pinned: pinnedSet.has(c.id),
      }));

    return [...matchedPages, ...matchedChamps];
  }, [query, catalog.championList, mode, onSelectPage, pinnedSet]);

  useEffect(() => {
    setActiveIdx(0);
    if (listRef.current) listRef.current.scrollTop = 0;
  }, [query]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      } else if (e.key === "ArrowDown" && items.length > 0) {
        e.preventDefault();
        const next = (activeIdx + 1) % items.length;
        setActiveIdx(next);
        listRef.current
          ?.querySelector<HTMLElement>(`[data-row="${next}"]`)
          ?.scrollIntoView({ block: "nearest" });
      } else if (e.key === "ArrowUp" && items.length > 0) {
        e.preventDefault();
        const next = (activeIdx - 1 + items.length) % items.length;
        setActiveIdx(next);
        listRef.current
          ?.querySelector<HTMLElement>(`[data-row="${next}"]`)
          ?.scrollIntoView({ block: "nearest" });
      } else if (e.key === "Enter" && items[activeIdx]) {
        e.preventDefault();
        const chosen = items[activeIdx];
        if (chosen.kind === "page") {
          onSelectPage?.(chosen.id);
        } else {
          onSelectChampion(chosen.id);
        }
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, items, activeIdx, onSelectChampion, onSelectPage, onClose]);

  if (!open) return null;

  return (
    <div
      className="ds-shade"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div role="dialog" aria-modal="true" className="ds-dialog is-finder">
        {/* Search Input Row */}
        <div className="flex h-14 items-center gap-3 border-b border-white/[0.08] px-4">
          <Search className="h-4 w-4 shrink-0 text-[#85858f]" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={placeholder}
            className="w-full bg-transparent text-[14px] text-[#f4f4f6] placeholder:text-[#85858f] outline-none"
          />
          <button
            type="button"
            onClick={onClose}
            className="ds-kbd cursor-pointer hover:text-white"
          >
            Esc
          </button>
        </div>

        {/* Section Header */}
        <div className="flex items-center justify-between px-4 pt-3 pb-1.5 text-[10px] font-bold uppercase tracking-[0.11em] text-[#85858f]">
          <span>
            {title
              ? title
              : mode === "pin"
              ? "Pinned champions"
              : query.trim()
              ? "Results"
              : "Champions"}
          </span>
          {allowClear && onClearSelection && (
            <button
              type="button"
              onClick={() => {
                onClearSelection();
                onClose();
              }}
              className="inline-flex items-center gap-1 text-[11px] font-semibold normal-case tracking-normal text-[var(--ink)] hover:underline"
            >
              <X className="h-3 w-3" /> Clear slot
            </button>
          )}
        </div>

        {/* Results List */}
        <div ref={listRef} className="max-h-[310px] overflow-y-auto px-2 pb-1">
          {items.length === 0 ? (
            <div className="py-9 text-center text-xs text-[#85858f]">
              No results found for &ldquo;{query}&rdquo;
            </div>
          ) : (
            items.map((item, idx) => {
              const selected = idx === activeIdx;
              if (item.kind === "page") {
                const Icon = item.Icon;
                return (
                  <button
                    key={`page-${item.id}`}
                    type="button"
                    data-row={idx}
                    onMouseMove={() => setActiveIdx(idx)}
                    onClick={() => {
                      onSelectPage?.(item.id);
                      onClose();
                    }}
                    className={`flex w-full items-center gap-3 rounded-lg px-2.5 py-2 text-left transition-colors ${
                      selected ? "bg-[#1c1e28] text-white" : "text-[#d4d4d8] hover:bg-white/[0.04]"
                    }`}
                  >
                    <div className="flex h-7 w-7 items-center justify-center rounded-md border border-white/[0.09] bg-[#14151c] text-[#a1a1aa]">
                      <Icon className="h-3.5 w-3.5" />
                    </div>
                    <strong className="text-[13px] font-semibold">{item.name}</strong>
                    <span className="text-[11px] text-[#85858f]">Page</span>
                    <ChevronRight
                      className={`ml-auto h-4 w-4 ${
                        selected ? "text-[var(--ink)]" : "text-[#85858f]"
                      }`}
                    />
                  </button>
                );
              }

              return (
                <button
                  key={`champ-${item.id}`}
                  type="button"
                  data-row={idx}
                  onMouseMove={() => setActiveIdx(idx)}
                  onClick={() => {
                    onSelectChampion(item.id);
                    onClose();
                  }}
                  className={`flex w-full items-center gap-3 rounded-lg px-2.5 py-2 text-left transition-colors ${
                    selected ? "bg-[#1c1e28] text-white" : "text-[#f4f4f6] hover:bg-white/[0.04]"
                  }`}
                >
                  <img
                    src={item.iconUrl}
                    alt={item.name}
                    className="h-7 w-7 shrink-0 rounded-md border border-white/[0.12] object-cover"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-2">
                      <strong className="truncate text-[13px] font-semibold">
                        {item.name}
                      </strong>
                      {item.tag && (
                        <span className="text-[11px] text-[#85858f]">{item.tag}</span>
                      )}
                    </div>
                  </div>
                  {mode === "pin" ? (
                    item.pinned ? (
                      <PinOff className="h-4 w-4 shrink-0 text-[var(--ink)]" />
                    ) : (
                      <Plus className="h-4 w-4 shrink-0 text-[#85858f]" />
                    )
                  ) : item.pinned ? (
                    <Pin className="h-3.5 w-3.5 shrink-0 text-[var(--ink)]" />
                  ) : (
                    <ChevronRight
                      className={`h-4 w-4 shrink-0 ${
                        selected ? "text-[var(--ink)]" : "text-[#85858f]"
                      }`}
                    />
                  )}
                </button>
              );
            })
          )}
        </div>

        {/* Keyboard Hints Footer */}
        <div className="mt-1 flex h-10 items-center gap-1.5 border-t border-white/[0.08] px-4 text-[11px] text-[#85858f]">
          <kbd className="ds-kbd !ml-0">↑</kbd>
          <kbd className="ds-kbd !ml-0">↓</kbd>
          <span className="ml-1">Navigate</span>
          <div className="flex-1" />
          <kbd className="ds-kbd !ml-0">↵</kbd>
          <span className="ml-1">{mode === "pin" ? "Toggle pin" : "Select"}</span>
        </div>
      </div>
    </div>
  );
}
