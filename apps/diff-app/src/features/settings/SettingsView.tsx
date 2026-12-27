import { useState } from "react";
import {
  CircleDot,
  Download,
  Keyboard,
  Layers,
  Lock,
  Play,
  RefreshCw,
  Square,
} from "lucide-react";
import type { AppUpdateState } from "../../App";
import type {
  CacheStatus,
  FixtureSummary,
  GameMode,
  LcuStatus,
  UserConfig,
} from "../../bindings";
import { ToggleSwitch } from "../../components/ToggleSwitch";
import { ViewMasthead } from "../../components/ViewMasthead";
import type { CatalogIndex } from "../../lib/catalog";
import { modeLabel } from "../../lib/format";

interface SettingsViewProps {
  catalog: CatalogIndex;
  cacheStatus: CacheStatus | null;
  lcuStatus: LcuStatus | null;
  fixtures: FixtureSummary[];
  config: UserConfig;
  overlayRunning: boolean;
  updateState: AppUpdateState;
  onOpenShortcuts: () => void;
  onCheckForUpdates: () => Promise<void>;
  onInstallUpdate: () => Promise<void>;
  onLaunchOverlay: () => Promise<void>;
  onStopOverlay: () => Promise<void>;
  onToggleOverlayLock: () => Promise<void>;
  onUpdateConfig: (next: UserConfig) => Promise<void>;
  onRefreshCache: () => Promise<void>;
  onRefreshLcu: () => Promise<void>;
  onRecordFixture: (name: string | null) => Promise<void>;
  onReplayFixture: (id: string) => Promise<void>;
}

type SettingsTab = "general" | "overlay" | "developer";
const PREFERRED_MODES: GameMode[] = ["rankedSolo", "aramMayhem", "aram", "arena"];

