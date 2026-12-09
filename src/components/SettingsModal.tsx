import React, { useCallback, useEffect, useState } from "react";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  AppWindow,
  BookOpen,
  Check,
  Download,
  ExternalLink,
  FolderOpen,
  Gamepad2,
  Image as ImageIcon,
  Keyboard,
  Layers,
  Maximize2,
  Minimize2,
  Minus,
  Monitor,
  Moon,
  Pencil,
  Pin,
  Plus,
  RefreshCw,
  Settings,
  Sliders,
  Snowflake,
  Sparkles,
  Sun,
  Trash2,
  X,
} from "lucide-react";
import { ACCENT_PRESETS } from "../theme";
import { AppConfig, AppSettings, UpdateCheckResult } from "../types";

interface SettingsModalProps {
  config: AppConfig;
  syncingStores: boolean;
  onSyncStores: () => Promise<void>;
  onPreviewSettings?: (draft: AppSettings) => void;
  onConfigUpdated: (cfg: AppConfig) => void;
  onClose: () => void;
  standalone?: boolean;
}

type SettingsTab = "capsule" | "hub" | "capsules" | "libraries" | "references";

function withDefaults(s: AppSettings): AppSettings {
  return {
    ...s,
    capsuleTheme: s.capsuleTheme ?? s.theme ?? "dark",
    capsuleOpacity: s.capsuleOpacity ?? s.glassOpacity ?? 0.78,
    capsuleAccentColor: s.capsuleAccentColor ?? "cyan",
    capsulePosition: s.capsulePosition ?? "bottom",
    capsuleVisibleCount: s.capsuleVisibleCount ?? 5,
    capsuleIconScale: s.capsuleIconScale ?? 1.0,
    capsuleShowLabels: s.capsuleShowLabels ?? true,
    capsuleMacosDock: s.capsuleMacosDock ?? true,
    capsuleSnow: s.capsuleSnow ?? true,
    accentColor: s.accentColor ?? "indigo",
    borderRadius: s.borderRadius ?? "normal",
    hubTheme: s.hubTheme ?? s.theme ?? "dark",
    hubOpacity: s.hubOpacity ?? s.glassOpacity ?? 0.55,
    hubAccentColor: s.hubAccentColor ?? s.accentColor ?? "indigo",
    hubAcrylic: s.hubAcrylic ?? false,
    hubBackgroundPath: s.hubBackgroundPath ?? null,
    hubBackgroundDim: s.hubBackgroundDim ?? 0.55,
    hubBackgroundBlur: s.hubBackgroundBlur ?? 0,
    hubHoverBackCover: s.hubHoverBackCover ?? true,
    hubBox3d: s.hubBox3d ?? false,
    hubSnow: s.hubSnow ?? true,
    hubShowBadges: s.hubShowBadges ?? true,
  };
}

