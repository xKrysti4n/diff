import {
  type CSSProperties,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import { check, type Update } from "@tauri-apps/plugin-updater";
import {
  Anvil,
  ArrowUpRight,
  ChartNoAxesColumn,
  Check,
  ChevronDown,
  ChevronsUpDown,
  DiamondPlus,
  Keyboard,
  Layers,
  Lock,
  LockOpen,
  MessageSquarePlus,
  Minus,
  Plus,
  RefreshCw,
  Search,
  Settings,
  Square,
  Swords,
  X,
} from "lucide-react";
import {
  commands,
  events,
  type AugmentId,
  type CacheStatus,
  type ChampionId,
  type FixtureSummary,
  type GameMode,
  type LcuStatus,
  type MockScenario,
  type Role,
  type StateSnapshot_Serialize,
  type StaticCatalog,
  type UserConfig,
} from "./bindings";
import { CommandPalette } from "./components/CommandPalette";
import { FeedbackModal } from "./components/FeedbackModal";
import { ToggleSwitch } from "./components/ToggleSwitch";
import { indexCatalog } from "./lib/catalog";
import { TierListView } from "./features/tierlist/TierListView";
import { ChampionView } from "./features/champion/ChampionView";
import { getChampionRegionProfile } from "./features/champion/championRegions";
import { AugmentsView } from "./features/augments/AugmentsView";
import { DraftBanner } from "./features/draft/DraftBanner";
import { DraftView } from "./features/draft/DraftView";
import { SettingsView } from "./features/settings/SettingsView";
import "./shell.css";

export type AppTab = "tierlist" | "champion" | "draft" | "augments" | "settings";

interface NavHistoryEntry {
  tab: AppTab;
  championId: ChampionId;
  role: Role | null;
}

const DEFAULT_CONFIG: UserConfig = {
  schemaVersion: 1,
  preferredMode: "rankedSolo",
  mockMode: true,
  autoImportRunes: true,
  autoImportSpells: false,
  favoriteChampions: [],
  metaServerUrl: null,
  feedbackWebhookUrl: null,
};

const NAV_TABS: Array<{
  id: Exclude<AppTab, "settings">;
  label: string;
  shortcut: string;
  Icon: typeof ChartNoAxesColumn;
}> = [
  { id: "tierlist", label: "Tier List", shortcut: "Alt+1", Icon: ChartNoAxesColumn },
  { id: "champion", label: "Builds", shortcut: "Alt+2", Icon: Anvil },
  { id: "draft", label: "Draft", shortcut: "Alt+3", Icon: Swords },
  { id: "augments", label: "Augments", shortcut: "Alt+4", Icon: DiamondPlus },
];

const MOCK_SCENARIOS: Array<{ id: MockScenario; label: string; subtitle: string }> = [
  { id: "disconnected", label: "Mock Off", subtitle: "Live LCU" },
  { id: "rankedChampSelect", label: "Ranked Draft", subtitle: "Ranked Solo" },
  { id: "aramMayhemChampSelect", label: "ARAM Mayhem Draft", subtitle: "ARAM Mayhem" },
  { id: "aramMayhemInGame", label: "ARAM Mayhem In-Game", subtitle: "ARAM Mayhem" },
];

export interface AppUpdateState {
  currentVersion: string;
  status:
    | "idle"
    | "checking"
    | "up-to-date"
    | "downloading"
    | "ready"
    | "installing"
    | "error";
  version?: string;
  progress?: number | null;
  notes?: string;
  error?: string;
}

const UPDATE_CHECK_INTERVAL_MS = 4 * 60 * 60 * 1000;

type ActiveDialog = null | "hud" | "client" | "keys";

function DiffMark() {
  return (
    <svg className="ds-mark" viewBox="0 0 30 26" fill="currentColor" aria-hidden="true">
      <path d="M1 22 8 4h6L7 22zm9 0 7-18h6l-7 18z" />
      <path d="M19 22l4-10h6l-4 10z" fill="var(--ink)" />
      <path fill="var(--ink)" d="M24.5 8h3v3h-3zM28 4h2v2h-2z" />
    </svg>
  );
}

export function App() {
  const [history, setHistory] = useState<NavHistoryEntry[]>([
    { tab: "tierlist", championId: 103, role: "mid" },
  ]);
  const [historyPos, setHistoryPos] = useState(0);
  const currentEntry = history[historyPos] ?? history[0];
  const tab = currentEntry.tab;
  const selectedChampion = currentEntry.championId;
  const selectedRole = currentEntry.role;

  const [rawCatalog, setRawCatalog] = useState<StaticCatalog | null>(null);
  const [cacheStatus, setCacheStatus] = useState<CacheStatus | null>(null);
  const [lcuStatus, setLcuStatus] = useState<LcuStatus | null>(null);
  const [fixtures, setFixtures] = useState<FixtureSummary[]>([]);
  const [config, setConfig] = useState<UserConfig>(DEFAULT_CONFIG);
  const [snapshot, setSnapshot] = useState<StateSnapshot_Serialize>({
    patch: "—",
    phase: "disconnected",
    mockMode: true,
    draft: null,
    liveGame: null,
  });

  const [mode, setMode] = useState<GameMode>("rankedSolo");
  const [augmentChampionFilter, setAugmentChampionFilter] = useState<ChampionId | null>(null);
  const [detectedAugments, setDetectedAugments] = useState<AugmentId[]>([]);
  const [mockScenario, setMockScenario] = useState<MockScenario>("disconnected");
  const [overlayRunning, setOverlayRunning] = useState(false);
  const [overlayClickThrough, setOverlayClickThrough] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const toastTimerRef = useRef<number | undefined>(undefined);

  const [cmdMode, setCmdMode] = useState<null | "find" | "pin">(null);
  const [feedbackOpen, setFeedbackOpen] = useState(false);
  const [activeDialog, setActiveDialog] = useState<ActiveDialog>(null);

  const [updateState, setUpdateState] = useState<AppUpdateState>({
    currentVersion: "0.1.0",
    status: "idle",
  });
  const updateRef = useRef<Update | null>(null);
  const updateBusyRef = useRef(false);
  const updateReadyRef = useRef(false);

  const catalog = useMemo(() => indexCatalog(rawCatalog), [rawCatalog]);

  const navigate = useCallback(
    (nextTab: AppTab, nextChamp?: ChampionId, nextRole?: Role | null) => {
      setActiveDialog(null);
      setCmdMode(null);
      setHistory((prev) => {
        const cur = prev[historyPos] ?? prev[0];
        const targetChamp = nextChamp !== undefined ? nextChamp : cur.championId;
        const targetRole = nextRole !== undefined ? nextRole : cur.role;
        if (
          cur.tab === nextTab &&
          cur.championId === targetChamp &&
          cur.role === targetRole
        ) {
          return prev;
        }
        const trimmed = prev.slice(0, historyPos + 1);
        const updated = [
          ...trimmed,
          { tab: nextTab, championId: targetChamp, role: targetRole },
        ];
        setHistoryPos(updated.length - 1);
        return updated;
      });
    },
    [historyPos],
  );

  const moveHistory = useCallback((step: number) => {
    setActiveDialog(null);
    setCmdMode(null);
    setHistoryPos((pos) => {
      const next = pos + step;
      if (next < 0) return 0;
      return next;
    });
  }, []);

  // Clamp historyPos safely if history length shrinks
  useEffect(() => {
    if (historyPos >= history.length) {
      setHistoryPos(Math.max(0, history.length - 1));
    }
  }, [history.length, historyPos]);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    window.clearTimeout(toastTimerRef.current);
    toastTimerRef.current = window.setTimeout(() => {
      setToast((cur) => (cur === msg ? null : cur));
    }, 2600);
  }, []);

  // Dynamic accent color (--ink): Champion region color on Builds, Variant B warm gold elsewhere
  const accentInk = useMemo(() => {
    if (tab === "champion") {
      const champ = catalog.champions.get(selectedChampion);
      if (champ) {
        return getChampionRegionProfile(champ.key, champ.tags).accent;
      }
    }
    return "#e6b968";
  }, [tab, catalog.champions, selectedChampion]);

  // Global keyboard shortcuts
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const isEditing =
        target != null &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable);

      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setActiveDialog(null);
        setFeedbackOpen(false);
        setCmdMode((cur) => (cur === "find" ? null : "find"));
        return;
      }

      if (e.key === "Escape") {
        if (activeDialog) {
          e.preventDefault();
          setActiveDialog(null);
          return;
        }
        if (cmdMode) {
          e.preventDefault();
          setCmdMode(null);
          return;
        }
        return;
      }

      if (isEditing || cmdMode || feedbackOpen || activeDialog) return;

      if (e.key === "?") {
        e.preventDefault();
        setActiveDialog("keys");
        return;
      }

      if (e.altKey && e.key === "ArrowLeft") {
        e.preventDefault();
        if (historyPos > 0) moveHistory(-1);
        return;
      }

      if (e.altKey && e.key === "ArrowRight") {
        e.preventDefault();
        if (historyPos < history.length - 1) moveHistory(1);
        return;
      }

      if (e.altKey && /^[1-4]$/.test(e.key)) {
        e.preventDefault();
        const idx = Number(e.key) - 1;
        const targetTab = NAV_TABS[idx]?.id;
        if (targetTab) navigate(targetTab);
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [activeDialog, cmdMode, feedbackOpen, historyPos, history.length, moveHistory, navigate]);

  useEffect(() => {
    Promise.all([
      commands.getCatalog(),
      commands.getCacheStatus(),
      commands.getUserConfig(),
      commands.getStateSnapshot(),
      commands.getLcuStatus(),
      commands.listLcuFixtures(),
    ])
      .then(([cat, cache, cfg, snap, lcu, fx]) => {
        setRawCatalog(cat);
        setCacheStatus(cache);
        setConfig(cfg);
        setMode(cfg.preferredMode);
        setSnapshot(snap);
        setLcuStatus(lcu);
        setFixtures(fx);
      })
      .catch((err) => {
        console.error("Failed to hydrate initial state:", err);
      });
  }, []);

  useEffect(() => {
    if (!isTauri()) return;
    getVersion()
      .then((ver) => setUpdateState((prev) => ({ ...prev, currentVersion: ver })))
      .catch(() => {});
  }, []);

  const checkForUpdates = useCallback(
    async (manual: boolean) => {
      if (!isTauri()) {
        if (manual) showToast("Updates are only available in the desktop app");
        return;
      }
      if (updateBusyRef.current) return;
      if (updateReadyRef.current && updateRef.current) {
        if (manual) {
          showToast(`Update v${updateRef.current.version} is ready — click to restart`);
        }
        return;
      }

      updateBusyRef.current = true;
      setUpdateState((prev) => ({
        ...prev,
        status: "checking",
        error: undefined,
      }));

      let update: Update | null = null;
      try {
        update = await check();
        if (!update) {
          setUpdateState((prev) => ({ ...prev, status: "up-to-date" }));
          if (manual) showToast("You're on the latest version");
          return;
        }

        if (updateRef.current) {
          void updateRef.current.close().catch(() => {});
        }
        updateRef.current = update;

        let totalBytes = 0;
        let downloadedBytes = 0;
        setUpdateState((prev) => ({
          ...prev,
          status: "downloading",
          version: update!.version,
          progress: null,
          notes: update!.body ?? undefined,
        }));

        await update.download((evt) => {
          if (evt.event === "Started") {
            totalBytes = evt.data.contentLength ?? 0;
            downloadedBytes = 0;
            setUpdateState((prev) => ({
              ...prev,
              progress: totalBytes > 0 ? 0 : null,
            }));
          } else if (evt.event === "Progress") {
            downloadedBytes += evt.data.chunkLength;
            if (totalBytes > 0) {
              const pct = Math.min(100, Math.round((downloadedBytes / totalBytes) * 100));
              setUpdateState((prev) => ({ ...prev, progress: pct }));
            }
          } else if (evt.event === "Finished") {
            setUpdateState((prev) => ({ ...prev, progress: 100 }));
          }
        });

        updateReadyRef.current = true;
        setUpdateState((prev) => ({
          ...prev,
          status: "ready",
          version: update!.version,
          progress: 100,
          notes: update!.body ?? undefined,
        }));
        showToast(`Update v${update.version} ready — click to restart`);
      } catch (err) {
        console.warn("Update check failed:", err);
        if (update) {
          void update.close().catch(() => {});
        }
        if (updateRef.current === update) updateRef.current = null;
        const message = err instanceof Error ? err.message : String(err);
        setUpdateState((prev) => ({
          ...prev,
          status: manual ? "error" : "idle",
          error: manual ? message : undefined,
        }));
        if (manual) showToast(`Update check failed: ${message}`);
      } finally {
        updateBusyRef.current = false;
      }
    },
    [showToast],
  );

  useEffect(() => {
    if (!isTauri()) return;
    void checkForUpdates(false);
    const id = window.setInterval(() => {
      void checkForUpdates(false);
    }, UPDATE_CHECK_INTERVAL_MS);
    return () => window.clearInterval(id);
  }, [checkForUpdates]);

  const handleInstallUpdate = useCallback(async () => {
    const update = updateRef.current;
    if (!update || updateState.status === "installing") return;
    setUpdateState((prev) => ({ ...prev, status: "installing", error: undefined }));
    try {
      await commands.stopOverlay().catch(() => {});
      setOverlayRunning(false);
      await update.install({ restartAfterInstall: true });
    } catch (err) {
      const message = err instanceof Error ? err.message : String(err);
      setUpdateState((prev) => ({ ...prev, status: "ready", error: message }));
      showToast(`Update failed: ${message}`);
    }
  }, [showToast, updateState.status]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    events.diffAppEvent
      .listen((evt) => {
        const payload = evt.payload;
        if (payload.type === "draftUpdated") {
          setSnapshot((prev) => ({
            ...prev,
            phase: "champSelect",
            draft: payload.payload,
            liveGame: null,
          }));
        } else if (payload.type === "liveGameTick") {
          setSnapshot((prev) => ({
            ...prev,
            phase: "inGame",
            draft: null,
            liveGame: payload.payload,
          }));
        } else if (payload.type === "phaseChanged") {
          setSnapshot((prev) => ({ ...prev, phase: payload.payload.phase }));
          if (payload.payload.phase === "disconnected") {
            setDetectedAugments([]);
          }
        } else if (payload.type === "augmentOptionsDetected") {
          setDetectedAugments(payload.payload.options);
        }
      })
      .then((fn) => {
        unlisten = fn;
      });

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const handleWindowAction = async (action: "min" | "max" | "close") => {
    try {
      const win = getCurrentWindow();
      if (action === "min") await win.minimize();
      else if (action === "max") await win.toggleMaximize();
      else await win.close();
    } catch {
      // Plain browser preview
    }
  };

  const handleUpdateConfig = async (next: UserConfig) => {
    try {
      const saved = await commands.updateUserConfig(next);
      setConfig(saved);
    } catch {
      setConfig(next);
    }
  };

  const handleTogglePin = async (championId: ChampionId) => {
    const exists = config.favoriteChampions.includes(championId);
    const nextPins = exists
      ? config.favoriteChampions.filter((id) => id !== championId)
      : [championId, ...config.favoriteChampions];
    const champName = catalog.champions.get(championId)?.name ?? `#${championId}`;
    await handleUpdateConfig({ ...config, favoriteChampions: nextPins });
    showToast(exists ? `${champName} unpinned` : `${champName} pinned`);
  };

  const handleRefreshCache = async () => {
    const status = await commands.refreshCatalog(true);
    const cat = await commands.getCatalog();
    setCacheStatus(status);
    setRawCatalog(cat);
    showToast(`Catalog refreshed (${status.patch})`);
  };

  const handleRefreshLcu = async () => {
    const [lcu, fx] = await Promise.all([
      commands.getLcuStatus(),
      commands.listLcuFixtures(),
    ]);
    setLcuStatus(lcu);
    setFixtures(fx);
    showToast(lcu.connected ? `LCU connected (:${lcu.port})` : "League Client not detected");
  };

  const handleRecordFixture = async (name: string | null) => {
    try {
      const saved = await commands.recordLcuFixture(name);
      setFixtures(await commands.listLcuFixtures());
      showToast(`Recorded: ${saved.name}`);
    } catch (err) {
      showToast(`Record failed: ${String(err)}`);
    }
  };

  const handleReplayFixture = async (id: string) => {
    try {
      const snap = await commands.replayLcuFixture(id);
      setSnapshot(snap);
      showToast("Fixture replayed");
    } catch (err) {
      showToast(`Replay failed: ${String(err)}`);
    }
  };

  const handleLaunchOverlay = async () => {
    try {
      const msg = await commands.launchOverlay();
      setOverlayRunning(true);
      showToast(msg);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleStopOverlay = async () => {
    try {
      const msg = await commands.stopOverlay();
      setOverlayRunning(false);
      showToast(msg);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleToggleOverlayLock = async () => {
    try {
      await commands.sendOverlayCommand({ type: "toggleClickThrough" });
      setOverlayClickThrough((v) => !v);
      showToast("Toggled overlay click-through");
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleApplyMockScenario = async (scenario: MockScenario) => {
    setMockScenario(scenario);
    setActiveDialog(null);
    if (scenario !== "aramMayhemInGame") {
      setDetectedAugments([]);
    }
    const snap = await commands.applyMockScenario(scenario);
    setSnapshot(snap);
    if (scenario === "aramMayhemInGame") {
      setMode("aramMayhem");
      setAugmentChampionFilter(222);
      navigate("augments");
      showToast("Simulated ARAM Mayhem in-game roll");
    } else if (scenario === "rankedChampSelect") {
      setMode("rankedSolo");
      navigate("draft");
      showToast("Simulated Ranked Champ Select");
    } else if (scenario === "aramMayhemChampSelect") {
      setMode("aramMayhem");
      navigate("draft");
      showToast("Simulated ARAM Mayhem Draft");
    } else {
      showToast("Mock off");
    }
  };

  const openChampion = (id: ChampionId, role: Role | null, targetMode?: GameMode) => {
    if (targetMode) setMode(targetMode);
    navigate("champion", id, role);
  };

  const ledClass =
    snapshot.phase === "inGame"
      ? "ds-led is-ingame"
      : snapshot.phase === "champSelect" || lcuStatus?.connected
      ? "ds-led"
      : "ds-led is-offline";

  const phaseLabel =
    snapshot.phase === "inGame"
      ? "In Game"
      : snapshot.phase === "champSelect"
      ? "Champ Select"
      : lcuStatus?.connected
      ? "Connected"
      : "Offline";

  return (
    <div className="ds-app" style={{ "--ink": accentInk } as CSSProperties}>
      {/* Variant B Top Bar ("Górna Belka") */}
      <header data-tauri-drag-region className="ds-chrome">
        <button
          type="button"
          className="ds-brand"
          title="diff · Tier List"
          onClick={() => navigate("tierlist")}
        >
          <DiffMark />
          <strong>diff</strong>
          <span className="ds-brand-patch">{catalog.patch}</span>
        </button>

        <nav className="ds-nav" aria-label="Workspace">
          {NAV_TABS.map(({ id, label, shortcut, Icon }) => {
            const active = tab === id;
            const hasLiveLed =
              (id === "draft" && snapshot.phase === "champSelect") ||
              (id === "augments" && snapshot.phase === "inGame");
            return (
              <button
                key={id}
                type="button"
                className="ds-nav-btn"
                title={`${label} · ${shortcut}`}
                aria-current={active ? "page" : undefined}
                onClick={() => navigate(id)}
              >
                <Icon className="h-4 w-4" />
                <span>{label}</span>
                {hasLiveLed && (
                  <i
                    className={`ds-led is-mini ${
                      snapshot.phase === "inGame" ? "is-ingame" : ""
                    }`}
                  />
                )}
              </button>
            );
          })}
        </nav>

        <div className="ds-space" data-tauri-drag-region />

        {/* Search Trigger */}
        <button
          type="button"
          className="ds-quick"
          title="Search champions and pages · Ctrl K"
          onClick={() => {
            setActiveDialog(null);
            setCmdMode("find");
          }}
        >
          <Search className="h-3.5 w-3.5 shrink-0" />
          <span>Search champions</span>
          <kbd>Ctrl K</kbd>
        </button>

        {/* Update Ready Pill */}
        {(updateState.status === "ready" || updateState.status === "installing") &&
          updateState.version && (
            <button
              type="button"
              onClick={() => void handleInstallUpdate()}
              disabled={updateState.status === "installing"}
              title={`Restart to install v${updateState.version}`}
              className="inline-flex h-[30px] items-center gap-1.5 rounded-md bg-[#4ade80]/15 px-2.5 text-[11.5px] font-semibold text-[#86efac] transition-colors hover:bg-[#4ade80]/25 disabled:opacity-60"
            >
              <RefreshCw
                className={`h-3 w-3 ${updateState.status === "installing" ? "animate-spin" : ""}`}
              />
              {updateState.status === "installing"
                ? "Installing…"
                : `v${updateState.version}`}
            </button>
          )}

        {/* Overlay HUD Trigger */}
        <button
          type="button"
          title="Overlay HUD controls"
          className={`ds-overlay-btn ${overlayRunning ? "is-on" : ""}`}
          onClick={() => setActiveDialog((cur) => (cur === "hud" ? null : "hud"))}
        >
          <Layers className="h-4 w-4" />
          <span>HUD</span>
          {overlayRunning && <i className="ds-led is-mini" />}
          <ChevronDown className="h-3 w-3 text-[#a1a1aa]" />
        </button>

        {/* Native Window Controls */}
        <div className="ds-window-btns">
          <button
            type="button"
            className="ds-win-btn"
            title="Minimize"
            onClick={() => void handleWindowAction("min")}
          >
            <Minus className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            className="ds-win-btn"
            title="Maximize"
            onClick={() => void handleWindowAction("max")}
          >
            <Square className="h-3 w-3" />
          </button>
          <button
            type="button"
            className="ds-win-btn is-close"
            title="Close"
            onClick={() => void handleWindowAction("close")}
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      </header>

      {/* Live Match Context Strip (hidden when already viewing the live Draft stage) */}
      {!(tab === "draft" && snapshot.draft != null) && (
        <DraftBanner
          snapshot={snapshot}
          catalog={catalog}
          onJumpToChampion={(cid, m) => openChampion(cid, null, m)}
          onJumpToDraft={() => navigate("draft")}
          onJumpToAugments={() => navigate("augments")}
        />
      )}

      {/* Main Content */}
      <main className="relative flex flex-1 flex-col overflow-hidden min-h-0">
        <div className="relative z-10 flex-1 overflow-hidden min-h-0">
          {tab === "tierlist" && (
            <div className="h-full animate-fade">
              <TierListView
                catalog={catalog}
                mode={mode}
                onModeChange={setMode}
                onSelectChampion={(cid, r) => openChampion(cid, r)}
              />
            </div>
          )}

          {tab === "champion" && (
            <div className="h-full animate-fade">
              <ChampionView
                catalog={catalog}
                championId={selectedChampion}
                mode={mode}
                role={selectedRole}
                isPinned={config.favoriteChampions.includes(selectedChampion)}
                onTogglePin={() => void handleTogglePin(selectedChampion)}
                onModeChange={setMode}
                onSelectChampion={(cid, r) => openChampion(cid, r)}
                onBack={() => navigate("tierlist")}
                onToast={showToast}
              />
            </div>
          )}

          {tab === "draft" && (
            <div className="h-full animate-fade">
              <DraftView
                catalog={catalog}
                liveDraft={snapshot.draft}
                pinnedChampions={config.favoriteChampions}
                onSelectChampion={(cid, r, m) => openChampion(cid, r, m)}
                onToast={showToast}
              />
            </div>
          )}

          {tab === "augments" && (
            <div className="h-full animate-fade">
              <AugmentsView
                catalog={catalog}
                selectedChampionId={augmentChampionFilter}
                detectedOptions={detectedAugments}
                onSelectChampionFilter={setAugmentChampionFilter}
              />
            </div>
          )}

          {tab === "settings" && (
            <div className="h-full animate-fade">
              <SettingsView
                catalog={catalog}
                cacheStatus={cacheStatus}
                lcuStatus={lcuStatus}
                fixtures={fixtures}
                config={config}
                overlayRunning={overlayRunning}
                updateState={updateState}
                onOpenShortcuts={() => setActiveDialog("keys")}
                onCheckForUpdates={() => checkForUpdates(true)}
                onInstallUpdate={handleInstallUpdate}
                onLaunchOverlay={handleLaunchOverlay}
                onStopOverlay={handleStopOverlay}
                onToggleOverlayLock={handleToggleOverlayLock}
                onUpdateConfig={handleUpdateConfig}
                onRefreshCache={handleRefreshCache}
                onRefreshLcu={handleRefreshLcu}
                onRecordFixture={handleRecordFixture}
                onReplayFixture={handleReplayFixture}
              />
            </div>
          )}
        </div>
      </main>

      {/* Variant B Persistent Bottom Utility Bar */}
      <footer className="ds-bottom-bar">
        <button
          type="button"
          className="ds-client-btn"
          title={`League Client · ${phaseLabel}`}
          onClick={() => setActiveDialog((cur) => (cur === "client" ? null : "client"))}
        >
          <i className={ledClass} />
          <span>{phaseLabel}</span>
          <ChevronsUpDown className="h-3.5 w-3.5 text-[#71717a]" />
        </button>

        {/* Pinned Champions Strip */}
        <div className="ds-pins">
          <div className="ds-pin-head">
            <span>Pinned</span>
            <button
              type="button"
              className="ds-pin-add"
              title="Pin or unpin champions"
              onClick={() => {
                setActiveDialog(null);
                setCmdMode("pin");
              }}
            >
              <Plus className="h-3.5 w-3.5" />
            </button>
          </div>
          <div className="ds-pin-list">
            {config.favoriteChampions.map((cid) => {
              const champ = catalog.champions.get(cid);
              if (!champ) return null;
              const isPicked = tab === "champion" && selectedChampion === cid;
              return (
                <button
                  key={cid}
                  type="button"
                  className={`ds-pin-item ${isPicked ? "is-picked" : ""}`}
                  title={`${champ.name} · Open build`}
                  onClick={() => openChampion(cid, null)}
                >
                  <img src={champ.iconUrl} alt={champ.name} draggable={false} />
                </button>
              );
            })}
            {config.favoriteChampions.length === 0 && (
              <span className="text-[11px] text-[#71717a]">Pin favorites with +</span>
            )}
          </div>
        </div>

        <div className="ds-space" />

        {/* Right Utility Tools */}
        <div className="ds-bottom-tools">
          <button
            type="button"
            className="ds-tool-btn"
            title="Keyboard shortcuts · ?"
            onClick={() => setActiveDialog((cur) => (cur === "keys" ? null : "keys"))}
          >
            <Keyboard className="h-3.5 w-3.5" />
            <span>Shortcuts</span>
          </button>

          <button
            type="button"
            className="ds-tool-btn"
            title="Send Feedback"
            onClick={() => {
              setActiveDialog(null);
              setFeedbackOpen(true);
            }}
          >
            <MessageSquarePlus className="h-3.5 w-3.5" />
            <span>Feedback</span>
          </button>

          <button
            type="button"
            className="ds-tool-btn"
            title="Settings"
            aria-current={tab === "settings" ? "page" : undefined}
            onClick={() => navigate("settings")}
          >
            <Settings className="h-3.5 w-3.5" />
            <span>Settings</span>
          </button>
        </div>
      </footer>

      {/* Utility Dialogs (HUD / League Client / Keyboard Shortcuts) */}
      {activeDialog && (
        <div
          className="ds-shade"
          onMouseDown={(e) => {
            if (e.target === e.currentTarget) setActiveDialog(null);
          }}
        >
          <section
            role="dialog"
            aria-modal="true"
            className="ds-dialog"
          >
            <div className="ds-dialog-head">
              <strong>
                {activeDialog === "hud"
                  ? "In-game overlay"
                  : activeDialog === "client"
                  ? "League Client"
                  : "Keyboard shortcuts"}
              </strong>
              <button
                type="button"
                className="ds-win-btn"
                title="Close"
                onClick={() => setActiveDialog(null)}
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            {activeDialog === "hud" && (
              <div className="space-y-1">
                <div className="ds-dialog-row">
                  <Layers className="h-4 w-4 text-[#a1a1aa]" />
                  <span>Overlay HUD</span>
                  <ToggleSwitch
                    checked={overlayRunning}
                    onChange={(next) => {
                      if (next) void handleLaunchOverlay();
                      else void handleStopOverlay();
                    }}
                  />
                </div>
                <div className="ds-dialog-row">
                  {overlayClickThrough ? (
                    <Lock className="h-4 w-4 text-[#a1a1aa]" />
                  ) : (
                    <LockOpen className="h-4 w-4 text-[#a1a1aa]" />
                  )}
                  <span>Click-through</span>
                  <ToggleSwitch
                    checked={overlayClickThrough}
                    onChange={() => void handleToggleOverlayLock()}
                  />
                </div>
                <button
                  type="button"
                  className="ds-dialog-row"
                  onClick={() => navigate("settings")}
                >
                  <Settings className="h-4 w-4 text-[#a1a1aa]" />
                  <span>Overlay settings</span>
                  <ArrowUpRight className="h-4 w-4 text-[#85858f]" />
                </button>
              </div>
            )}

            {activeDialog === "client" && (
              <div className="space-y-1">
                <div className="ds-dialog-row">
                  <i className={ledClass} />
                  <span>
                    {lcuStatus?.connected
                      ? `LCU Connected (:${lcuStatus.port})`
                      : "League Client not detected"}
                  </span>
                  <button
                    type="button"
                    className="ds-mini !h-7 !px-2.5 text-[11px]"
                    onClick={() => void handleRefreshLcu()}
                  >
                    <RefreshCw className="h-3 w-3" />
                    Check
                  </button>
                </div>

                {config.mockMode && (
                  <>
                    <div className="ds-eyebrow mt-2">Mock scenario</div>
                    {MOCK_SCENARIOS.map((sc) => {
                      const active = mockScenario === sc.id;
                      return (
                        <button
                          key={sc.id}
                          type="button"
                          className="ds-dialog-row"
                          onClick={() => void handleApplyMockScenario(sc.id)}
                        >
                          <i
                            className={`ds-led ${
                              sc.id === "aramMayhemInGame"
                                ? "is-ingame"
                                : sc.id === "disconnected"
                                ? "is-offline"
                                : ""
                            }`}
                          />
                          <span>{sc.label}</span>
                          <span className="text-[11px] text-[#85858f]">{sc.subtitle}</span>
                          {active && <Check className="h-3.5 w-3.5 text-[var(--ink)]" />}
                        </button>
                      );
                    })}
                  </>
                )}

                <button
                  type="button"
                  className="ds-dialog-row mt-1"
                  onClick={() => navigate("settings")}
                >
                  <Settings className="h-4 w-4 text-[#a1a1aa]" />
                  <span>LCU &amp; Fixtures settings</span>
                  <ArrowUpRight className="h-4 w-4 text-[#85858f]" />
                </button>
              </div>
            )}

            {activeDialog === "keys" && (
              <div className="space-y-0.5">
                {[
                  ["Search champions & pages", "Ctrl K"],
                  ["Switch workspace tabs", "Alt 1–4"],
                  ["Browse history", "Alt ← / →"],
                  ["Focus table search", "/"],
                  ["Close dialog", "Esc"],
                  ["Keyboard shortcuts", "?"],
                ].map(([label, shortcut]) => (
                  <div key={shortcut} className="ds-dialog-row !min-h-[36px]">
                    <span className="text-[#d4d4d8]">{label}</span>
                    <kbd className="ds-kbd">{shortcut}</kbd>
                  </div>
                ))}
              </div>
            )}
          </section>
        </div>
      )}

      {/* Quiet Toast */}
      {toast && (
        <div role="status" className="ds-toast">
          <Check className="h-3.5 w-3.5 text-[#4ade80]" />
          <span>{toast}</span>
        </div>
      )}

      {/* Command Palette (Global Finder & Pin Manager) */}
      <CommandPalette
        open={cmdMode !== null}
        catalog={catalog}
        mode={cmdMode ?? "find"}
        pinnedChampions={config.favoriteChampions}
        title={cmdMode === "pin" ? "Pinned champions" : undefined}
        placeholder={
          cmdMode === "pin"
            ? "Pin or unpin a champion..."
            : "Search champions or pages..."
        }
        onClose={() => setCmdMode(null)}
        onSelectChampion={(cid) => {
          if (cmdMode === "pin") {
            void handleTogglePin(cid);
          } else {
            openChampion(cid, null);
          }
        }}
        onSelectPage={(pageId) => navigate(pageId)}
      />

      <FeedbackModal
        open={feedbackOpen}
        onClose={() => setFeedbackOpen(false)}
        onToast={showToast}
      />
    </div>
  );
}