export function SettingsView({
  catalog,
  cacheStatus,
  lcuStatus,
  fixtures,
  config,
  overlayRunning,
  updateState,
  onOpenShortcuts,
  onCheckForUpdates,
  onInstallUpdate,
  onLaunchOverlay,
  onStopOverlay,
  onToggleOverlayLock,
  onUpdateConfig,
  onRefreshCache,
  onRefreshLcu,
  onRecordFixture,
  onReplayFixture,
}: SettingsViewProps) {
  const [section, setSection] = useState<SettingsTab>("general");
  const [refreshing, setRefreshing] = useState(false);
  const [recording, setRecording] = useState(false);
  const [fixtureName, setFixtureName] = useState("");

  const handleRefresh = async () => {
    setRefreshing(true);
    try {
      await onRefreshCache();
    } finally {
      setRefreshing(false);
    }
  };

  const handleRecord = async () => {
    setRecording(true);
    try {
      await onRecordFixture(fixtureName.trim() || null);
      setFixtureName("");
    } finally {
      setRecording(false);
    }
  };

  return (
    <div className="flex h-full flex-col overflow-y-auto">
      <ViewMasthead title="Settings">
        <div className="ds-sets">
          <button
            type="button"
            aria-pressed={section === "general"}
            onClick={() => setSection("general")}
          >
            General
          </button>
          <button
            type="button"
            aria-pressed={section === "overlay"}
            onClick={() => setSection("overlay")}
          >
            Overlay HUD
          </button>
          <button
            type="button"
            aria-pressed={section === "developer"}
            onClick={() => setSection("developer")}
          >
            Data &amp; LCU
          </button>
        </div>
      </ViewMasthead>

      <div className="ds-sheet !max-w-[900px]">
        {section === "general" && (
          <div>
            <h2 className="ds-section-h2 !mt-1">Client automation</h2>
            <div className="divide-y divide-white/[0.055]">
              <ToggleRow
                label="Auto-import runes on lock-in"
                description="Push optimal runes to the League Client automatically when locking in."
                checked={config.autoImportRunes}
                onChange={(autoImportRunes) =>
                  void onUpdateConfig({ ...config, autoImportRunes })
                }
              />
              <ToggleRow
                label="Auto-import summoner spells"
                description="Assign recommended summoner spells in Champ Select."
                checked={config.autoImportSpells}
                onChange={(autoImportSpells) =>
                  void onUpdateConfig({ ...config, autoImportSpells })
                }
              />
              <div className="flex flex-wrap items-center justify-between gap-3 py-3.5">
                <div>
                  <div className="text-[13px] font-medium text-[#f4f4f6]">Default queue</div>
                  <div className="text-xs text-[#85858f]">
                    Queue selected when launching diff.
                  </div>
                </div>
                <div className="ds-sets">
                  {PREFERRED_MODES.map((m) => (
                    <button
                      key={m}
                      type="button"
                      aria-pressed={config.preferredMode === m}
                      onClick={() => void onUpdateConfig({ ...config, preferredMode: m })}
                    >
                      {modeLabel(m)}
                    </button>
                  ))}
                </div>
              </div>
              <button
                type="button"
                onClick={onOpenShortcuts}
                className="flex w-full items-center justify-between py-3.5 text-left transition-colors hover:text-white"
              >
                <div>
                  <div className="text-[13px] font-medium text-[#f4f4f6]">
                    Keyboard shortcuts
                  </div>
                  <div className="text-xs text-[#85858f]">
                    View all navigation and search hotkeys.
                  </div>
                </div>
                <Keyboard className="h-4 w-4 text-[#a1a1aa]" />
              </button>
            </div>

            <h2 className="ds-section-h2">App updates</h2>
            <div className="rounded-xl border border-white/[0.08] bg-[#0e0f14] p-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <div className="flex items-center gap-2">
                    <span className="text-[13px] font-semibold text-[#f4f4f6]">
                      Current version
                    </span>
                    <span className="ds-patch-pill">v{updateState.currentVersion}</span>
                  </div>
                  <p className="mt-1 text-xs text-[#85858f]">
                    {updateState.status === "checking" &&
                      "Checking GitHub Releases for updates…"}
                    {updateState.status === "downloading" &&
                      `Downloading v${updateState.version}${
                        updateState.progress != null ? ` (${updateState.progress}%)` : "…"
                      }`}
                    {updateState.status === "ready" &&
                      `Update v${updateState.version} downloaded and ready to install.`}
                    {updateState.status === "installing" &&
                      `Installing v${updateState.version} and restarting…`}
                    {updateState.status === "up-to-date" &&
                      "You are running the latest version."}
                    {updateState.status === "error" &&
                      (updateState.error || "Failed to check for updates.")}
                    {updateState.status === "idle" &&
                      "Updates download automatically in the background."}
                  </p>
                </div>

                {updateState.status === "ready" || updateState.status === "installing" ? (
                  <button
                    type="button"
                    onClick={() => void onInstallUpdate()}
                    disabled={updateState.status === "installing"}
                    className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[#4ade80]/15 px-3 text-xs font-semibold text-[#86efac] transition-colors hover:bg-[#4ade80]/25 disabled:opacity-50"
                  >
                    <Download className="h-3.5 w-3.5" />
                    {updateState.status === "installing"
                      ? "Installing…"
                      : `Restart & Update to v${updateState.version}`}
                  </button>
                ) : (
                  <button
                    type="button"
                    onClick={() => void onCheckForUpdates()}
                    disabled={
                      updateState.status === "checking" ||
                      updateState.status === "downloading"
                    }
                    className="ds-mini"
                  >
                    <RefreshCw
                      className={`h-3.5 w-3.5 ${
                        updateState.status === "checking" ||
                        updateState.status === "downloading"
                          ? "animate-spin"
                          : ""
                      }`}
                    />
                    {updateState.status === "checking"
                      ? "Checking…"
                      : updateState.status === "downloading"
                        ? "Downloading…"
                        : "Check for updates"}
                  </button>
                )}
              </div>

              {updateState.status === "downloading" && updateState.progress != null && (
                <div className="mt-3 h-1.5 w-full overflow-hidden rounded-full bg-white/[0.06]">
                  <div
                    className="h-full rounded-full bg-[#4ade80] transition-all duration-200"
                    style={{ width: `${updateState.progress}%` }}
                  />
                </div>
              )}

              {updateState.notes &&
                (updateState.status === "ready" || updateState.status === "downloading") && (
                  <div className="mt-3 whitespace-pre-line rounded-lg border border-white/[0.06] bg-[#09090b] px-3 py-2.5 text-xs leading-relaxed text-[#a1a1aa]">
                    {updateState.notes}
                  </div>
                )}
            </div>
          </div>
        )}

        {section === "overlay" && (
          <div>
            <h2 className="ds-section-h2 !mt-1">In-game overlay</h2>
            <div className="divide-y divide-white/[0.055]">
              <div className="flex flex-wrap items-center justify-between gap-3 py-3.5">
                <div>
                  <div className="text-[13px] font-medium text-[#f4f4f6]">
                    DX12 Overlay HUD
                  </div>
                  <div className="text-xs text-[#85858f]">
                    Transparent in-game overlay for live builds and augment picks.
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  {!overlayRunning ? (
                    <button
                      type="button"
                      className="ds-primary"
                      onClick={() => void onLaunchOverlay()}
                    >
                      <Layers className="h-3.5 w-3.5" />
                      Launch HUD
                    </button>
                  ) : (
                    <>
                      <button
                        type="button"
                        className="ds-mini"
                        onClick={() => void onToggleOverlayLock()}
                      >
                        <Lock className="h-3.5 w-3.5" />
                        Toggle lock
                      </button>
                      <button
                        type="button"
                        onClick={() => void onStopOverlay()}
                        className="inline-flex h-[33px] items-center gap-1.5 rounded-[7px] border border-[#f87171]/30 bg-[#f87171]/10 px-3 text-xs font-semibold text-[#f87171] hover:bg-[#f87171]/20"
                      >
                        <Square className="h-3.5 w-3.5" />
                        Stop
                      </button>
                    </>
                  )}
                </div>
              </div>
            </div>

            <h2 className="ds-section-h2">Overlay hotkeys</h2>
            <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <HotkeyItem keys="Hold TAB" label="Show Overlay" />
              <HotkeyItem keys="Ctrl + Shift + D" label="Pin / Unpin HUD" />
              <HotkeyItem keys="Ctrl + Shift + L" label="Toggle Click-Through" />
              <HotkeyItem keys="Ctrl + Shift + A" label="Focus Augment Search" />
            </div>
          </div>
        )}

        {section === "developer" && (
          <div>
            <div className="flex items-center justify-between">
              <h2 className="ds-section-h2 !mt-1">League Client (LCU) &amp; Fixtures</h2>
              <button
                type="button"
                className="ds-mini !h-8"
                onClick={() => void onRefreshLcu()}
              >
                <RefreshCw className="h-3 w-3" />
                Check LCU
              </button>
            </div>

            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
              <StatBox
                label="Status"
                value={lcuStatus?.connected ? "Connected" : "Waiting"}
              />
              <StatBox
                label="Port"
                value={lcuStatus?.port ? `:${lcuStatus.port}` : "—"}
              />
              <StatBox label="Phase" value={lcuStatus?.phase ?? "disconnected"} />
            </div>

            <div className="mt-3 divide-y divide-white/[0.055]">
              <ToggleRow
                label="Mock / Replay Mode"
                description="Show mock scenario switcher inside the League Client dialog in the bottom bar."
                checked={config.mockMode}
                onChange={(mockMode) => void onUpdateConfig({ ...config, mockMode })}
              />
            </div>

            <div className="mt-3 flex items-center gap-2">
              <input
                type="text"
                value={fixtureName}
                onChange={(e) => setFixtureName(e.target.value)}
                placeholder="Fixture label..."
                className="flex-1 rounded-lg border border-white/[0.09] bg-[#0e0f14] px-3 py-2 text-xs text-[#f4f4f6] placeholder:text-[#85858f] outline-none focus:border-[var(--ink)]"
              />
              <button
                type="button"
                onClick={() => void handleRecord()}
                disabled={recording || !lcuStatus?.connected}
                className="ds-mini"
              >
                <CircleDot className="h-3.5 w-3.5 text-[#f87171]" />
                {recording ? "Recording..." : "Record"}
              </button>
            </div>

            {fixtures.length > 0 && (
              <div className="mt-3 divide-y divide-white/[0.05] rounded-xl border border-white/[0.08] bg-[#0e0f14]">
                {fixtures.map((f) => (
                  <div
                    key={f.id}
                    className="flex items-center justify-between gap-3 px-3.5 py-2.5 text-xs"
                  >
                    <div className="min-w-0">
                      <div className="truncate font-medium text-[#f4f4f6]">{f.name}</div>
                      <div className="text-[11px] text-[#85858f]">
                        {modeLabel(f.mode)} · {f.phase}
                      </div>
                    </div>
                    <button
                      type="button"
                      onClick={() => void onReplayFixture(f.id)}
                      className="ds-mini !h-7 !px-2.5 text-[11px]"
                    >
                      <Play className="h-3 w-3" /> Replay
                    </button>
                  </div>
                ))}
              </div>
            )}

            <div className="mt-6 flex items-center justify-between">
              <h2 className="ds-section-h2 !my-0">Static Data &amp; Meta Server</h2>
              <button
                type="button"
                className="ds-mini !h-8"
                onClick={handleRefresh}
                disabled={refreshing}
              >
                <RefreshCw className={`h-3 w-3 ${refreshing ? "animate-spin" : ""}`} />
                Refresh Cache
              </button>
            </div>

            <div className="mt-3 grid grid-cols-2 gap-2.5 sm:grid-cols-4">
              <StatBox label="Patch" value={cacheStatus?.patch ?? catalog.patch} />
              <StatBox label="Champions" value={String(cacheStatus?.championsCount ?? 0)} />
              <StatBox label="Items" value={String(cacheStatus?.itemsCount ?? 0)} />
              <StatBox label="Augments" value={String(cacheStatus?.augmentsCount ?? 0)} />
            </div>

            <div className="mt-4 space-y-4">
              <div className="space-y-1.5">
                <label className="block text-xs font-medium text-[#e4e4e7]">
                  Remote Meta Server URL (diff-server)
                </label>
                <input
                  type="text"
                  value={config.metaServerUrl ?? ""}
                  onChange={(e) =>
                    void onUpdateConfig({
                      ...config,
                      metaServerUrl: e.target.value.trim() || null,
                    })
                  }
                  placeholder="http://127.0.0.1:3080"
                  className="w-full rounded-lg border border-white/[0.09] bg-[#0e0f14] px-3 py-2 font-mono text-xs text-[#f4f4f6] placeholder:text-[#71717a] outline-none focus:border-[var(--ink)]"
                />
              </div>

              <div className="space-y-1.5">
                <label className="block text-xs font-medium text-[#e4e4e7]">
                  Custom Discord Feedback Webhook (optional)
                </label>
                <p className="text-[11px] text-[#85858f]">
                  Leave empty to use the built-in feedback service.
                </p>
                <input
                  type="password"
                  value={config.feedbackWebhookUrl ?? ""}
                  onChange={(e) =>
                    void onUpdateConfig({
                      ...config,
                      feedbackWebhookUrl: e.target.value.trim() || null,
                    })
                  }
                  placeholder="https://discord.com/api/webhooks/..."
                  className="w-full rounded-lg border border-white/[0.09] bg-[#0e0f14] px-3 py-2 font-mono text-xs text-[#f4f4f6] placeholder:text-[#71717a] outline-none focus:border-[var(--ink)]"
                />
              </div>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}

function ToggleRow({
  label,
  description,
  checked,
  onChange,
}: {
  label: string;
  description: string;
  checked: boolean;
  onChange: (next: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-4 py-3.5">
      <div>
        <div className="text-[13px] font-medium text-[#f4f4f6]">{label}</div>
        <div className="text-xs text-[#85858f]">{description}</div>
      </div>
      <ToggleSwitch checked={checked} onChange={onChange} />
    </div>
  );
}

function HotkeyItem({ keys, label }: { keys: string; label: string }) {
  return (
    <div className="flex items-center justify-between rounded-lg border border-white/[0.08] bg-[#0e0f14] px-3.5 py-2.5 text-xs">
      <span className="text-[#d4d4d8]">{label}</span>
      <kbd className="ds-kbd !ml-0">{keys}</kbd>
    </div>
  );
}

function StatBox({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg border border-white/[0.08] bg-[#0e0f14] px-3.5 py-2.5">
      <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[#85858f]">
        {label}
      </div>
      <div className="mt-1 font-mono text-xs font-semibold text-[#f4f4f6]">{value}</div>
    </div>
  );
}