function formatKeyEventToShortcut(e: KeyboardEvent): string | null {
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");

  const ignoreKeys = ["Control", "Alt", "Shift", "Meta", "OS"];
  if (ignoreKeys.includes(e.key)) return null;
  if (mods.length === 0) return null;

  let keyPart = "";
  if (e.code === "Space" || e.key === " ") {
    keyPart = "Space";
  } else if (/^Key([A-Z])$/.test(e.code)) {
    keyPart = e.code.slice(3);
  } else if (/^Digit([0-9])$/.test(e.code)) {
    keyPart = e.code.slice(5);
  } else if (/^F([1-9]|1[0-2])$/.test(e.key)) {
    keyPart = e.key;
  } else if (e.key === "Tab" || e.key === "Escape" || e.key === "Enter") {
    keyPart = e.key;
  } else if (e.key.length === 1 && /[a-zA-Z0-9]/.test(e.key)) {
    keyPart = e.key.toUpperCase();
  } else {
    return null;
  }

  return [...mods, keyPart].join("+");
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  config,
  syncingStores,
  onSyncStores,
  onPreviewSettings,
  onConfigUpdated,
  onClose,
  standalone = false,
}) => {
  const [tab, setTab] = useState<SettingsTab>("capsule");
  const [draft, setDraft] = useState<AppSettings>(() =>
    withDefaults(config.settings)
  );
  const [recordingTarget, setRecordingTarget] = useState<
    | { kind: "capsule" }
    | { kind: "games" }
    | { kind: "subcapsule"; capsuleId: string }
    | null
  >(null);
  const [saving, setSaving] = useState(false);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [updateInfo, setUpdateInfo] = useState<UpdateCheckResult | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [isMaximized, setIsMaximized] = useState(false);

  useEffect(() => {
    if (!standalone) return;
    const syncMax = () => {
      void getCurrentWebviewWindow()
        .isMaximized()
        .then(setIsMaximized)
        .catch(() => {});
    };
    syncMax();
    window.addEventListener("resize", syncMax);
    return () => window.removeEventListener("resize", syncMax);
  }, [standalone]);

  const handleCheckUpdates = useCallback(async (quiet = false) => {
    setCheckingUpdate(true);
    if (!quiet) {
      setErrorMsg(null);
    }
    try {
      const res = await invoke<UpdateCheckResult>("check_for_updates");
      setUpdateInfo(res);
      if (!quiet) {
        setStatusMsg(
          res.hasUpdate
            ? `Nueva versión v${res.latestVersion} disponible en GitHub.`
            : `FloatingAX está actualizado (v${res.currentVersion}).`
        );
      }
    } catch (err) {
      if (!quiet) {
        setErrorMsg(String(err));
      }
    } finally {
      setCheckingUpdate(false);
    }
  }, []);

  useEffect(() => {
    void handleCheckUpdates(true);
  }, [handleCheckUpdates]);

  const handleInstallUpdate = async () => {
    if (!updateInfo) return;
    if (!updateInfo.downloadUrl) {
      await invoke("open_external_url", { url: updateInfo.releaseUrl });
      return;
    }
    setInstallingUpdate(true);
    setErrorMsg(null);
    setStatusMsg("Descargando instalador y actualizando en segundo plano…");
    try {
      await invoke("install_app_update", {
        downloadUrl: updateInfo.downloadUrl,
      });
    } catch (err) {
      setErrorMsg(String(err));
      setInstallingUpdate(false);
    }
  };

  // Capsules management
  const [newCapsuleName, setNewCapsuleName] = useState("");
  const [renamingId, setRenamingId] = useState<string | null>(null);
  const [renameText, setRenameText] = useState("");
  const [creatingShortcutFor, setCreatingShortcutFor] = useState<string | null>(
    null
  );

  useEffect(() => {
    setDraft(withDefaults(config.settings));
  }, [config.settings]);

  const updateDraft = (updater: (prev: AppSettings) => AppSettings) => {
    setDraft((prev) => {
      const next = updater(prev);
      onPreviewSettings?.(next);
      return next;
    });
  };

  // Interactive global shortcut recorder
  useEffect(() => {
    if (!recordingTarget) return;

    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        setRecordingTarget(null);
        return;
      }
      const formatted = formatKeyEventToShortcut(e);
      if (!formatted) return;

      if (recordingTarget.kind === "capsule") {
        updateDraft((prev) => ({ ...prev, shortcutCapsule: formatted }));
      } else if (recordingTarget.kind === "games") {
        updateDraft((prev) => ({ ...prev, shortcutGames: formatted }));
      } else {
        const cid = recordingTarget.capsuleId;
        setErrorMsg(null);
        setStatusMsg(null);
        void invoke<AppConfig>("set_capsule_hotkey", {
          capsuleId: cid,
          hotkey: formatted,
        })
          .then((updated) => {
            onConfigUpdated(updated);
            setStatusMsg(`Atajo ${formatted} asignado correctamente.`);
          })
          .catch((err) => setErrorMsg(String(err)));
      }
      setRecordingTarget(null);
    };

    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [recordingTarget, onConfigUpdated]);

  const applyDraftSettings = async (nextDraft?: AppSettings) => {
    setSaving(true);
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      const updated = await invoke<AppConfig>("update_app_settings", {
        settings: nextDraft ?? draft,
      });
      onConfigUpdated(updated);
      setStatusMsg("Ajustes guardados y aplicados.");
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleSaveForm = async (e: React.FormEvent) => {
    e.preventDefault();
    await applyDraftSettings();
  };

  const handlePickHubBg = async () => {
    setErrorMsg(null);
    try {
      const updated = await invoke<AppConfig | null>(
        "pick_and_set_hub_background"
      );
      if (updated) {
        onConfigUpdated(updated);
        updateDraft((p) => ({
          ...p,
          hubBackgroundPath: updated.settings.hubBackgroundPath ?? null,
        }));
        setStatusMsg("Fondo personalizado aplicado al Hub.");
      }
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleClearHubBg = async () => {
    setErrorMsg(null);
    try {
      const updated = await invoke<AppConfig>("clear_hub_background");
      onConfigUpdated(updated);
      updateDraft((p) => ({ ...p, hubBackgroundPath: null }));
      setStatusMsg("Fondo personalizado quitado.");
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleCreateCapsule = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newCapsuleName.trim()) return;
    setErrorMsg(null);
    try {
      const updated = await invoke<AppConfig>("create_capsule", {
        name: newCapsuleName.trim(),
      });
      onConfigUpdated(updated);
      setNewCapsuleName("");
      setStatusMsg("Cápsula creada.");
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleRenameCapsule = async (capsuleId: string) => {
    if (!renameText.trim()) return;
    setErrorMsg(null);
    try {
      const updated = await invoke<AppConfig>("rename_capsule", {
        capsuleId,
        newName: renameText.trim(),
      });
      onConfigUpdated(updated);
      setRenamingId(null);
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleDeleteCapsule = async (capsuleId: string) => {
    setErrorMsg(null);
    try {
      const updated = await invoke<AppConfig>("delete_capsule", { capsuleId });
      onConfigUpdated(updated);
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleClearCapsuleHotkey = async (capsuleId: string) => {
    setErrorMsg(null);
    try {
      const updated = await invoke<AppConfig>("set_capsule_hotkey", {
        capsuleId,
        hotkey: null,
      });
      onConfigUpdated(updated);
      setStatusMsg("Atajo de cápsula eliminado.");
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleCreateShortcut = async (
    kind: "capsule" | "games",
    capsuleId?: string
  ) => {
    const key = kind === "games" ? "games" : capsuleId ?? "main";
    setCreatingShortcutFor(key);
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      const path = await invoke<string>("create_pin_shortcut", {
        targetKind: kind,
        capsuleId: capsuleId ?? null,
      });
      const filename = path.split("/").pop() ?? path;
      setStatusMsg(
        `Acceso creado en tu Escritorio: "${filename}". Clic derecho → Anclar a la barra de tareas.`
      );
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setCreatingShortcutFor(null);
    }
  };

  const handleCreateAllShortcuts = async () => {
    setCreatingShortcutFor("all");
    setErrorMsg(null);
    setStatusMsg(null);
    try {
      const paths = await invoke<string[]>("create_all_pin_shortcuts");
      setStatusMsg(
        `Se crearon ${paths.length} accesos directos en tu Escritorio listos para anclar.`
      );
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setCreatingShortcutFor(null);
    }
  };

  const visibleCount = draft.capsuleVisibleCount ?? 5;
  const capsuleOpacity = draft.capsuleOpacity ?? 0.78;
  const hubOpacity = draft.hubOpacity ?? 0.55;

  return (
    <div
      onClick={standalone ? undefined : onClose}
      className={
        standalone
          ? "w-full h-full flex items-stretch justify-stretch"
          : "absolute inset-0 z-50 bg-slate-950/30 flex items-center justify-center p-4"
      }
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className={
          standalone
            ? "w-full h-full bg-[#0f1420] border border-white/15 shadow-2xl flex flex-col overflow-hidden text-xs text-slate-200"
            : "w-[700px] max-h-[500px] rounded-2xl bg-[#111622] border border-white/15 shadow-2xl flex flex-col overflow-hidden text-xs text-slate-200"
        }
      >
        {/* Row 1: Draggable Title Bar + Updater + Maximize + Close */}
        <div
          onMouseDown={(e) => {
            if (
              standalone &&
              e.button === 0 &&
              !(e.target as HTMLElement).closest("button,input")
            ) {
              try {
                void getCurrentWebviewWindow().startDragging();
              } catch {
                // Ignore outside Tauri
              }
            }
          }}
          className={`relative z-50 flex items-center justify-between px-4 py-2.5 border-b border-white/10 bg-[#0b0f19] shrink-0 gap-2 ${
            standalone ? "cursor-grab active:cursor-grabbing" : ""
          }`}
        >
          <div className="flex items-center gap-2 shrink-0">
            <Settings className="w-4 h-4 text-indigo-400" />
            <span className="font-semibold text-white">
              FloatingAX — Configuración
            </span>
          </div>

          {/* Corner Updater Status + Check Button + Maximize + Close */}
          <div className="relative z-50 pr-1 flex items-center gap-1.5 shrink-0">
            {updateInfo?.hasUpdate ? (
              <button
                type="button"
                disabled={installingUpdate}
                onClick={() => void handleInstallUpdate()}
                className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-amber-500 hover:bg-amber-400 disabled:opacity-60 text-slate-950 font-semibold text-[11px] shadow-[0_2px_10px_rgba(245,158,11,0.45)] transition-colors whitespace-nowrap"
                title={`Descargar e instalar v${updateInfo.latestVersion} sin desinstalar`}
              >
                <Download className="w-3 h-3 shrink-0" />
                <span>
                  {installingUpdate
                    ? "Instalando…"
                    : `Actualizar versión v${updateInfo.latestVersion}`}
                </span>
              </button>
            ) : updateInfo ? (
              <span
                title={`Versión actual: v${updateInfo.currentVersion}`}
                className="inline-flex items-center gap-1 px-2 py-1 rounded-lg bg-emerald-500/20 border border-emerald-400/45 text-emerald-300 font-semibold text-[10.5px] whitespace-nowrap"
              >
                <Check className="w-3 h-3 shrink-0" />
                <span>Actualizado</span>
              </span>
            ) : null}

            <button
              type="button"
              disabled={checkingUpdate || installingUpdate}
              onClick={() => void handleCheckUpdates(false)}
              title="Buscar actualización en GitHub Releases"
              className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-white/[0.06] hover:bg-white/14 border border-white/10 text-[10.5px] text-slate-200 whitespace-nowrap"
            >
              <RefreshCw
                className={`w-3 h-3 text-sky-300 ${
                  checkingUpdate ? "animate-spin" : ""
                }`}
              />
              <span>Buscar actualización</span>
            </button>

            {standalone && (
              <button
                type="button"
                onClick={() => {
                  try {
                    void getCurrentWebviewWindow().toggleMaximize();
                  } catch {
                    // Ignore outside Tauri
                  }
                }}
                title={isMaximized ? "Restaurar tamaño" : "Maximizar"}
                className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-white/10 shrink-0"
              >
                {isMaximized ? (
                  <Minimize2 className="w-3.5 h-3.5" />
                ) : (
                  <Maximize2 className="w-3.5 h-3.5" />
                )}
              </button>
            )}

            <button
              type="button"
              onClick={onClose}
              title="Cerrar"
              className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-white/10 shrink-0"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* Row 2: Dedicated Scrollable Navigation Tabs Bar (wheel OR click-drag scrollbar) */}
        <div
          onWheel={(e) => {
            if (e.deltaY !== 0) {
              e.currentTarget.scrollLeft += e.deltaY;
            }
          }}
          className="w-full overflow-x-auto tabs-scroll px-4 pt-2 pb-1.5 border-b border-white/10 bg-[#0d121d] shrink-0"
        >
          <div className="flex items-center gap-1.5 w-max">
            {[
              { id: "capsule" as const, label: "Cápsula", icon: Sliders },
              { id: "hub" as const, label: "Hub de Juegos", icon: Gamepad2 },
              {
                id: "capsules" as const,
                label: "Cápsulas y Taskbar",
                icon: Layers,
              },
              {
                id: "libraries" as const,
                label: "Sistema y Tiendas",
                icon: Sparkles,
              },
              {
                id: "references" as const,
                label: "Referencias",
                icon: BookOpen,
              },
            ].map((item) => {
              const Icon = item.icon;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setTab(item.id)}
                  className={`flex items-center gap-1.5 px-3 py-1.5 rounded-lg text-[11.5px] font-medium transition-colors whitespace-nowrap shrink-0 ${
                    tab === item.id
                      ? "bg-indigo-500/30 text-white border border-indigo-400/55 shadow-sm"
                      : "bg-white/[0.03] border border-white/[0.07] text-slate-300 hover:text-white hover:bg-white/[0.08]"
                  }`}
                >
                  <Icon className="w-3.5 h-3.5" />
                  <span>{item.label}</span>
                </button>
              );
            })}
          </div>
        </div>

        {/* Status / Error Banner */}
        {(statusMsg || errorMsg) && (
          <div
            className={`px-4 py-1.5 text-[11px] border-b shrink-0 ${
              errorMsg
                ? "bg-rose-500/15 border-rose-400/25 text-rose-200"
                : "bg-emerald-500/15 border-emerald-400/25 text-emerald-200"
            }`}
          >
            {errorMsg ?? statusMsg}
          </div>
        )}

        {/* Body */}
        <div className="flex-1 overflow-y-auto hub-scroll p-4">
          {/* TAB 1: ONLY CAPSULE */}
          {tab === "capsule" && (
            <form
              onSubmit={(e) => void handleSaveForm(e)}
              className="space-y-3.5"
            >
              <div className="text-[11px] text-sky-300/90 bg-sky-500/10 border border-sky-400/25 rounded-xl px-3 py-1.5">
                Estas opciones afectan únicamente a la <strong>barra Cápsula</strong> ({draft.shortcutCapsule}).
              </div>

              {/* Capsule Theme & Accent */}
              <div className="grid grid-cols-2 gap-3">
                <div className="space-y-1.5">
                  <label className="text-[11px] font-medium text-slate-300">
                    Tema de la Cápsula
                  </label>
                  <div className="grid grid-cols-3 gap-1.5">
                    {[
                      { id: "dark", label: "Oscuro", icon: Moon },
                      { id: "light", label: "Claro", icon: Sun },
                      { id: "system", label: "Sistema", icon: Monitor },
                    ].map((item) => {
                      const Icon = item.icon;
                      const active = (draft.capsuleTheme ?? "dark") === item.id;
                      return (
                        <button
                          key={item.id}
                          type="button"
                          onClick={() =>
                            updateDraft((p) => ({ ...p, capsuleTheme: item.id }))
                          }
                          className={`flex items-center justify-center gap-1 py-1.5 rounded-xl border transition-all text-[11px] ${
                            active
                              ? "bg-sky-500/25 border-sky-400/70 text-white"
                              : "bg-white/[0.04] border-white/10 text-slate-300 hover:bg-white/[0.08]"
                          }`}
                        >
                          <Icon className="w-3 h-3" />
                          <span>{item.label}</span>
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div className="space-y-1.5">
                  <label className="text-[11px] font-medium text-slate-300">
                    Color de acento de la Cápsula
                  </label>
                  <div className="flex items-center justify-between gap-1.5 px-2.5 py-1.5 rounded-xl bg-white/[0.03] border border-white/10">
                    {ACCENT_PRESETS.map((preset) => {
                      const selected =
                        (draft.capsuleAccentColor ?? "cyan") === preset.id;
                      return (
                        <button
                          key={preset.id}
                          type="button"
                          title={preset.label}
                          onClick={() =>
                            updateDraft((p) => ({
                              ...p,
                              capsuleAccentColor: preset.id,
                            }))
                          }
                          style={{ backgroundColor: preset.hex }}
                          className={`w-5 h-5 rounded-full transition-transform ${
                            selected
                              ? "scale-110 ring-2 ring-white ring-offset-2 ring-offset-[#121723]"
                              : "opacity-75 hover:opacity-100"
                          }`}
                        />
                      );
                    })}
                  </div>
                </div>
              </div>

              {/* Capsule Opacity & Win32 Blur */}
              <div className="grid grid-cols-2 gap-3">
                <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-[11px] text-slate-300">
                      Opacidad de la Cápsula (5% – 98%)
                    </span>
                    <span className="text-[11px] font-semibold text-sky-300">
                      {Math.round(capsuleOpacity * 100)}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0.05}
                    max={0.98}
                    step={0.01}
                    value={capsuleOpacity}
                    onChange={(e) =>
                      updateDraft((p) => ({
                        ...p,
                        capsuleOpacity: Number(e.target.value),
                      }))
                    }
                    className="w-full accent-sky-400 cursor-pointer"
                  />
                </div>

                <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-2">
                  <div>
                    <div className="text-[11px] font-medium text-slate-200">
                      Desenfoque nativo en Cápsula
                    </div>
                    <div className="text-[10px] text-slate-400">
                      Efecto vidrio esmerilado con recorte redondo
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() =>
                      updateDraft((p) => ({
                        ...p,
                        useNativeAcrylicCapsule: !p.useNativeAcrylicCapsule,
                      }))
                    }
                    className={`w-9 h-5 rounded-full transition-colors p-0.5 shrink-0 ${
                      draft.useNativeAcrylicCapsule
                        ? "bg-sky-500"
                        : "bg-white/15"
                    }`}
                  >
                    <div
                      className={`w-4 h-4 rounded-full bg-white transition-transform ${
                        draft.useNativeAcrylicCapsule
                          ? "translate-x-4"
                          : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>
              </div>

              {/* Capsule Position */}
              <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 space-y-2">
                <div className="text-[11px] font-medium text-white">
                  Posición en pantalla
                </div>
                <div className="grid grid-cols-4 gap-2">
                  {[
                    { id: "bottom", label: "Abajo" },
                    { id: "top", label: "Arriba" },
                    { id: "left", label: "Izquierda" },
                    { id: "right", label: "Derecha" },
                  ].map((pos) => {
                    const active =
                      (draft.capsulePosition ?? "bottom") === pos.id;
                    return (
                      <button
                        key={pos.id}
                        type="button"
                        onClick={() =>
                          updateDraft((p) => ({ ...p, capsulePosition: pos.id }))
                        }
                        className={`py-1.5 rounded-xl border text-[11px] font-medium transition-all ${
                          active
                            ? "bg-sky-500/25 border-sky-400/70 text-white"
                            : "bg-white/[0.04] border-white/10 text-slate-300 hover:bg-white/[0.08]"
                        }`}
                      >
                        {pos.label}
                      </button>
                    );
                  })}
                </div>
              </div>

              {/* Visible Apps Count */}
              <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 space-y-2">
                <div className="flex items-center justify-between">
                  <div>
                    <div className="text-[11px] font-medium text-white">
                      Apps visibles en la Cápsula
                    </div>
                    <div className="text-[10.5px] text-slate-400">
                      Base: 5. Expande a 7 o 9, o reduce a 3.
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5">
                    <button
                      type="button"
                      onClick={() =>
                        updateDraft((p) => ({
                          ...p,
                          capsuleVisibleCount: Math.max(
                            3,
                            (p.capsuleVisibleCount ?? 5) - 1
                          ),
                        }))
                      }
                      className="p-1.5 rounded-lg bg-white/[0.06] hover:bg-white/15 border border-white/10 text-slate-200"
                    >
                      <Minus className="w-3 h-3" />
                    </button>
                    <span className="w-7 text-center font-semibold text-sky-300">
                      {visibleCount}
                    </span>
                    <button
                      type="button"
                      onClick={() =>
                        updateDraft((p) => ({
                          ...p,
                          capsuleVisibleCount: Math.min(
                            9,
                            (p.capsuleVisibleCount ?? 5) + 1
                          ),
                        }))
                      }
                      className="p-1.5 rounded-lg bg-white/[0.06] hover:bg-white/15 border border-white/10 text-slate-200"
                    >
                      <Plus className="w-3 h-3" />
                    </button>
                  </div>
                </div>

                <div className="grid grid-cols-4 gap-2">
                  {[3, 5, 7, 9].map((preset) => (
                    <button
                      key={preset}
                      type="button"
                      onClick={() =>
                        updateDraft((p) => ({
                          ...p,
                          capsuleVisibleCount: preset,
                        }))
                      }
                      className={`py-1 rounded-lg border text-[11px] font-medium ${
                        visibleCount === preset
                          ? "bg-sky-500/25 border-sky-400/70 text-white"
                          : "bg-white/[0.04] border-white/10 text-slate-300 hover:bg-white/[0.08]"
                      }`}
                    >
                      {preset} apps{preset === 5 ? " (base)" : ""}
                    </button>
                  ))}
                </div>
              </div>

              {/* Icon scale, labels & hotkey */}
              <div className="grid grid-cols-3 gap-2.5">
                <div className="p-2.5 rounded-xl bg-white/[0.03] border border-white/10 space-y-1.5">
                  <div className="flex items-center justify-between text-[11px]">
                    <span className="text-slate-300">Tamaño íconos</span>
                    <span className="font-semibold text-sky-300">
                      {Math.round((draft.capsuleIconScale ?? 1.0) * 100)}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0.8}
                    max={1.2}
                    step={0.05}
                    value={draft.capsuleIconScale ?? 1.0}
                    onChange={(e) =>
                      updateDraft((p) => ({
                        ...p,
                        capsuleIconScale: Number(e.target.value),
                      }))
                    }
                    className="w-full accent-sky-400 cursor-pointer"
                  />
                </div>

                <div className="p-2.5 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-2">
                  <span className="text-[11px] text-slate-200">
                    Mostrar nombres
                  </span>
                  <button
                    type="button"
                    onClick={() =>
                      updateDraft((p) => ({
                        ...p,
                        capsuleShowLabels: !(p.capsuleShowLabels ?? true),
                      }))
                    }
                    className={`w-9 h-5 rounded-full transition-colors p-0.5 shrink-0 ${
                      (draft.capsuleShowLabels ?? true)
                        ? "bg-sky-500"
                        : "bg-white/15"
                    }`}
                  >
                    <div
                      className={`w-4 h-4 rounded-full bg-white transition-transform ${
                        (draft.capsuleShowLabels ?? true)
                          ? "translate-x-4"
                          : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>

                <div className="p-2.5 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-1.5">
                  <span className="text-[11px] text-slate-300 flex items-center gap-1">
                    <Keyboard className="w-3 h-3 text-sky-300" />
                    Atajo
                  </span>
                  <button
                    type="button"
                    onClick={() => setRecordingTarget({ kind: "capsule" })}
                    className={`px-2 py-0.5 rounded text-[10.5px] font-mono border ${
                      recordingTarget?.kind === "capsule"
                        ? "bg-amber-500/25 border-amber-400 text-amber-200 animate-pulse"
                        : "bg-black/35 border-white/15 text-sky-200 hover:border-sky-400/60"
                    }`}
                  >
                    {recordingTarget?.kind === "capsule"
                      ? "Teclas..."
                      : draft.shortcutCapsule}
                  </button>
                </div>
              </div>

              {/* macOS dynamic bubble & Christmas snow toggles */}
              <div className="grid grid-cols-2 gap-3">
                <div className="p-2.5 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-2">
                  <div>
                    <div className="text-[11px] font-medium text-white">
                      Burbuja dinámica macOS
                    </div>
                    <div className="text-[10px] text-slate-400">
                      Agranda ícono al pasar cursor
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() =>
                      updateDraft((p) => ({
                        ...p,
                        capsuleMacosDock: !(p.capsuleMacosDock ?? true),
                      }))
                    }
                    className={`w-9 h-5 rounded-full transition-colors p-0.5 shrink-0 ${
                      (draft.capsuleMacosDock ?? true)
                        ? "bg-sky-500"
                        : "bg-white/15"
                    }`}
                  >
                    <div
                      className={`w-4 h-4 rounded-full bg-white transition-transform ${
                        (draft.capsuleMacosDock ?? true)
                          ? "translate-x-4"
                          : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>

                <div className="p-2.5 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-2">
                  <div>
                    <div className="text-[11px] font-medium text-white flex items-center gap-1.5">
                      <Snowflake className="w-3.5 h-3.5 text-sky-300" />
                      <span>Efecto navideño de nieve</span>
                    </div>
                    <div className="text-[10px] text-slate-400">
                      Copos cayendo en la cápsula
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() =>
                      updateDraft((p) => ({
                        ...p,
                        capsuleSnow: !(p.capsuleSnow ?? true),
                      }))
                    }
                    className={`w-9 h-5 rounded-full transition-colors p-0.5 shrink-0 ${
                      (draft.capsuleSnow ?? true)
                        ? "bg-sky-500"
                        : "bg-white/15"
                    }`}
                  >
                    <div
                      className={`w-4 h-4 rounded-full bg-white transition-transform ${
                        (draft.capsuleSnow ?? true)
                          ? "translate-x-4"
                          : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>
              </div>

              <div className="flex justify-end pt-1">
                <button
                  type="submit"
                  disabled={saving}
                  className="px-4 py-1.5 rounded-lg bg-sky-500/85 hover:bg-sky-500 text-white font-medium"
                >
                  {saving ? "Aplicando..." : "Guardar cambios de Cápsula"}
                </button>
              </div>
            </form>
          )}

          {/* TAB 2: ONLY GAMES HUB */}
          {tab === "hub" && (
            <form
              onSubmit={(e) => void handleSaveForm(e)}
              className="space-y-3.5"
            >
              <div className="text-[11px] text-indigo-300/95 bg-indigo-500/10 border border-indigo-400/25 rounded-xl px-3 py-1.5">
                Estas opciones afectan únicamente al <strong>Hub de Juegos</strong> ({draft.shortcutGames}) con vista previa en vivo detrás.
              </div>

              {/* Hub Theme & Accent Color */}
              <div className="grid grid-cols-2 gap-3">
                <div className="space-y-1.5">
                  <label className="text-[11px] font-medium text-slate-300">
                    Tema del Hub de Juegos
                  </label>
                  <div className="grid grid-cols-3 gap-1.5">
                    {[
                      { id: "dark", label: "Oscuro", icon: Moon },
                      { id: "light", label: "Claro", icon: Sun },
                      { id: "system", label: "Sistema", icon: Monitor },
                    ].map((item) => {
                      const Icon = item.icon;
                      const active = (draft.hubTheme ?? "dark") === item.id;
                      return (
                        <button
                          key={item.id}
                          type="button"
                          onClick={() =>
                            updateDraft((p) => ({ ...p, hubTheme: item.id }))
                          }
                          className={`flex items-center justify-center gap-1 py-1.5 rounded-xl border transition-all text-[11px] ${
                            active
                              ? "bg-indigo-500/25 border-indigo-400/70 text-white"
                              : "bg-white/[0.04] border-white/10 text-slate-300 hover:bg-white/[0.08]"
                          }`}
                        >
                          <Icon className="w-3 h-3" />
                          <span>{item.label}</span>
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div className="space-y-1.5">
                  <label className="text-[11px] font-medium text-slate-300">
                    Color de acento del Hub
                  </label>
                  <div className="flex items-center justify-between gap-1.5 px-2.5 py-1.5 rounded-xl bg-white/[0.03] border border-white/10">
                    {ACCENT_PRESETS.map((preset) => {
                      const selected =
                        (draft.hubAccentColor ?? "indigo") === preset.id;
                      return (
                        <button
                          key={preset.id}
                          type="button"
                          title={preset.label}
                          onClick={() =>
                            updateDraft((p) => ({
                              ...p,
                              hubAccentColor: preset.id,
                            }))
                          }
                          style={{ backgroundColor: preset.hex }}
                          className={`w-5 h-5 rounded-full transition-transform ${
                            selected
                              ? "scale-110 ring-2 ring-white ring-offset-2 ring-offset-[#121723]"
                              : "opacity-75 hover:opacity-100"
                          }`}
                        />
                      );
                    })}
                  </div>
                </div>
              </div>

              {/* Hub Opacity 5%-98% + Win32 Blur behind Hub */}
              <div className="grid grid-cols-2 gap-3">
                <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 space-y-2">
                  <div className="flex items-center justify-between">
                    <span className="text-[11px] text-slate-300">
                      Opacidad del Hub (5% – 98%)
                    </span>
                    <span className="text-[11px] font-semibold text-indigo-300">
                      {Math.round(hubOpacity * 100)}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0.05}
                    max={0.98}
                    step={0.01}
                    value={hubOpacity}
                    onChange={(e) =>
                      updateDraft((p) => ({
                        ...p,
                        hubOpacity: Number(e.target.value),
                      }))
                    }
                    className="w-full accent-indigo-400 cursor-pointer"
                  />
                </div>

                <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-2">
                  <div>
                    <div className="text-[11px] font-medium text-slate-200">
                      Desenfoque detrás del Hub (Blur)
                    </div>
                    <div className="text-[10px] text-slate-400">
                      Apagado = transparencia pura; Encendido = vidrio blur
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() =>
                      updateDraft((p) => ({
                        ...p,
                        hubAcrylic: !(p.hubAcrylic ?? false),
                      }))
                    }
                    className={`w-9 h-5 rounded-full transition-colors p-0.5 shrink-0 ${
                      (draft.hubAcrylic ?? false)
                        ? "bg-indigo-500"
                        : "bg-white/15"
                    }`}
                  >
                    <div
                      className={`w-4 h-4 rounded-full bg-white transition-transform ${
                        (draft.hubAcrylic ?? false)
                          ? "translate-x-4"
                          : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>
              </div>

              {/* Hub Border Radius & Shortcut */}
              <div className="grid grid-cols-2 gap-3">
                <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 space-y-1.5">
                  <span className="block text-[11px] text-slate-300">
                    Bordes del Hub
                  </span>
                  <div className="grid grid-cols-3 gap-1.5">
                    {[
                      { id: "compact", label: "Compacto" },
                      { id: "normal", label: "Normal" },
                      { id: "soft", label: "Suave" },
                    ].map((r) => (
                      <button
                        key={r.id}
                        type="button"
                        onClick={() =>
                          updateDraft((p) => ({ ...p, borderRadius: r.id }))
                        }
                        className={`py-1 rounded-lg border text-[11px] ${
                          (draft.borderRadius ?? "normal") === r.id
                            ? "bg-indigo-500/25 border-indigo-400/70 text-white"
                            : "bg-white/[0.04] border-white/10 text-slate-300 hover:bg-white/[0.08]"
                        }`}
                      >
                        {r.label}
                      </button>
                    ))}
                  </div>
                </div>

                <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-2">
                  <span className="text-[11px] text-slate-300 flex items-center gap-1.5">
                    <Keyboard className="w-3.5 h-3.5 text-indigo-300" />
                    Atajo del Hub de Juegos
                  </span>
                  <button
                    type="button"
                    onClick={() => setRecordingTarget({ kind: "games" })}
                    className={`px-2.5 py-1 rounded text-[11px] font-mono border ${
                      recordingTarget?.kind === "games"
                        ? "bg-amber-500/25 border-amber-400 text-amber-200 animate-pulse"
                        : "bg-black/35 border-white/15 text-indigo-200 hover:border-indigo-400/60"
                    }`}
                  >
                    {recordingTarget?.kind === "games"
                      ? "Pulsa teclas..."
                      : draft.shortcutGames}
                  </button>
                </div>
              </div>

              {/* Box 3D View & Hover Back Cover (LaunchBox) */}
              <div className="grid grid-cols-2 gap-3">
                <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-2">
                  <div>
                    <div className="text-[11px] font-medium text-white">
                      Vista Box 3D (cajas con lomo)
                    </div>
                    <div className="text-[10px] text-slate-400">
                      Muestra carátulas como cajas físicas 3D
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() =>
                      updateDraft((p) => ({
                        ...p,
                        hubBox3d: !(p.hubBox3d ?? false),
                      }))
                    }
                    className={`w-9 h-5 rounded-full transition-colors p-0.5 shrink-0 ${
                      (draft.hubBox3d ?? false) ? "bg-indigo-500" : "bg-white/15"
                    }`}
                  >
                    <div
                      className={`w-4 h-4 rounded-full bg-white transition-transform ${
                        (draft.hubBox3d ?? false)
                          ? "translate-x-4"
                          : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>

                <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-2">
                  <div>
                    <div className="text-[11px] font-medium text-white">
                      Contraportada al pasar cursor
                    </div>
                    <div className="text-[10px] text-slate-400">
                      Gira la caja para ver la parte trasera
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() =>
                      updateDraft((p) => ({
                        ...p,
                        hubHoverBackCover: !(p.hubHoverBackCover ?? true),
                      }))
                    }
                    className={`w-9 h-5 rounded-full transition-colors p-0.5 shrink-0 ${
                      (draft.hubHoverBackCover ?? true)
                        ? "bg-indigo-500"
                        : "bg-white/15"
                    }`}
                  >
                    <div
                      className={`w-4 h-4 rounded-full bg-white transition-transform ${
                        (draft.hubHoverBackCover ?? true)
                          ? "translate-x-4"
                          : "translate-x-0"
                      }`}
                    />
                  </button>
                </div>
              </div>

              {/* Christmas Snowfall toggle for Hub */}
              <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-2">
                <div>
                  <div className="text-[11px] font-medium text-white flex items-center gap-1.5">
                    <Snowflake className="w-3.5 h-3.5 text-sky-300" />
                    <span>Efecto navideño de nieve</span>
                  </div>
                  <div className="text-[10px] text-slate-400">
                    Copos suaves animándose solo mientras el Hub está visible
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() =>
                    updateDraft((p) => ({
                      ...p,
                      hubSnow: !(p.hubSnow ?? true),
                    }))
                  }
                  className={`w-9 h-5 rounded-full transition-colors p-0.5 shrink-0 ${
                    (draft.hubSnow ?? true) ? "bg-indigo-500" : "bg-white/15"
                  }`}
                >
                  <div
                    className={`w-4 h-4 rounded-full bg-white transition-transform ${
                      (draft.hubSnow ?? true)
                        ? "translate-x-4"
                        : "translate-x-0"
                    }`}
                  />
                </button>
              </div>

              {/* Show / Hide Console & Store Badges Toggle */}
              <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-2">
                <div>
                  <div className="text-[11px] font-medium text-white">
                    Mostrar etiquetas de consola/tienda
                  </div>
                  <div className="text-[10px] text-slate-400">
                    Desactívalo para ver solo la portada limpia en vista 2D
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() =>
                    updateDraft((p) => ({
                      ...p,
                      hubShowBadges: !(p.hubShowBadges ?? true),
                    }))
                  }
                  className={`w-9 h-5 rounded-full transition-colors p-0.5 shrink-0 ${
                    (draft.hubShowBadges ?? true) ? "bg-indigo-500" : "bg-white/15"
                  }`}
                >
                  <div
                    className={`w-4 h-4 rounded-full bg-white transition-transform ${
                      (draft.hubShowBadges ?? true)
                        ? "translate-x-4"
                        : "translate-x-0"
                    }`}
                  />
                </button>
              </div>

              {/* LaunchBox Batch Enrichment Action */}
              <div className="p-2.5 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-2">
                <div className="text-[11px] text-slate-300">
                  Actualizar portadas, Box 3D, contraportadas y banners desde{" "}
                  <span className="text-indigo-300 font-medium">LaunchBox GamesDB</span>
                </div>
                <button
                  type="button"
                  onClick={() => {
                    setErrorMsg(null);
                    void invoke<number>("refresh_all_launchbox_artwork", {
                      forceAll: true,
                    })
                      .then((n) =>
                        setStatusMsg(
                          n > 0
                            ? `Actualizando arte de LaunchBox en segundo plano para ${n} juego(s)...`
                            : "No hay juegos elegibles para actualizar."
                        )
                      )
                      .catch((err) => setErrorMsg(String(err)));
                  }}
                  className="flex items-center gap-1.5 px-3 py-1 rounded-lg bg-white/[0.07] hover:bg-white/14 border border-white/15 text-[11px] text-white shrink-0"
                >
                  <RefreshCw className="w-3 h-3 text-indigo-300" />
                  <span>Actualizar todos</span>
                </button>
              </div>

              {/* Custom Background Image for Games Hub */}
              <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 space-y-2.5">
                <div className="flex items-center justify-between gap-3">
                  <div className="flex items-center gap-2.5 min-w-0">
                    {draft.hubBackgroundPath ? (
                      <img
                        src={convertFileSrc(draft.hubBackgroundPath)}
                        alt="Fondo"
                        className="w-12 h-8 rounded-lg object-cover border border-white/20 shrink-0"
                      />
                    ) : (
                      <div className="w-12 h-8 rounded-lg bg-white/[0.05] border border-white/10 flex items-center justify-center shrink-0">
                        <ImageIcon className="w-4 h-4 text-slate-400" />
                      </div>
                    )}
                    <div className="min-w-0">
                      <div className="text-[11px] font-medium text-white">
                        Fondo personalizado del Hub de Juegos
                      </div>
                      <div className="text-[10px] text-slate-400 truncate">
                        {draft.hubBackgroundPath
                          ? "Foto personalizada activa"
                          : "Sin foto (muestra transparencia real detrás del Hub)"}
                      </div>
                    </div>
                  </div>

                  <div className="flex items-center gap-1.5 shrink-0">
                    <button
                      type="button"
                      onClick={() => void handlePickHubBg()}
                      className="px-2.5 py-1 rounded-lg bg-indigo-500/25 hover:bg-indigo-500/35 border border-indigo-400/50 text-[11px] text-indigo-100"
                    >
                      Elegir foto…
                    </button>
                    {draft.hubBackgroundPath && (
                      <button
                        type="button"
                        onClick={() => void handleClearHubBg()}
                        className="px-2 py-1 rounded-lg bg-white/[0.06] hover:bg-rose-500/25 border border-white/10 text-[11px] text-rose-200"
                      >
                        Quitar
                      </button>
                    )}
                  </div>
                </div>

                <div className="grid grid-cols-2 gap-3 pt-1">
                  <div className="space-y-1">
                    <div className="flex justify-between text-[10.5px] text-slate-300">
                      <span>Oscurecer foto de fondo</span>
                      <span className="text-indigo-300">
                        {Math.round((draft.hubBackgroundDim ?? 0.55) * 100)}%
                      </span>
                    </div>
                    <input
                      type="range"
                      min={0}
                      max={0.85}
                      step={0.05}
                      value={draft.hubBackgroundDim ?? 0.55}
                      onChange={(e) =>
                        updateDraft((p) => ({
                          ...p,
                          hubBackgroundDim: Number(e.target.value),
                        }))
                      }
                      className="w-full accent-indigo-400 cursor-pointer"
                    />
                  </div>
                  <div className="space-y-1">
                    <div className="flex justify-between text-[10.5px] text-slate-300">
                      <span>Desenfoque de foto</span>
                      <span className="text-indigo-300">
                        {draft.hubBackgroundBlur ?? 0}px
                      </span>
                    </div>
                    <input
                      type="range"
                      min={0}
                      max={16}
                      step={1}
                      value={draft.hubBackgroundBlur ?? 0}
                      onChange={(e) =>
                        updateDraft((p) => ({
                          ...p,
                          hubBackgroundBlur: Number(e.target.value),
                        }))
                      }
                      className="w-full accent-indigo-400 cursor-pointer"
                    />
                  </div>
                </div>
              </div>

              <div className="flex justify-end pt-1">
                <button
                  type="submit"
                  disabled={saving}
                  className="px-4 py-1.5 rounded-lg bg-indigo-500/85 hover:bg-indigo-500 text-white font-medium"
                >
                  {saving ? "Aplicando..." : "Guardar cambios del Hub"}
                </button>
              </div>
            </form>
          )}

          {/* TAB 3: CAPSULES & TASKBAR */}
          {tab === "capsules" && (
            <div className="space-y-3">
              <form
                onSubmit={(e) => void handleCreateCapsule(e)}
                className="flex items-center gap-2"
              >
                <input
                  type="text"
                  value={newCapsuleName}
                  onChange={(e) => setNewCapsuleName(e.target.value)}
                  placeholder="Nueva cápsula (ej: Estudio, Diseño, Trabajo...)"
                  className="flex-1 rounded-xl bg-white/[0.06] border border-white/15 px-3 py-1.5 text-xs text-white placeholder-slate-400 outline-none focus:border-indigo-400/60"
                />
                <button
                  type="submit"
                  className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-xl bg-indigo-500/80 hover:bg-indigo-500 text-white font-medium shrink-0"
                >
                  <Plus className="w-3.5 h-3.5" />
                  <span>Crear cápsula</span>
                </button>
              </form>

              <div className="space-y-1.5">
                {config.capsules.map((cap) => {
                  const isRecThis =
                    recordingTarget?.kind === "subcapsule" &&
                    recordingTarget.capsuleId === cap.id;
                  return (
                    <div
                      key={cap.id}
                      className="flex items-center justify-between gap-2 p-2.5 rounded-xl bg-white/[0.04] border border-white/10"
                    >
                      <div className="flex items-center gap-2.5 min-w-0 flex-1">
                        <Layers className="w-4 h-4 text-sky-300 shrink-0" />
                        {renamingId === cap.id ? (
                          <div className="flex items-center gap-1.5 flex-1">
                            <input
                              autoFocus
                              type="text"
                              value={renameText}
                              onChange={(e) => setRenameText(e.target.value)}
                              onKeyDown={(e) => {
                                if (e.key === "Enter") {
                                  void handleRenameCapsule(cap.id);
                                } else if (e.key === "Escape") {
                                  setRenamingId(null);
                                }
                              }}
                              className="flex-1 rounded-lg bg-black/40 border border-sky-400/60 px-2 py-1 text-xs text-white outline-none"
                            />
                            <button
                              type="button"
                              onClick={() => void handleRenameCapsule(cap.id)}
                              className="p-1 text-emerald-300 hover:text-white"
                            >
                              <Check className="w-3.5 h-3.5" />
                            </button>
                          </div>
                        ) : (
                          <div className="min-w-0">
                            <div className="font-medium text-white truncate">
                              {cap.name}{" "}
                              <span className="text-[10px] text-slate-400 font-normal">
                                ({cap.items.length} apps)
                              </span>
                            </div>
                            <div className="text-[10px] font-mono text-slate-400 truncate">
                              --mode=capsule --id={cap.id}
                            </div>
                          </div>
                        )}
                      </div>

                      <div className="flex items-center gap-1.5 shrink-0">
                        {cap.id !== "main" && (
                          <div className="flex items-center gap-1">
                            <button
                              type="button"
                              onClick={() =>
                                setRecordingTarget({
                                  kind: "subcapsule",
                                  capsuleId: cap.id,
                                })
                              }
                              title="Asignar tecla global exclusiva para esta cápsula"
                              className={`px-2 py-1 rounded-lg text-[10.5px] font-mono border ${
                                isRecThis
                                  ? "bg-amber-500/25 border-amber-400 text-amber-200 animate-pulse"
                                  : cap.hotkey
                                  ? "bg-emerald-500/20 border-emerald-400/50 text-emerald-200"
                                  : "bg-white/[0.05] border-white/10 text-slate-300 hover:text-white"
                              }`}
                            >
                              {isRecThis
                                ? "Pulsa teclas..."
                                : cap.hotkey || "Asignar tecla"}
                            </button>
                            {cap.hotkey && (
                              <button
                                type="button"
                                onClick={() =>
                                  void handleClearCapsuleHotkey(cap.id)
                                }
                                title="Quitar atajo"
                                className="p-1 rounded-lg bg-white/[0.04] hover:bg-rose-500/20 text-slate-400 hover:text-rose-200"
                              >
                                <X className="w-3 h-3" />
                              </button>
                            )}
                          </div>
                        )}

                        <button
                          type="button"
                          onClick={() =>
                            void invoke("open_capsule_by_id", {
                              capsuleId: cap.id,
                            })
                          }
                          title="Abrir esta cápsula"
                          className="p-1.5 rounded-lg bg-white/[0.06] hover:bg-white/12 text-slate-300 hover:text-white"
                        >
                          <ExternalLink className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          onClick={() => {
                            setRenamingId(cap.id);
                            setRenameText(cap.name);
                          }}
                          title="Renombrar cápsula"
                          className="p-1.5 rounded-lg bg-white/[0.06] hover:bg-white/12 text-slate-300 hover:text-white"
                        >
                          <Pencil className="w-3.5 h-3.5" />
                        </button>
                        <button
                          type="button"
                          disabled={creatingShortcutFor !== null}
                          onClick={() =>
                            void handleCreateShortcut("capsule", cap.id)
                          }
                          className="flex items-center gap-1 px-2 py-1 rounded-lg bg-sky-500/20 hover:bg-sky-500/30 border border-sky-400/40 text-[11px] text-sky-200"
                          title="Crear acceso directo .lnk en tu Escritorio"
                        >
                          <Pin className="w-3 h-3" />
                          <span>
                            {creatingShortcutFor === cap.id
                              ? "Creando..."
                              : ".lnk"}
                          </span>
                        </button>
                        {cap.id !== "main" && (
                          <button
                            type="button"
                            onClick={() => void handleDeleteCapsule(cap.id)}
                            title="Eliminar cápsula"
                            className="p-1.5 rounded-lg bg-white/[0.04] hover:bg-rose-500/20 text-rose-300"
                          >
                            <Trash2 className="w-3.5 h-3.5" />
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })}

                <div className="flex items-center justify-between gap-2 p-2.5 rounded-xl bg-indigo-500/10 border border-indigo-400/30">
                  <div className="flex items-center gap-2.5 min-w-0">
                    <Gamepad2 className="w-4 h-4 text-indigo-300 shrink-0" />
                    <div className="min-w-0">
                      <div className="font-medium text-white">
                        Hub de Juegos
                      </div>
                      <div className="text-[10px] font-mono text-indigo-200/75">
                        --mode=games
                      </div>
                    </div>
                  </div>

                  <button
                    type="button"
                    disabled={creatingShortcutFor !== null}
                    onClick={() => void handleCreateShortcut("games")}
                    className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-indigo-500/30 hover:bg-indigo-500/45 border border-indigo-400/50 text-[11px] text-white"
                  >
                    <Pin className="w-3 h-3" />
                    <span>
                      {creatingShortcutFor === "games"
                        ? "Creando..."
                        : "Crear .lnk"}
                    </span>
                  </button>
                </div>
              </div>

              <div className="pt-2 border-t border-white/10 flex items-center justify-between gap-2">
                <span className="text-[11px] text-slate-400">
                  Cada <code className="text-slate-200">.lnk</code> lleva su
                  propio ícono y AppID para anclarlos por separado en Windows 11.
                </span>
                <div className="flex items-center gap-2 shrink-0">
                  <button
                    type="button"
                    onClick={() => void invoke("reveal_shortcuts_folder")}
                    className="flex items-center gap-1 px-2.5 py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/12 border border-white/10 text-[11px] text-slate-200"
                  >
                    <FolderOpen className="w-3.5 h-3.5 text-amber-300" />
                    <span>Escritorio</span>
                  </button>
                  <button
                    type="button"
                    disabled={creatingShortcutFor !== null}
                    onClick={() => void handleCreateAllShortcuts()}
                    className="flex items-center gap-1 px-3 py-1.5 rounded-lg bg-indigo-500/80 hover:bg-indigo-500 text-[11px] font-medium text-white"
                  >
                    <Sparkles className="w-3.5 h-3.5" />
                    <span>Crear todos</span>
                  </button>
                </div>
              </div>
            </div>
          )}

          {/* TAB 4: SYSTEM & STORES */}
          {tab === "libraries" && (
            <form
              onSubmit={(e) => void handleSaveForm(e)}
              className="space-y-3.5"
            >
              <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between">
                <div>
                  <div className="font-medium text-white">
                    Iniciar automáticamente con Windows
                  </div>
                  <div className="text-[11px] text-slate-400">
                    Arranca residente en la bandeja del sistema (~0% CPU en reposo)
                  </div>
                </div>
                <button
                  type="button"
                  onClick={() =>
                    updateDraft((p) => ({ ...p, autostart: !p.autostart }))
                  }
                  className={`w-10 h-5 rounded-full transition-colors p-0.5 shrink-0 ${
                    draft.autostart ? "bg-emerald-500" : "bg-white/15"
                  }`}
                >
                  <div
                    className={`w-4 h-4 rounded-full bg-white transition-transform ${
                      draft.autostart ? "translate-x-5" : "translate-x-0"
                    }`}
                  />
                </button>
              </div>

              <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-3">
                <div>
                  <div className="font-medium text-white">
                    Sincronización de Tiendas PC y Microsoft Store
                  </div>
                  <div className="text-[11px] text-slate-400">
                    Re-escanea Steam, Epic Games, Riot Games y Microsoft Store / Xbox (Minecraft, etc.).
                  </div>
                </div>
                <button
                  type="button"
                  disabled={syncingStores}
                  onClick={() => void onSyncStores()}
                  className="flex items-center gap-1.5 px-3.5 py-2 rounded-lg bg-white/[0.08] hover:bg-white/14 border border-white/15 text-white shrink-0"
                >
                  <RefreshCw
                    className={`w-3.5 h-3.5 ${
                      syncingStores ? "animate-spin" : ""
                    }`}
                  />
                  <span>Re-sincronizar ahora</span>
                </button>
              </div>

              <div className="p-3 rounded-xl bg-white/[0.03] border border-white/10 space-y-2">
                <label className="block font-medium text-white">
                  API Key de SteamGridDB (opcional)
                </label>
                <p className="text-[11px] text-slate-400">
                  Permite descargar portadas verticales 600×900 adicionales desde{" "}
                  <span className="text-indigo-300">
                    steamgriddb.com/profile/preferences/api
                  </span>
                  .
                </p>
                <input
                  type="password"
                  value={draft.steamgriddbApiKey}
                  onChange={(e) =>
                    updateDraft((p) => ({
                      ...p,
                      steamgriddbApiKey: e.target.value,
                    }))
                  }
                  placeholder="Pega tu API Key de SteamGridDB..."
                  className="w-full rounded-lg bg-white/[0.06] border border-white/15 px-3 py-1.5 text-xs text-white outline-none focus:border-indigo-400/60"
                />
              </div>

              <div className="flex items-center justify-between pt-1">
                <div className="text-[11px] text-slate-400">
                  <span className="text-white font-semibold">
                    FloatingAX v{updateInfo?.currentVersion ?? "0.3.2"}
                  </span>{" "}
                  — Creado por{" "}
                  <span className="text-indigo-300 font-semibold">AlexP</span>
                </div>
                <button
                  type="submit"
                  disabled={saving}
                  className="px-4 py-1.5 rounded-lg bg-indigo-500/85 hover:bg-indigo-500 text-white font-medium"
                >
                  {saving ? "Guardando..." : "Guardar cambios"}
                </button>
              </div>
            </form>
          )}

          {/* TAB 5: REFERENCES & IMAGE SOURCES */}
          {tab === "references" && (
            <div className="space-y-3">
              <div className="text-[11px] text-indigo-200/95 bg-indigo-500/12 border border-indigo-400/25 rounded-xl px-3 py-2">
                Fuentes externas utilizadas por <strong>FloatingAX</strong> para
                descargar portadas frontales, contraportadas, cajas físicas{" "}
                <strong>Box 3D</strong>, banners, información de juegos y
                actualizaciones.
              </div>

              {[
                {
                  name: "LaunchBox GamesDB",
                  badge: "Principal",
                  badgeClass: "bg-indigo-500/25 border-indigo-400/50 text-indigo-200",
                  url: "https://gamesdb.launchbox-app.com/",
                  desc: "Base principal de portadas frontales, contraportadas, lomos, cajas físicas Box 3D PNG, banners y fichas de consola/PC traducidas al español.",
                },
                {
                  name: "Steam Store & CDN",
                  badge: "PC / Steam",
                  badgeClass: "bg-sky-500/20 border-sky-400/45 text-sky-200",
                  url: "https://store.steampowered.com/",
                  desc: "Biblioteca local de Steam y búsqueda oficial de cápsulas verticales modernas vía IStoreBrowseService.",
                },
                {
                  name: "Epic Games Catalog",
                  badge: "Epic Games",
                  badgeClass: "bg-zinc-800 border-white/30 text-white",
                  url: "https://store.epicgames.com/",
                  desc: "Catálogo de portadas verticales (OfferImageTall / Thumbnail) para juegos de Epic Games y PC.",
                },
                {
                  name: "SteamGridDB",
                  badge: "Opcional (API Key)",
                  badgeClass: "bg-emerald-500/20 border-emerald-400/45 text-emerald-200",
                  url: "https://www.steamgriddb.com/",
                  desc: "Portadas verticales personalizadas 600×900 cuando configuras tu API Key gratuita en Sistema y Tiendas.",
                },
                {
                  name: "GitHub Releases · Alexccahuana/FloatingAX",
                  badge: "Actualizaciones",
                  badgeClass: "bg-amber-500/20 border-amber-400/45 text-amber-200",
                  url: "https://github.com/Alexccahuana/FloatingAX/releases",
                  desc: "Canal oficial de distribución de código fuente y actualizaciones directas (.exe NSIS sin desinstalar manualmente).",
                },
              ].map((ref) => (
                <div
                  key={ref.name}
                  className="p-3 rounded-xl bg-white/[0.03] border border-white/10 flex items-center justify-between gap-3"
                >
                  <div className="min-w-0 space-y-1">
                    <div className="flex items-center gap-2 flex-wrap">
                      <span className="font-semibold text-white text-xs">
                        {ref.name}
                      </span>
                      <span
                        className={`px-2 py-0.5 rounded-full border text-[10px] font-medium ${ref.badgeClass}`}
                      >
                        {ref.badge}
                      </span>
                    </div>
                    <p className="text-[11px] text-slate-300 leading-snug">
                      {ref.desc}
                    </p>
                    <div className="text-[10px] text-slate-400 truncate">
                      {ref.url}
                    </div>
                  </div>
                  <button
                    type="button"
                    onClick={() =>
                      void invoke("open_external_url", { url: ref.url })
                    }
                    className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/[0.07] hover:bg-white/15 border border-white/15 text-[11px] text-white shrink-0"
                  >
                    <ExternalLink className="w-3.5 h-3.5 text-indigo-300" />
                    <span>Abrir</span>
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>

        {/* Footer Actions + Author Credit */}
        <div className="px-4 py-2 border-t border-white/[0.07] bg-black/25 flex items-center justify-between text-[10.5px] text-slate-400 shrink-0 gap-2">
          <div className="flex items-center gap-2">
            <span>
              FloatingAX v{updateInfo?.currentVersion ?? "0.3.2"} · Windows 11
            </span>
            {standalone && (
              <>
                <button
                  type="button"
                  onClick={() =>
                    void invoke("open_capsule_by_id", { capsuleId: "main" })
                  }
                  className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-white/[0.07] hover:bg-white/15 border border-white/10 text-slate-200 text-[10.5px]"
                >
                  <AppWindow className="w-3 h-3 text-sky-300" />
                  <span>Abrir Cápsula</span>
                </button>
                <button
                  type="button"
                  onClick={() => void invoke("open_games_hub")}
                  className="inline-flex items-center gap-1 px-2 py-0.5 rounded-md bg-white/[0.07] hover:bg-white/15 border border-white/10 text-slate-200 text-[10.5px]"
                >
                  <Gamepad2 className="w-3 h-3 text-indigo-300" />
                  <span>Abrir Hub de Juegos</span>
                </button>
              </>
            )}
          </div>
          <span>
            Autor:{" "}
            <strong className="text-indigo-300 font-semibold">AlexP</strong>
          </span>
        </div>
      </div>
    </div>
  );
};
