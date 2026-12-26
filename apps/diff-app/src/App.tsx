import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import { check, type Update } from "@tauri-apps/plugin-updater";
import {
  FlaskConical,
  Layers,
  Lock,
  MessageSquarePlus,
  Minus,
  RefreshCw,
  Search,
  Settings,
  Square,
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
import { FooterTicks } from "./components/SignalMatrix";
import { indexCatalog } from "./lib/catalog";
import { TierListView } from "./features/tierlist/TierListView";
import { ChampionView } from "./features/champion/ChampionView";
import { AugmentsView } from "./features/augments/AugmentsView";
import { DraftBanner } from "./features/draft/DraftBanner";
import { DraftView } from "./features/draft/DraftView";
import { SettingsView } from "./features/settings/SettingsView";

type Tab = "tierlist" | "champion" | "draft" | "augments" | "settings";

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

const NAV_TABS: Array<{ id: Exclude<Tab, "settings">; label: string }> = [
  { id: "tierlist", label: "Tier List" },
  { id: "champion", label: "Builds" },
  { id: "draft", label: "Draft" },
  { id: "augments", label: "Augments" },
];

const MOCK_SCENARIOS: Array<{ id: MockScenario; label: string }> = [
  { id: "disconnected", label: "Mock Off" },
  { id: "rankedChampSelect", label: "Ranked Draft" },
  { id: "aramMayhemChampSelect", label: "ARAM Mayhem Draft" },
  { id: "aramMayhemInGame", label: "ARAM Mayhem In-Game" },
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

export function App() {
  const [tab, setTab] = useState<Tab>("tierlist");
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
  const [selectedChampion, setSelectedChampion] = useState<ChampionId>(103);
  const [selectedRole, setSelectedRole] = useState<Role | null>("mid");
  const [augmentChampionFilter, setAugmentChampionFilter] = useState<ChampionId | null>(null);
  const [detectedAugments, setDetectedAugments] = useState<AugmentId[]>([]);
  const [mockScenario, setMockScenario] = useState<MockScenario>("disconnected");
  const [overlayRunning, setOverlayRunning] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const [cmdOpen, setCmdOpen] = useState(false);
  const [feedbackOpen, setFeedbackOpen] = useState(false);
  const [mockMenuOpen, setMockMenuOpen] = useState(false);
  const [hudMenuOpen, setHudMenuOpen] = useState(false);

  const [updateState, setUpdateState] = useState<AppUpdateState>({
    currentVersion: "0.1.0",
    status: "idle",
  });
  const updateRef = useRef<Update | null>(null);
  const updateBusyRef = useRef(false);
  const updateReadyRef = useRef(false);

  const catalog = useMemo(() => indexCatalog(rawCatalog), [rawCatalog]);

  const showToast = useCallback((msg: string) => {
    setToast(msg);
    setTimeout(() => setToast((cur) => (cur === msg ? null : cur)), 2800);
  }, []);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setCmdOpen((v) => !v);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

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

  // Check for app updates on startup and periodically in the background.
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
      // Stop diff-overlay.exe first so Windows releases the file lock before NSIS overwrites it.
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
    const saved = await commands.updateUserConfig(next);
    setConfig(saved);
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
      setHudMenuOpen(false);
      showToast(msg);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleStopOverlay = async () => {
    try {
      const msg = await commands.stopOverlay();
      setOverlayRunning(false);
      setHudMenuOpen(false);
      showToast(msg);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleToggleOverlayLock = async () => {
    await commands.sendOverlayCommand({ type: "toggleClickThrough" });
    setHudMenuOpen(false);
    showToast("Toggled overlay click-through");
  };

  const handleApplyMockScenario = async (scenario: MockScenario) => {
    setMockScenario(scenario);
    setMockMenuOpen(false);
    if (scenario !== "aramMayhemInGame") {
      setDetectedAugments([]);
    }
    const snap = await commands.applyMockScenario(scenario);
    setSnapshot(snap);
    if (scenario === "aramMayhemInGame") {
      setMode("aramMayhem");
      setAugmentChampionFilter(222);
      setTab("augments");
      showToast("Simulated ARAM Mayhem in-game roll");
    } else if (scenario === "rankedChampSelect") {
      showToast("Simulated Ranked Champ Select");
    } else if (scenario === "aramMayhemChampSelect") {
      showToast("Simulated ARAM Mayhem Draft");
    } else {
      showToast("Mock off");
    }
  };

  const openChampion = (id: ChampionId, role: Role | null, targetMode?: GameMode) => {
    setSelectedChampion(id);
    setSelectedRole(role);
    if (targetMode) setMode(targetMode);
    setTab("champion");
  };

  const phaseDot =
    snapshot.phase === "inGame"
      ? "bg-[#60a5fa]"
      : snapshot.phase === "champSelect"
      ? "bg-[#4ade80]"
      : lcuStatus?.connected
      ? "bg-[#4ade80]"
      : "bg-[#52525b]";

  const phaseLabel =
    snapshot.phase === "inGame"
      ? "In Game"
      : snapshot.phase === "champSelect"
      ? "Champ Select"
      : lcuStatus?.connected
      ? "Connected"
      : "Offline";

  return (
    <div
      className="flex h-screen w-screen flex-col overflow-hidden bg-[#0e0e10] text-[#f2f2f3]"
      onClick={() => {
        if (mockMenuOpen) setMockMenuOpen(false);
        if (hudMenuOpen) setHudMenuOpen(false);
      }}
    >
      {/* Clean Top Navigation Bar (integrated frameless desktop chrome) */}
      <header
        data-tauri-drag-region
        className="relative z-30 flex h-12 shrink-0 items-center justify-between gap-4 border-b border-white/[0.07] bg-[#111114] px-5"
      >
        {/* Left: Wordmark + Primary Navigation */}
        <div className="flex items-center gap-7" data-tauri-drag-region>
          <button
            onClick={() => setTab("tierlist")}
            className="flex items-baseline gap-2 focus:outline-none"
          >
            <span className="text-[15px] font-semibold tracking-tight text-white">diff</span>
            <span className="font-mono text-[11px] text-[#71717a]">{catalog.patch}</span>
          </button>

          <nav className="flex items-center gap-1">
            {NAV_TABS.map((t) => {
              const active = tab === t.id;
              return (
                <button
                  key={t.id}
                  onClick={() => setTab(t.id)}
                  className={`relative px-3 py-1.5 text-[13px] font-medium transition-colors ${
                    active ? "text-white" : "text-[#8e8e98] hover:text-[#d4d4d8]"
                  }`}
                >
                  {t.label}
                  {active && (
                    <span className="absolute -bottom-[9px] left-2 right-2 h-[2px] rounded-full bg-[#f2f2f3]" />
                  )}
                </button>
              );
            })}
          </nav>
        </div>

        {/* Center: Search Trigger */}
        <button
          onClick={() => setCmdOpen(true)}
          className="hidden h-8 w-full max-w-[300px] items-center justify-between rounded-lg border border-white/[0.07] bg-[#16161a] px-3 text-xs text-[#71717a] transition-colors hover:border-white/[0.14] hover:text-[#a1a1aa] md:flex"
        >
          <span className="inline-flex items-center gap-2">
            <Search className="h-3.5 w-3.5" />
            Search champion...
          </span>
          <kbd className="font-mono text-[10px] text-[#52525b]">Ctrl K</kbd>
        </button>

        {/* Right: Quiet LCU status + HUD + Mock (if enabled) + Settings + Window Controls */}
        <div className="flex items-center gap-2">
          <div className="hidden items-center gap-1.5 px-2 text-[11.5px] text-[#a1a1aa] lg:flex">
            <span className={`h-1.5 w-1.5 rounded-full ${phaseDot}`} />
            <span>{phaseLabel}</span>
          </div>

          {/* Overlay HUD Button */}
          <div className="relative" onClick={(e) => e.stopPropagation()}>
            <button
              onClick={() => {
                if (!overlayRunning) {
                  void handleLaunchOverlay();
                } else {
                  setHudMenuOpen((v) => !v);
                  setMockMenuOpen(false);
                }
              }}
              className={`inline-flex h-7 items-center gap-1.5 rounded-md border px-2.5 text-xs font-medium transition-colors ${
                overlayRunning
                  ? "border-white/25 bg-white/[0.09] text-white"
                  : "border-white/[0.08] bg-[#16161a] text-[#a1a1aa] hover:border-white/[0.16] hover:text-white"
              }`}
            >
              <Layers className="h-3.5 w-3.5" />
              {overlayRunning ? "HUD On" : "HUD"}
            </button>

            {hudMenuOpen && overlayRunning && (
              <div className="absolute right-0 top-full mt-1.5 w-44 rounded-lg border border-white/[0.1] bg-[#16161a] p-1 shadow-xl">
                <button
                  onClick={() => void handleToggleOverlayLock()}
                  className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-xs text-[#e4e4e7] hover:bg-white/[0.06]"
                >
                  <Lock className="h-3.5 w-3.5 text-[#a1a1aa]" />
                  Toggle Lock
                </button>
                <button
                  onClick={() => void handleStopOverlay()}
                  className="flex w-full items-center gap-2 rounded-md px-2.5 py-1.5 text-left text-xs text-[#e57373] hover:bg-white/[0.06]"
                >
                  <Square className="h-3.5 w-3.5" />
                  Stop Overlay
                </button>
              </div>
            )}
          </div>

          {/* Mock Scenarios (small icon, only when mockMode is enabled) */}
          {config.mockMode && (
            <div className="relative" onClick={(e) => e.stopPropagation()}>
              <button
                onClick={() => {
                  setMockMenuOpen((v) => !v);
                  setHudMenuOpen(false);
                }}
                title="Mock Scenarios"
                className={`flex h-7 w-7 items-center justify-center rounded-md border transition-colors ${
                  mockScenario !== "disconnected"
                    ? "border-[#e6b968]/40 bg-[#e6b968]/10 text-[#e6b968]"
                    : "border-transparent text-[#71717a] hover:bg-white/[0.06] hover:text-[#d4d4d8]"
                }`}
              >
                <FlaskConical className="h-3.5 w-3.5" />
              </button>

              {mockMenuOpen && (
                <div className="absolute right-0 top-full mt-1.5 w-48 rounded-lg border border-white/[0.1] bg-[#16161a] p-1 shadow-xl">
                  {MOCK_SCENARIOS.map((sc) => (
                    <button
                      key={sc.id}
                      onClick={() => void handleApplyMockScenario(sc.id)}
                      className={`flex w-full items-center justify-between rounded-md px-2.5 py-1.5 text-left text-xs transition-colors ${
                        mockScenario === sc.id
                          ? "bg-white/[0.08] font-medium text-white"
                          : "text-[#a1a1aa] hover:bg-white/[0.05] hover:text-white"
                      }`}
                    >
                      {sc.label}
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}

          {/* Update Status / Ready Button */}
          {(updateState.status === "ready" || updateState.status === "installing") &&
            updateState.version && (
              <button
                onClick={() => void handleInstallUpdate()}
                disabled={updateState.status === "installing"}
                title={`Restart to install v${updateState.version}`}
                className="flex h-7 items-center gap-1.5 rounded-md bg-[#4ade80]/15 px-2 text-[11px] font-medium text-[#86efac] transition-colors hover:bg-[#4ade80]/25 disabled:opacity-60"
              >
                <RefreshCw
                  className={`h-3 w-3 ${updateState.status === "installing" ? "animate-spin" : ""}`}
                />
                {updateState.status === "installing"
                  ? "Installing…"
                  : `Update v${updateState.version}`}
              </button>
            )}

          {/* Feedback Button */}
          <button
            onClick={() => setFeedbackOpen(true)}
            title="Send Feedback"
            className="flex h-7 w-7 items-center justify-center rounded-md text-[#71717a] transition-colors hover:bg-white/[0.06] hover:text-[#d4d4d8]"
          >
            <MessageSquarePlus className="h-3.5 w-3.5" />
          </button>

          {/* Settings Gear */}
          <button
            onClick={() => setTab("settings")}
            title="Settings"
            className={`flex h-7 w-7 items-center justify-center rounded-md transition-colors ${
              tab === "settings"
                ? "bg-white/[0.09] text-white"
                : "text-[#71717a] hover:bg-white/[0.06] hover:text-[#d4d4d8]"
            }`}
          >
            <Settings className="h-3.5 w-3.5" />
          </button>

          {/* Subtle divider + Native Window Controls */}
          <div className="ml-1 flex items-center gap-0.5 border-l border-white/[0.07] pl-2">
            <button
              onClick={() => void handleWindowAction("min")}
              title="Minimize"
              className="flex h-7 w-7 items-center justify-center rounded text-[#71717a] hover:bg-white/[0.06] hover:text-white"
            >
              <Minus className="h-3.5 w-3.5" />
            </button>
            <button
              onClick={() => void handleWindowAction("max")}
              title="Maximize"
              className="flex h-7 w-7 items-center justify-center rounded text-[#71717a] hover:bg-white/[0.06] hover:text-white"
            >
              <Square className="h-3 w-3" />
            </button>
            <button
              onClick={() => void handleWindowAction("close")}
              title="Close"
              className="flex h-7 w-7 items-center justify-center rounded text-[#71717a] hover:bg-[#dc2626] hover:text-white"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>
      </header>

      {/* Live Match Context Bar */}
      <DraftBanner
        snapshot={snapshot}
        catalog={catalog}
        onJumpToChampion={(cid, m) => openChampion(cid, null, m)}
        onJumpToDraft={() => setTab("draft")}
      />

      {/* Main Content */}
      <main className="relative flex flex-1 flex-col overflow-hidden">
        <div className="relative z-10 flex-1 overflow-hidden">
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
                onModeChange={setMode}
                onSelectChampion={(cid, r) => openChampion(cid, r)}
                onBack={() => setTab("tierlist")}
                onToast={showToast}
              />
            </div>
          )}

          {tab === "draft" && (
            <div className="h-full animate-fade">
              <DraftView
                catalog={catalog}
                liveDraft={snapshot.draft}
                onSelectChampion={(cid, r, m) => openChampion(cid, r, m)}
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

        {/* Single quiet Totalis-inspired micro-tick horizon at the bottom edge */}
        <div className="pointer-events-none shrink-0 border-t border-white/[0.04] bg-[#0e0e10]">
          <FooterTicks />
        </div>

        {/* Quiet Toast */}
        {toast && (
          <div className="pointer-events-none fixed bottom-6 right-6 z-50 rounded-lg border border-white/[0.12] bg-[#18181d] px-3.5 py-2 text-xs font-medium text-[#f2f2f3] shadow-2xl animate-fade">
            {toast}
          </div>
        )}
      </main>

      <CommandPalette
        open={cmdOpen}
        catalog={catalog}
        onClose={() => setCmdOpen(false)}
        onSelectChampion={(cid) => openChampion(cid, null)}
      />

      <FeedbackModal
        open={feedbackOpen}
        webhookConfigured={Boolean(config.feedbackWebhookUrl?.trim())}
        onClose={() => setFeedbackOpen(false)}
        onOpenSettings={() => setTab("settings")}
        onToast={showToast}
      />
    </div>
  );
}
