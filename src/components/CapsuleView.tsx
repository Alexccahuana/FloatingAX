import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  AppWindow,
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  Check,
  FolderOpen,
  Pencil,
  PlusCircle,
  Settings,
  Trash2,
  X,
} from "lucide-react";
import {
  AppConfig,
  CapsuleItem,
  ConfigUpdatedPayload,
  InitialStatePayload,
} from "../types";
import { capsuleMainLength, resolveAccentRgb } from "../theme";
import { SnowfallOverlay } from "./SnowfallOverlay";
import { StartMenuModal } from "./StartMenuModal";

type FlyoutMode = "none" | "menu" | "rename" | "start_menu";

const isTauriEnv = () =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v));
}

function computeScale(absD: number, maxHalf: number): number {
  if (absD <= 1) return 1.35 + (0.95 - 1.35) * absD;
  if (absD <= maxHalf) {
    const t = (absD - 1) / Math.max(1, maxHalf - 1);
    return 0.95 + (0.72 - 0.95) * t;
  }
  const extra = absD - maxHalf;
  if (extra <= 1) return 0.72 + (0.54 - 0.72) * extra;
  return 0.54;
}

function computeOpacity(absD: number, maxHalf: number): number {
  if (absD <= 1) return 1.0 + (0.90 - 1.0) * absD;
  if (absD <= maxHalf) {
    const t = (absD - 1) / Math.max(1, maxHalf - 1);
    return 0.90 + (0.66 - 0.90) * t;
  }
  const extra = absD - maxHalf;
  if (extra <= 1) return 0.66 * (1 - extra) + 0.12 * extra;
  return 0;
}

function computeOffset(d: number): number {
  const sign = d < 0 ? -1 : 1;
  const absD = Math.abs(d);
  if (absD <= 1) return sign * (66 * absD);
  return sign * (66 + 55 * (absD - 1));
}

