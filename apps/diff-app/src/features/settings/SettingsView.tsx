import { useState } from "react";
import {
  CircleDot,
  Database,
  Download,
  Layers,
  Lock,
  Play,
  Radio,
  RefreshCw,
  SlidersHorizontal,
  Square,
  Terminal,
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
    <div className="h-full overflow-y-auto">
      <div className="mx-auto max-w-[980px] px-6 py-6">
        <h1 className="mb-5 text-xl font-semibold tracking-tight text-white">Settings</h1>

        <div className="grid grid-cols-1 gap-6 md:grid-cols-[190px_1fr]">
          <nav className="flex flex-row gap-1 md:flex-col">
            <SectionTab
              active={section === "general"}
              icon={<SlidersHorizontal className="h-3.5 w-3.5" />}
              label="General"
              onClick={() => setSection("general")}
            />
            <SectionTab
              active={section === "overlay"}
              icon={<Layers className="h-3.5 w-3.5" />}
              label="Overlay HUD"
              onClick={() => setSection("overlay")}
            />
            <SectionTab
              active={section === "developer"}
              icon={<Terminal className="h-3.5 w-3.5" />}
              label="Data & LCU"
              onClick={() => setSection("developer")}
            />
          </nav>

          <div className="space-y-4">
            {section === "general" && (
              <>
                <section className="rounded-2xl border border-white/[0.06] bg-[#131317] p-5">
                  <h2 className="text-xs font-semibold text-[#e4e4e7]">Client Automation</h2>

                  <div className="mt-3 divide-y divide-white/[0.06]">
                    <ToggleRow
                      label="Auto-Import Runes on Lock-In"
                      description="Push optimal runes to the League Client automatically when locking in."
                      checked={config.autoImportRunes}
                      onChange={(autoImportRunes) =>
                        void onUpdateConfig({ ...config, autoImportRunes })
                      }
                    />
                    <ToggleRow
                      label="Auto-Import Summoner Spells"
                      description="Assign recommended summoner spells in Champ Select."
                      checked={config.autoImportSpells}
                      onChange={(autoImportSpells) =>
                        void onUpdateConfig({ ...config, autoImportSpells })
                      }
                    />
                  </div>

                  <div className="mt-4 border-t border-white/[0.06] pt-4">
                    <div className="text-xs font-medium text-[#f2f2f3]">Default Queue</div>
                    <div className="mt-2.5 flex flex-wrap gap-1.5">
                      {PREFERRED_MODES.map((m) => (
                        <button
                          key={m}
                          onClick={() => void onUpdateConfig({ ...config, preferredMode: m })}
                          className={`rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors ${
                            config.preferredMode === m
                              ? "border-white/25 bg-[#23232a] text-white"
                              : "border-white/[0.07] bg-[#16161b] text-[#8e8e98] hover:text-white"
                          }`}
                        >
                          {modeLabel(m)}
                        </button>
                      ))}
                    </div>
                  </div>
                </section>

                <section className="space-y-3 rounded-2xl border border-white/[0.06] bg-[#131317] p-5">
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div>
                      <div className="flex items-center gap-2">
                        <h2 className="text-xs font-semibold text-[#e4e4e7]">App Updates</h2>
                        <span className="rounded bg-white/[0.06] px-1.5 py-0.5 font-mono text-[10.5px] text-[#a1a1aa]">
                          v{updateState.currentVersion}
                        </span>
                      </div>
                      <p className="mt-1 text-xs text-[#71717a]">
                        {updateState.status === "checking" && "Checking GitHub Releases for updates…"}
                        {updateState.status === "downloading" &&
                          `Downloading v${updateState.version}${
                            updateState.progress != null ? ` (${updateState.progress}%)` : "…"
                          }`}
                        {updateState.status === "ready" &&
                          `Update v${updateState.version} downloaded and ready to install.`}
                        {updateState.status === "installing" &&
                          `Installing v${updateState.version} and restarting…`}
                        {updateState.status === "up-to-date" && "You are running the latest version."}
                        {updateState.status === "error" &&
                          (updateState.error || "Failed to check for updates.")}
                        {updateState.status === "idle" &&
                          "Updates download automatically in the background."}
                      </p>
                    </div>

                    <div className="flex items-center gap-2">
                      {updateState.status === "ready" || updateState.status === "installing" ? (
                        <button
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
                          onClick={() => void onCheckForUpdates()}
                          disabled={
                            updateState.status === "checking" ||
                            updateState.status === "downloading"
                          }
                          className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-white/[0.08] bg-[#18181e] px-3 text-xs font-medium text-[#d4d4d8] transition-colors hover:text-white disabled:opacity-50"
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
                              : "Check for Updates"}
                        </button>
                      )}
                    </div>
                  </div>

                  {updateState.status === "downloading" && updateState.progress != null && (
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/[0.06]">
                      <div
                        className="h-full rounded-full bg-[#4ade80] transition-all duration-200"
                        style={{ width: `${updateState.progress}%` }}
                      />
                    </div>
                  )}

                  {updateState.notes &&
                    (updateState.status === "ready" || updateState.status === "downloading") && (
                      <div className="rounded-xl border border-white/[0.05] bg-[#101013] px-3.5 py-2.5 text-[11.5px] leading-relaxed text-[#a1a1aa] whitespace-pre-line">
                        {updateState.notes}
                      </div>
                    )}
                </section>
              </>
            )}

            {section === "overlay" && (
              <section className="space-y-4 rounded-2xl border border-white/[0.06] bg-[#131317] p-5">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <h2 className="text-xs font-semibold text-[#e4e4e7]">In-Game Overlay HUD</h2>
                    <p className="mt-1 text-xs text-[#71717a]">
                      Native DX12 transparent overlay for live builds and augments.
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    {!overlayRunning ? (
                      <button
                        onClick={() => void onLaunchOverlay()}
                        className="inline-flex h-8 items-center gap-1.5 rounded-lg bg-[#f2f2f3] px-3.5 text-xs font-semibold text-[#0e0e10] hover:bg-white"
                      >
                        <Layers className="h-3.5 w-3.5" />
                        Launch HUD
                      </button>
                    ) : (
                      <>
                        <button
                          onClick={() => void onToggleOverlayLock()}
                          className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-white/[0.1] bg-[#1a1a20] px-3 text-xs font-medium text-[#e4e4e7] hover:bg-[#23232b]"
                        >
                          <Lock className="h-3.5 w-3.5" />
                          Toggle Lock
                        </button>
                        <button
                          onClick={() => void onStopOverlay()}
                          className="inline-flex h-8 items-center gap-1.5 rounded-lg border border-[#e57373]/30 bg-[#e57373]/10 px-3 text-xs font-medium text-[#e57373]"
                        >
                          <Square className="h-3.5 w-3.5" />
                          Stop
                        </button>
                      </>
                    )}
                  </div>
                </div>

                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  <HotkeyItem keys="Hold TAB" label="Show Overlay" />
                  <HotkeyItem keys="Ctrl + Shift + D" label="Pin / Unpin HUD" />
                  <HotkeyItem keys="Ctrl + Shift + L" label="Toggle Click-Through" />
                  <HotkeyItem keys="Ctrl + Shift + A" label="Focus Augment Search" />
                </div>
              </section>
            )}

            {section === "developer" && (
              <>
                <section className="space-y-4 rounded-2xl border border-white/[0.06] bg-[#131317] p-5">
                  <div className="flex items-center justify-between">
                    <div className="flex items-center gap-2">
                      <Radio
                        className={`h-4 w-4 ${
                          lcuStatus?.connected ? "text-[#4ade80]" : "text-[#71717a]"
                        }`}
                      />
                      <h2 className="text-xs font-semibold text-[#e4e4e7]">
                        League Client (LCU) & Fixtures
                      </h2>
                    </div>
                    <button
                      onClick={() => void onRefreshLcu()}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-white/[0.08] bg-[#18181e] px-2.5 py-1 text-xs text-[#d4d4d8] hover:text-white"
                    >
                      <RefreshCw className="h-3 w-3" /> Check LCU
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

                  <div className="border-t border-white/[0.06] pt-2">
                    <ToggleRow
                      label="Mock / Replay Mode"
                      description="Enable mock scenario menu in the top bar for offline testing."
                      checked={config.mockMode}
                      onChange={(mockMode) => void onUpdateConfig({ ...config, mockMode })}
                    />
                  </div>

                  <div className="flex items-center gap-2">
                    <input
                      type="text"
                      value={fixtureName}
                      onChange={(e) => setFixtureName(e.target.value)}
                      placeholder="Fixture label..."
                      className="flex-1 rounded-lg border border-white/[0.08] bg-[#0e0e10] px-3 py-1.5 text-xs text-[#f2f2f3] placeholder:text-[#71717a] outline-none focus:border-white/25"
                    />
                    <button
                      onClick={() => void handleRecord()}
                      disabled={recording || !lcuStatus?.connected}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-white/[0.1] bg-[#1a1a20] px-3 py-1.5 text-xs font-medium text-[#e4e4e7] disabled:opacity-40"
                    >
                      <CircleDot className="h-3.5 w-3.5 text-[#e57373]" />
                      {recording ? "Recording..." : "Record"}
                    </button>
                  </div>

                  <div className="divide-y divide-white/[0.05] rounded-xl border border-white/[0.06] bg-[#101013]">
                    {fixtures.map((f) => (
                      <div
                        key={f.id}
                        className="flex items-center justify-between gap-3 px-3.5 py-2.5 text-xs"
                      >
                        <div className="min-w-0">
                          <div className="truncate font-medium text-[#e4e4e7]">{f.name}</div>
                          <div className="text-[11px] text-[#71717a]">
                            {modeLabel(f.mode)} · {f.phase}
                          </div>
                        </div>
                        <button
                          onClick={() => void onReplayFixture(f.id)}
                          className="inline-flex shrink-0 items-center gap-1 rounded-md border border-white/[0.1] bg-[#1a1a20] px-2.5 py-1 text-[11px] font-medium text-[#f2f2f3] hover:bg-[#24242c]"
                        >
                          <Play className="h-3 w-3" /> Replay
                        </button>
                      </div>
                    ))}
                  </div>
                </section>

                <section className="space-y-4 rounded-2xl border border-white/[0.06] bg-[#131317] p-5">
                  <div className="flex items-center justify-between">
                    <div className="flex items-center gap-2">
                      <Database className="h-4 w-4 text-[#a1a1aa]" />
                      <h2 className="text-xs font-semibold text-[#e4e4e7]">
                        Static Data & Meta Server
                      </h2>
                    </div>
                    <button
                      onClick={handleRefresh}
                      disabled={refreshing}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-white/[0.08] bg-[#18181e] px-2.5 py-1 text-xs text-[#d4d4d8] hover:text-white disabled:opacity-50"
                    >
                      <RefreshCw className={`h-3 w-3 ${refreshing ? "animate-spin" : ""}`} />
                      Refresh Cache
                    </button>
                  </div>

                  <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4">
                    <StatBox label="Patch" value={cacheStatus?.patch ?? catalog.patch} />
                    <StatBox label="Champions" value={String(cacheStatus?.championsCount ?? 0)} />
                    <StatBox label="Items" value={String(cacheStatus?.itemsCount ?? 0)} />
                    <StatBox label="Augments" value={String(cacheStatus?.augmentsCount ?? 0)} />
                  </div>

                  <div className="space-y-1.5 border-t border-white/[0.06] pt-3">
                    <div className="text-xs font-medium text-[#e4e4e7]">
                      Remote Meta Server URL (diff-server)
                    </div>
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
                      className="w-full rounded-lg border border-white/[0.08] bg-[#0e0e10] px-3 py-1.5 font-mono text-xs text-[#f2f2f3] placeholder:text-[#52525b] outline-none focus:border-white/25"
                    />
                  </div>

                  <div className="space-y-1.5 border-t border-white/[0.06] pt-3">
                    <div className="text-xs font-medium text-[#e4e4e7]">
                      Discord Feedback Webhook URL
                    </div>
                    <p className="text-[11px] text-[#71717a]">
                      Create a webhook in your Discord server (Channel Settings → Integrations → Webhooks) and paste the URL here.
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
                      className="w-full rounded-lg border border-white/[0.08] bg-[#0e0e10] px-3 py-1.5 font-mono text-xs text-[#f2f2f3] placeholder:text-[#52525b] outline-none focus:border-white/25"
                    />
                  </div>
                </section>
              </>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

function SectionTab({
  active,
  icon,
  label,
  onClick,
}: {
  active: boolean;
  icon: React.ReactNode;
  label: string;
  onClick: () => void;
}) {
  return (
    <button
      onClick={onClick}
      className={`flex items-center gap-2 rounded-lg px-3 py-2 text-left text-xs font-medium transition-colors ${
        active
          ? "bg-white/[0.08] text-white"
          : "text-[#8e8e98] hover:bg-white/[0.04] hover:text-[#e4e4e7]"
      }`}
    >
      {icon}
      {label}
    </button>
  );
}

function StatBox({ label, value }: { label: string; value: string }) {
  return (
    <div className="rounded-lg border border-white/[0.05] bg-[#101013] px-3 py-2">
      <div className="text-[10.5px] text-[#71717a]">{label}</div>
      <div className="mt-0.5 truncate font-mono text-sm font-medium text-[#f2f2f3] tabular-nums">
        {value}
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
    <div className="flex items-center justify-between gap-4 py-3">
      <div>
        <div className="text-xs font-medium text-[#f2f2f3]">{label}</div>
        <div className="mt-0.5 text-[11.5px] text-[#71717a]">{description}</div>
      </div>
      <ToggleSwitch checked={checked} onChange={onChange} ariaLabel={label} />
    </div>
  );
}

function HotkeyItem({ keys, label }: { keys: string; label: string }) {
  return (
    <div className="flex items-center justify-between rounded-lg border border-white/[0.05] bg-[#101013] px-3 py-2 text-xs">
      <span className="text-[#a1a1aa]">{label}</span>
      <kbd className="rounded bg-white/[0.07] px-1.5 py-0.5 font-mono text-[10.5px] text-[#e4e4e7]">
        {keys}
      </kbd>
    </div>
  );
}