export const CapsuleView: React.FC = () => {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [capsuleId, setCapsuleId] = useState<string>("main");
  const capsuleIdRef = useRef<string>("main");
  capsuleIdRef.current = capsuleId;
  const [isVisible, setIsVisible] = useState<boolean>(() => !isTauriEnv());
  const visReceivedRef = useRef<boolean>(false);
  const [brokenIcons, setBrokenIcons] = useState<Record<string, boolean>>({});
  const retriedIconsRef = useRef<Set<string>>(new Set());
  const [renderPos, setRenderPos] = useState<number>(0);
  const [launchingSlot, setLaunchingSlot] = useState<number | null>(null);
  const [isDragHover, setIsDragHover] = useState<boolean>(false);

  // Context menu & flyout states
  const [flyout, setFlyout] = useState<FlyoutMode>("none");
  const [contextItemId, setContextItemId] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState<string>("");
  const renameInputRef = useRef<HTMLInputElement | null>(null);
  const [systemPrefersLight, setSystemPrefersLight] = useState<boolean>(() =>
    typeof window !== "undefined" &&
    window.matchMedia?.("(prefers-color-scheme: light)").matches
  );

  useEffect(() => {
    if (typeof window === "undefined" || !window.matchMedia) return;
    const mq = window.matchMedia("(prefers-color-scheme: light)");
    const onChange = (e: MediaQueryListEvent) => setSystemPrefersLight(e.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  const position = useMemo(() => {
    const p = config?.settings.capsulePosition ?? "bottom";
    return ["bottom", "top", "left", "right"].includes(p) ? p : "bottom";
  }, [config?.settings.capsulePosition]);

  const isVertical = position === "left" || position === "right";
  const visibleCount = clamp(
    Math.round(config?.settings.capsuleVisibleCount ?? 5),
    3,
    9
  );
  const maxHalf = Math.floor(visibleCount / 2);
  const pillLength = capsuleMainLength(visibleCount);
  const iconScaleSetting = clamp(config?.settings.capsuleIconScale ?? 1.0, 0.75, 1.25);
  const showLabels = config?.settings.capsuleShowLabels ?? true;
  const macosDockEnabled = config?.settings.capsuleMacosDock ?? true;
  const capsuleSnow = config?.settings.capsuleSnow ?? true;
  const [hoverAxisPos, setHoverAxisPos] = useState<number | null>(null);
  const accentRgb = resolveAccentRgb(
    config?.settings.capsuleAccentColor ?? config?.settings.accentColor
  );
  const capsuleOpacity = config?.settings.capsuleOpacity ?? config?.settings.glassOpacity ?? 0.78;

  const isLightTheme = useMemo(() => {
    const t = config?.settings.capsuleTheme ?? config?.settings.theme ?? "dark";
    if (t === "light") return true;
    if (t === "system") return systemPrefersLight;
    return false;
  }, [config?.settings.capsuleTheme, config?.settings.theme, systemPrefersLight]);

  const items: CapsuleItem[] = useMemo(() => {
    if (!config) return [];
    const found =
      config.capsules.find((c) => c.id === capsuleId) ?? config.capsules[0];
    return found?.items ?? [];
  }, [config, capsuleId]);

  const contextItem = useMemo(
    () => items.find((i) => i.id === contextItemId) ?? null,
    [items, contextItemId]
  );

  // Spring physics refs
  const currentPosRef = useRef<number>(0);
  const targetPosRef = useRef<number>(0);
  const velocityRef = useRef<number>(0);
  const rafRef = useRef<number | null>(null);
  const lastFrameRef = useRef<number>(0);
  const wheelAccumRef = useRef<number>(0);
  const wheelResetTimerRef = useRef<number | null>(null);

  const stopAnimation = useCallback(() => {
    if (rafRef.current !== null) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    lastFrameRef.current = 0;
  }, []);

  const stepSpring = useCallback((now: number) => {
    if (lastFrameRef.current === 0) {
      lastFrameRef.current = now;
    }
    const dt = Math.min((now - lastFrameRef.current) / 1000, 0.032);
    lastFrameRef.current = now;

    const stiffness = 320;
    const damping = 34;

    const displacement = targetPosRef.current - currentPosRef.current;
    const accel = stiffness * displacement - damping * velocityRef.current;

    velocityRef.current += accel * dt;
    currentPosRef.current += velocityRef.current * dt;

    if (
      Math.abs(targetPosRef.current - currentPosRef.current) < 0.0008 &&
      Math.abs(velocityRef.current) < 0.002
    ) {
      currentPosRef.current = targetPosRef.current;
      velocityRef.current = 0;
      setRenderPos(currentPosRef.current);
      rafRef.current = null;
      lastFrameRef.current = 0;
      return;
    }

    setRenderPos(currentPosRef.current);
    rafRef.current = requestAnimationFrame(stepSpring);
  }, []);

  const animateToTarget = useCallback(
    (nextTarget: number) => {
      targetPosRef.current = nextTarget;
      if (rafRef.current === null) {
        lastFrameRef.current = 0;
        rafRef.current = requestAnimationFrame(stepSpring);
      }
    },
    [stepSpring]
  );

  const rotateBy = useCallback(
    (deltaSteps: number) => {
      animateToTarget(Math.round(targetPosRef.current + deltaSteps));
    },
    [animateToTarget]
  );

  const switchFlyout = useCallback((nextMode: FlyoutMode) => {
    setFlyout(nextMode);
    if (nextMode !== "none") setHoverAxisPos(null);
    if (isTauriEnv()) {
      void invoke("set_capsule_flyout", { mode: nextMode });
    }
  }, []);

  const rotateToItemId = useCallback(
    (itemList: CapsuleItem[], targetId: string) => {
      if (itemList.length === 0) return;
      const targetIdx = itemList.findIndex((i) => i.id === targetId);
      if (targetIdx < 0) return;

      const len = itemList.length;
      const curSlot = Math.round(targetPosRef.current);
      const curIdx = ((curSlot % len) + len) % len;
      let diff = targetIdx - curIdx;
      if (diff > len / 2) diff -= len;
      if (diff < -len / 2) diff += len;
      animateToTarget(curSlot + diff);
    },
    [animateToTarget]
  );

  const hideCapsule = useCallback(() => {
    stopAnimation();
    setFlyout("none");
    setContextItemId(null);
    if (isTauriEnv()) {
      void invoke("hide_window");
    }
  }, [stopAnimation]);

  const launchActiveItem = useCallback(
    (slotIndex: number, item: CapsuleItem) => {
      setLaunchingSlot(slotIndex);
      window.setTimeout(() => {
        setLaunchingSlot(null);
        if (isTauriEnv()) {
          void invoke("launch_capsule_item", {
            capsuleId,
            itemId: item.id,
          });
        }
      }, 85);
    },
    [capsuleId]
  );

  // Sync initial config and Tauri events
  useEffect(() => {
    if (!isTauriEnv()) return;

    let unlistenVis: (() => void) | undefined;
    let unlistenSelect: (() => void) | undefined;
    let unlistenCfg: (() => void) | undefined;
    let unlistenDrag: (() => void) | undefined;

    void invoke<InitialStatePayload>("get_initial_state").then((res) => {
      if (res?.config) setConfig(res.config);
      if (res?.activeCapsuleId) setCapsuleId(res.activeCapsuleId);
    });
    void getCurrentWebviewWindow()
      .isVisible()
      .then((v) => {
        if (!visReceivedRef.current) {
          setIsVisible(Boolean(v));
        }
      })
      .catch(() => {});

    void listen<boolean>("window:visibility", (ev) => {
      visReceivedRef.current = true;
      const visible = Boolean(ev.payload);
      setIsVisible(visible);
      if (!visible) {
        stopAnimation();
        setFlyout("none");
        setHoverAxisPos(null);
        setContextItemId(null);
        setIsDragHover(false);
        currentPosRef.current = Math.round(targetPosRef.current);
        targetPosRef.current = currentPosRef.current;
        velocityRef.current = 0;
        setRenderPos(currentPosRef.current);
      }
    }).then((fn) => {
      unlistenVis = fn;
    });

    void listen<string>("capsule:select", (ev) => {
      const nextId = ev.payload || "main";
      setCapsuleId((prev) => {
        if (prev !== nextId) {
          stopAnimation();
          currentPosRef.current = 0;
          targetPosRef.current = 0;
          velocityRef.current = 0;
          setRenderPos(0);
        }
        return nextId;
      });
    }).then((fn) => {
      unlistenSelect = fn;
    });

    void listen<ConfigUpdatedPayload>("capsule:config-updated", (ev) => {
      if (ev.payload?.config) {
        setBrokenIcons({});
        setConfig(ev.payload.config);
        const focusId = ev.payload.focusItemId;
        if (focusId) {
          const activeId = capsuleIdRef.current;
          const cap =
            ev.payload.config.capsules.find((c) => c.id === activeId) ??
            ev.payload.config.capsules[0];
          if (cap) {
            rotateToItemId(cap.items, focusId);
          }
        }
      }
    }).then((fn) => {
      unlistenCfg = fn;
    });

    void listen<boolean>("capsule:drag-hover", (ev) => {
      setIsDragHover(Boolean(ev.payload));
    }).then((fn) => {
      unlistenDrag = fn;
    });

    const onWindowBlur = () => {
      void invoke("notify_window_blur");
    };
    window.addEventListener("blur", onWindowBlur);

    return () => {
      stopAnimation();
      window.removeEventListener("blur", onWindowBlur);
      unlistenVis?.();
      unlistenSelect?.();
      unlistenCfg?.();
      unlistenDrag?.();
    };
  }, [rotateToItemId, stopAnimation]);

  useEffect(() => {
    if (flyout === "rename") {
      window.setTimeout(() => renameInputRef.current?.select(), 20);
    }
  }, [flyout]);

  // Keyboard navigation (paused when hidden or when typing inside rename / start menu modal)
  useEffect(() => {
    if (!isVisible) return;

    const onKeyDown = (e: KeyboardEvent) => {
      if (flyout !== "none") {
        if (e.key === "Escape") {
          e.preventDefault();
          switchFlyout("none");
        }
        return;
      }

      if (e.key === "ArrowRight" || e.key === "ArrowDown") {
        e.preventDefault();
        if (items.length > 0) rotateBy(1);
      } else if (e.key === "ArrowLeft" || e.key === "ArrowUp") {
        e.preventDefault();
        if (items.length > 0) rotateBy(-1);
      } else if (e.key === "Escape") {
        e.preventDefault();
        hideCapsule();
      } else if (e.key === "Enter" && items.length > 0) {
        e.preventDefault();
        const activeSlot = Math.round(targetPosRef.current);
        const idx = ((activeSlot % items.length) + items.length) % items.length;
        launchActiveItem(activeSlot, items[idx]);
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    isVisible,
    flyout,
    items,
    rotateBy,
    hideCapsule,
    launchActiveItem,
    switchFlyout,
  ]);

  const handleWheel = useCallback(
    (e: React.WheelEvent<HTMLDivElement>) => {
      if (!isVisible || flyout !== "none" || items.length === 0) return;
      const rawDelta =
        Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
      if (rawDelta === 0) return;

      const threshold = e.deltaMode === 1 ? 1 : 55;
      wheelAccumRef.current += rawDelta;

      if (Math.abs(wheelAccumRef.current) >= threshold) {
        const steps = Math.trunc(wheelAccumRef.current / threshold);
        wheelAccumRef.current -= steps * threshold;
        rotateBy(clamp(steps, -3, 3));
      }

      if (wheelResetTimerRef.current !== null) {
        window.clearTimeout(wheelResetTimerRef.current);
      }
      wheelResetTimerRef.current = window.setTimeout(() => {
        wheelAccumRef.current = 0;
        wheelResetTimerRef.current = null;
      }, 140);
    },
    [isVisible, flyout, items.length, rotateBy]
  );

  const openContextMenuForSlot = (
    e: React.MouseEvent,
    slotIndex?: number,
    item?: CapsuleItem
  ) => {
    e.preventDefault();
    e.stopPropagation();

    if (item && typeof slotIndex === "number") {
      animateToTarget(slotIndex);
      setContextItemId(item.id);
      switchFlyout("menu");
      return;
    }

    if (items.length > 0) {
      const centerSlot = Math.round(targetPosRef.current);
      const idx = ((centerSlot % items.length) + items.length) % items.length;
      setContextItemId(items[idx].id);
    } else {
      setContextItemId(null);
    }
    switchFlyout("menu");
  };

  const handleRenameSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!contextItem || !renameDraft.trim()) return;
    const updated = await invoke<AppConfig>("rename_capsule_item", {
      capsuleId,
      itemId: contextItem.id,
      newName: renameDraft.trim(),
    });
    setConfig(updated);
    switchFlyout("none");
  };

  const handleMove = async (direction: -1 | 1) => {
    if (!contextItem) return;
    const updated = await invoke<AppConfig>("move_capsule_item", {
      capsuleId,
      itemId: contextItem.id,
      direction,
    });
    setConfig(updated);
    const cap =
      updated.capsules.find((c) => c.id === capsuleId) ?? updated.capsules[0];
    if (cap) rotateToItemId(cap.items, contextItem.id);
    switchFlyout("none");
  };

  const handleRemove = async () => {
    if (!contextItem) return;
    const updated = await invoke<AppConfig>("remove_capsule_item", {
      capsuleId,
      itemId: contextItem.id,
    });
    setConfig(updated);
    setContextItemId(null);
    switchFlyout("none");
  };

  const handlePickFileDialog = async () => {
    switchFlyout("none");
    const res = await invoke<ConfigUpdatedPayload | null>(
      "pick_and_add_to_capsule",
      { capsuleId }
    );
    if (res?.config) {
      setConfig(res.config);
      if (res.focusItemId) {
        const cap =
          res.config.capsules.find((c) => c.id === capsuleId) ??
          res.config.capsules[0];
        if (cap) rotateToItemId(cap.items, res.focusItemId);
      }
    }
  };

  const handlePickStartMenuApp = async (targetPath: string) => {
    const res = await invoke<ConfigUpdatedPayload>("add_paths_to_capsule", {
      capsuleId,
      paths: [targetPath],
    });
    setConfig(res.config);
    switchFlyout("none");
    if (res.focusItemId) {
      const cap =
        res.config.capsules.find((c) => c.id === capsuleId) ??
        res.config.capsules[0];
      if (cap) rotateToItemId(cap.items, res.focusItemId);
    }
  };

  const centerSlot = Math.round(renderPos);
  const slotSpan = maxHalf + 1;
  const visibleSlots: number[] = [];
  if (items.length > 0) {
    for (let offset = -slotSpan; offset <= slotSpan; offset++) {
      visibleSlots.push(centerSlot + offset);
    }
  }

  const outerLayoutClasses =
    position === "top"
      ? "flex-col-reverse items-center justify-end"
      : position === "left"
      ? "flex-row-reverse items-center justify-end"
      : position === "right"
      ? "flex-row items-center justify-end"
      : "flex-col items-center justify-end";

  const flyoutMarginClasses =
    position === "top"
      ? "mt-2"
      : position === "left"
      ? "ml-2"
      : position === "right"
      ? "mr-2"
      : "mb-2";

  return (
    <div
      onClick={() => {
        if (flyout !== "none") switchFlyout("none");
      }}
      onContextMenu={(e) => e.preventDefault()}
      style={
        {
          "--glass-opacity": String(capsuleOpacity),
          "--accent-rgb": accentRgb,
        } as React.CSSProperties
      }
      className={`relative w-full h-full flex ${outerLayoutClasses} ${
        isLightTheme ? "theme-light" : ""
      }`}
    >
      {/* Context Menu Flyout (expands inward away from screen edge) */}
      {flyout === "menu" && (
        <div
          onClick={(e) => e.stopPropagation()}
          onWheel={(e) => e.stopPropagation()}
          className={`${flyoutMarginClasses} w-[236px] max-h-[290px] overflow-y-auto hub-scroll shrink-0 rounded-2xl bg-[rgba(18,22,33,0.95)] border border-white/15 shadow-2xl py-1.5 px-1.5 text-xs text-slate-100`}
        >
          {contextItem && (
            <>
              <div className="px-2.5 py-1.5 text-[11px] font-semibold text-slate-400 truncate border-b border-white/[0.08] mb-1">
                {contextItem.name}
              </div>

              <button
                type="button"
                onClick={() => {
                  setRenameDraft(contextItem.name);
                  switchFlyout("rename");
                }}
                className="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg hover:bg-white/10 transition-colors"
              >
                <Pencil className="w-3.5 h-3.5 text-sky-300" />
                <span>Renombrar</span>
              </button>

              <button
                type="button"
                onClick={() => void handleMove(-1)}
                className="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg hover:bg-white/10 transition-colors"
              >
                {isVertical ? (
                  <ArrowUp className="w-3.5 h-3.5 text-slate-300" />
                ) : (
                  <ArrowLeft className="w-3.5 h-3.5 text-slate-300" />
                )}
                <span>{isVertical ? "Mover arriba" : "Mover a la izquierda"}</span>
              </button>

              <button
                type="button"
                onClick={() => void handleMove(1)}
                className="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg hover:bg-white/10 transition-colors"
              >
                {isVertical ? (
                  <ArrowDown className="w-3.5 h-3.5 text-slate-300" />
                ) : (
                  <ArrowRight className="w-3.5 h-3.5 text-slate-300" />
                )}
                <span>{isVertical ? "Mover abajo" : "Mover a la derecha"}</span>
              </button>

              <div className="my-1 border-t border-white/[0.08]" />
            </>
          )}

          <button
            type="button"
            onClick={() => switchFlyout("start_menu")}
            className="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg hover:bg-white/10 transition-colors"
          >
            <PlusCircle className="w-3.5 h-3.5 text-emerald-300" />
            <span>Agregar desde Menú Inicio</span>
          </button>

          <button
            type="button"
            onClick={() => void handlePickFileDialog()}
            className="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg hover:bg-white/10 transition-colors"
          >
            <FolderOpen className="w-3.5 h-3.5 text-amber-300" />
            <span>Agregar archivo o .exe…</span>
          </button>

          {contextItem && (
            <button
              type="button"
              onClick={() => void handleRemove()}
              className="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg text-rose-300 hover:bg-rose-500/15 transition-colors"
            >
              <Trash2 className="w-3.5 h-3.5" />
              <span>Quitar</span>
            </button>
          )}

          {config && config.capsules.length > 1 && (
            <>
              <div className="my-1 border-t border-white/[0.08]" />
              <div className="px-2 py-1 flex flex-wrap gap-1">
                {config.capsules.map((cap) => (
                  <button
                    key={cap.id}
                    type="button"
                    onClick={() => {
                      switchFlyout("none");
                      if (cap.id !== capsuleId) {
                        void invoke("open_capsule_by_id", { capsuleId: cap.id });
                      }
                    }}
                    className={`px-2 py-0.5 rounded-full text-[10px] border transition-colors ${
                      cap.id === capsuleId
                        ? "bg-sky-500/25 border-sky-400/60 text-sky-200"
                        : "bg-white/[0.04] border-white/10 text-slate-300 hover:text-white"
                    }`}
                  >
                    {cap.name}
                  </button>
                ))}
              </div>
            </>
          )}

          <div className="my-1 border-t border-white/[0.08]" />
          <button
            type="button"
            onClick={() => {
              switchFlyout("none");
              void invoke("open_hub_settings");
            }}
            className="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg hover:bg-white/10 transition-colors text-slate-200"
          >
            <Settings className="w-3.5 h-3.5 text-indigo-300" />
            <span>Ajustes y barra de tareas…</span>
          </button>
        </div>
      )}

      {/* Inline Rename Flyout */}
      {flyout === "rename" && contextItem && (
        <form
          onSubmit={(e) => void handleRenameSubmit(e)}
          onClick={(e) => e.stopPropagation()}
          className={`${flyoutMarginClasses} w-[310px] shrink-0 rounded-2xl bg-[rgba(18,22,33,0.95)] border border-white/15 shadow-2xl p-2.5 flex items-center gap-2`}
        >
          <input
            ref={renameInputRef}
            type="text"
            value={renameDraft}
            onChange={(e) => setRenameDraft(e.target.value)}
            placeholder="Nombre de la app"
            className="flex-1 bg-white/[0.07] border border-white/15 focus:border-sky-400/60 rounded-lg px-2.5 py-1.5 text-xs text-white outline-none"
          />
          <button
            type="submit"
            title="Guardar"
            className="p-1.5 rounded-lg bg-sky-500/25 border border-sky-400/40 text-sky-200 hover:bg-sky-500/35"
          >
            <Check className="w-3.5 h-3.5" />
          </button>
          <button
            type="button"
            onClick={() => switchFlyout("none")}
            title="Cancelar"
            className="p-1.5 rounded-lg bg-white/[0.06] border border-white/10 text-slate-300 hover:text-white"
          >
            <X className="w-3.5 h-3.5" />
          </button>
        </form>
      )}

      {/* Start Menu App Scanner Flyout */}
      {flyout === "start_menu" && (
        <div className={`${flyoutMarginClasses} shrink-0`} onClick={(e) => e.stopPropagation()}>
          <StartMenuModal
            onSelect={(targetPath) => void handlePickStartMenuApp(targetPath)}
            onClose={() => switchFlyout("none")}
          />
        </div>
      )}

      {/* Dynamic Floating Pill Capsule (horizontal or vertical, 3..9 visible slots) */}
      <div
        onWheel={handleWheel}
        onClick={(e) => e.stopPropagation()}
        onMouseMove={(e) => {
          if (!macosDockEnabled || flyout !== "none" || items.length === 0) return;
          const rect = e.currentTarget.getBoundingClientRect();
          const axisPos = isVertical
            ? e.clientY - rect.top - rect.height / 2
            : e.clientX - rect.left - rect.width / 2;
          setHoverAxisPos(axisPos);
        }}
        onMouseLeave={() => setHoverAxisPos(null)}
        onContextMenu={(e) => openContextMenuForSlot(e)}
        style={{
          width: isVertical ? 96 : pillLength,
          height: isVertical ? pillLength : 96,
        }}
        className={`capsule-pill relative shrink-0 rounded-full overflow-hidden flex items-center justify-center transition-colors duration-150 ${
          isDragHover
            ? "!border-sky-400/70 shadow-[inset_0_0_28px_rgba(56,189,248,0.25)]"
            : ""
        }`}
      >
        <SnowfallOverlay
          active={capsuleSnow && isVisible}
          variant="capsule"
          isVertical={isVertical}
          isLight={isLightTheme}
        />
        {isDragHover && (
          <div className="pointer-events-none absolute inset-0 z-50 flex items-center justify-center bg-slate-950/55 rounded-full px-2 text-center">
            <span className="text-[11px] font-medium text-sky-200 tracking-wide px-2.5 py-1 rounded-full bg-sky-500/20 border border-sky-400/40">
              {isVertical ? "Soltar" : "Soltar para añadir"}
            </span>
          </div>
        )}

        {items.length === 0 ? (
          <button
            type="button"
            onClick={() => switchFlyout("start_menu")}
            className="text-xs text-slate-300/85 hover:text-white px-3 py-2 rounded-full bg-white/[0.05] border border-white/10 text-center"
          >
            {isVertical ? "+" : "Arrastra una app o haz clic para añadir"}
          </button>
        ) : (
          <div
            className={`${
              isVertical ? "capsule-roulette-mask-vertical" : "capsule-roulette-mask"
            } relative w-full h-full`}
          >
            {visibleSlots.map((slotIndex) => {
              const itemIndex =
                ((slotIndex % items.length) + items.length) % items.length;
              const item = items[itemIndex];

              const d = slotIndex - renderPos;
              const absD = Math.abs(d);

              const axisOffset = computeOffset(d);
              let dockInfluence = 0;
              let dockSpread = 0;
              if (
                macosDockEnabled &&
                hoverAxisPos !== null &&
                flyout === "none"
              ) {
                const pxDist = Math.abs(axisOffset - hoverAxisPos);
                if (pxDist < 126) {
                  dockInfluence = Math.pow(
                    Math.cos((pxDist / 126) * (Math.PI / 2)),
                    1.65
                  );
                  const dir = Math.sign(axisOffset - hoverAxisPos);
                  dockSpread = dir * 13 * dockInfluence * (1 - dockInfluence);
                }
              }

              const scale = clamp(
                computeScale(absD, maxHalf) *
                  iconScaleSetting *
                  (1 + 0.28 * dockInfluence),
                0.45,
                1.56
              );
              const opacity = Math.max(
                computeOpacity(absD, maxHalf),
                dockInfluence * 0.96
              );
              const centerProgress = clamp(1 - absD, 0, 1);

              const dockLiftH =
                position === "top" ? 5 * dockInfluence : -5.5 * dockInfluence;
              const dockLiftV =
                position === "left" ? 4.5 * dockInfluence : -4.5 * dockInfluence;

              const tx = isVertical
                ? (position === "left" ? 2 : -2) * centerProgress + dockLiftV
                : axisOffset + dockSpread;
              const ty = isVertical
                ? axisOffset + dockSpread - (showLabels ? 5 * centerProgress : 0)
                : (showLabels
                    ? -7 * centerProgress - 1 * (1 - centerProgress)
                    : 0) + dockLiftH;

              const highlightAlpha = clamp(1 - absD / 0.46, 0, 1);
              const bubbleAlpha =
                dockInfluence > 0.14
                  ? clamp((dockInfluence - 0.14) / 0.86, 0, 1)
                  : 0;
              const hoverLabelAlpha =
                dockInfluence > 0.68
                  ? clamp((dockInfluence - 0.68) / 0.32, 0, 1)
                  : 0;
              const labelAlpha = Math.max(
                clamp(1 - absD / 0.36, 0, 1),
                hoverLabelAlpha
              );
              const isPressed = launchingSlot === slotIndex;
              const finalScale = isPressed ? scale * 0.92 : scale;
              const zIndex = Math.round(30 - absD * 6 + dockInfluence * 18);

              return (
                <button
                  key={slotIndex}
                  type="button"
                  tabIndex={-1}
                  onClick={() => {
                    if (flyout !== "none") {
                      switchFlyout("none");
                      return;
                    }
                    const targetDiff = slotIndex - targetPosRef.current;
                    if (
                      macosDockEnabled ||
                      (Math.abs(targetDiff) < 0.25 && absD < 0.35)
                    ) {
                      launchActiveItem(slotIndex, item);
                    } else {
                      animateToTarget(slotIndex);
                    }
                  }}
                  onContextMenu={(e) =>
                    openContextMenuForSlot(e, slotIndex, item)
                  }
                  style={{
                    transform: `translate3d(${tx.toFixed(2)}px, ${ty.toFixed(2)}px, 0)`,
                    opacity: Number(opacity.toFixed(3)),
                    zIndex,
                    willChange: "transform, opacity",
                  }}
                  className="absolute left-1/2 top-1/2 -ml-[32px] -mt-[32px] w-[64px] h-[64px] flex items-center justify-center outline-none focus:outline-none cursor-pointer"
                >
                  <div
                    style={{
                      transform: `scale(${finalScale.toFixed(3)})`,
                      willChange: "transform",
                    }}
                    className="relative w-[44px] h-[44px] flex items-center justify-center transition-transform duration-100 ease-out"
                  >
                    <div
                      style={{ opacity: Number(highlightAlpha.toFixed(3)) }}
                      className="capsule-center-glass pointer-events-none absolute inset-0 rounded-[11px]"
                    />
                    {bubbleAlpha > 0.01 && (
                      <div
                        style={{
                          opacity: Number(bubbleAlpha.toFixed(3)),
                          transform: `scale(${(0.82 + 0.26 * dockInfluence).toFixed(3)})`,
                        }}
                        className="capsule-macos-bubble pointer-events-none absolute -inset-0.5 rounded-[14px]"
                      />
                    )}
                    <div className="relative w-[33px] h-[33px] flex items-center justify-center">
                      {item.iconPath && !brokenIcons[item.id] ? (
                        <img
                          src={convertFileSrc(item.iconPath)}
                          alt={item.name}
                          draggable={false}
                          onError={() => {
                            setBrokenIcons((prev) => ({
                              ...prev,
                              [item.id]: true,
                            }));
                            if (
                              isTauriEnv() &&
                              !retriedIconsRef.current.has(item.id)
                            ) {
                              retriedIconsRef.current.add(item.id);
                              void invoke<string | null>("ensure_icon", {
                                path: item.target,
                              })
                                .then((repaired) => {
                                  if (repaired) {
                                    setConfig((prev) => {
                                      if (!prev) return prev;
                                      return {
                                        ...prev,
                                        capsules: prev.capsules.map((c) => ({
                                          ...c,
                                          items: c.items.map((it) =>
                                            it.id === item.id
                                              ? { ...it, iconPath: repaired }
                                              : it
                                          ),
                                        })),
                                      };
                                    });
                                    setBrokenIcons((prev) => {
                                      const next = { ...prev };
                                      delete next[item.id];
                                      return next;
                                    });
                                  }
                                })
                                .catch(() => {});
                            }
                          }}
                          className="w-full h-full object-contain select-none pointer-events-none drop-shadow-[0_2px_4px_rgba(0,0,0,0.45)]"
                        />
                      ) : (
                        <AppWindow className="w-6 h-6 text-sky-300/90" />
                      )}
                    </div>
                  </div>

                  {showLabels && labelAlpha > 0.01 && (
                    <span
                      style={{
                        opacity: Number(labelAlpha.toFixed(3)),
                        textShadow: isLightTheme
                          ? "0 1px 2px rgba(255, 255, 255, 0.75)"
                          : "0 1px 3px rgba(0, 0, 0, 0.85)",
                      }}
                      className={`pointer-events-none absolute left-1/2 -translate-x-1/2 top-[65px] whitespace-nowrap text-[10.5px] leading-none font-medium tracking-tight ${
                        isVertical ? "max-w-[82px]" : "max-w-[96px]"
                      } truncate ${
                        isLightTheme ? "text-slate-900" : "text-white/95"
                      }`}
                    >
                      {item.name}
                    </span>
                  )}
                </button>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
};
