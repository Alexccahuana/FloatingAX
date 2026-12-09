import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  AppWindow,
  ArrowLeft,
  ArrowRight,
  ArrowUpToLine,
  Check,
  Cpu,
  Folder,
  FolderOpen,
  Gamepad2,
  GripHorizontal,
  Image as ImageIcon,
  Info,
  Joystick,
  Pencil,
  Pin,
  Play,
  Plus,
  RefreshCw,
  Search,
  Settings,
  Trash2,
  X,
} from "lucide-react";
import {
  AppConfig,
  AppSettings,
  ConfigUpdatedPayload,
  GameCategory,
  GameEntry,
  InitialStatePayload,
} from "../types";
import { resolveAccentRgb, resolveHubRadius } from "../theme";
import { BrandLogo } from "./BrandIcons";
import { CoverPickerModal } from "./CoverPickerModal";
import { EmulatorGameModal } from "./EmulatorGameModal";
import { GameInfoModal } from "./GameInfoModal";
import { SettingsModal } from "./SettingsModal";
import { SnowfallOverlay } from "./SnowfallOverlay";
import { WindowResizeHandles } from "./WindowResizeHandles";

const isTauriEnv = () =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

function renderCategoryIcon(cat: GameCategory) {
  if (cat.id === "steam" || cat.kind === "steam") {
    return <Gamepad2 className="w-3.5 h-3.5 text-slate-300" />;
  }
  if (cat.id === "ports" || cat.kind === "ports") {
    return <Joystick className="w-3.5 h-3.5 text-rose-300" />;
  }
  if (cat.id === "emulators" || cat.kind === "emulators") {
    return <Cpu className="w-3.5 h-3.5 text-indigo-300" />;
  }
  return <Folder className="w-3.5 h-3.5 text-amber-300" />;
}

/** Brand-colored styling for top-right console/platform badges */
function getBadgeColorClasses(badge: string): string {
  const b = badge.trim().toUpperCase();
  // PlayStation family -> PlayStation Blue
  if (["PS4", "PS5", "PS3", "PS2", "PS1", "PSP", "PSV"].includes(b)) {
    return "bg-[#00439C]/95 border-[#60A5FA]/65 text-white shadow-[0_2px_8px_rgba(0,67,156,0.6)]";
  }
  // Nintendo Switch -> Bold Solid Nintendo Red
  if (b === "SWITCH 1" || b === "SWITCH" || b === "NSW" || b === "SWITCH 2") {
    return "bg-[#E60012] border-white/80 text-white shadow-[0_2px_10px_rgba(230,0,18,0.85)]";
  }
  // Xbox family -> Xbox Green
  if (
    ["XBOX", "X360", "XONE", "XBOX 360", "XBOX ONE", "XBOX SERIES", "XSX"].includes(b)
  ) {
    return "bg-[#107C10]/92 border-[#86EFAC]/55 text-white shadow-[0_2px_8px_rgba(16,124,16,0.55)]";
  }
  // Wii / Wii U -> Bold Nintendo Cyan
  if (b === "WII U" || b === "WIIU" || b === "WII") {
    return "bg-[#009AC7] border-white/75 text-white shadow-[0_2px_9px_rgba(0,154,199,0.7)]";
  }
  // GameCube -> Iconic GameCube Purple
  if (b === "GCN") {
    return "bg-[#6A3AB2] border-[#DDD6FE]/80 text-white shadow-[0_2px_10px_rgba(106,58,178,0.75)]";
  }
  // Nintendo DS / 3DS -> Sleek Cerulean/Magenta Handheld
  if (b === "NDS" || b === "3DS") {
    return "bg-[#C026D3]/90 border-[#F5D0FE]/65 text-white shadow-[0_2px_8px_rgba(192,38,211,0.55)]";
  }
  // Classic Nintendo / Retro -> Deep Violet
  if (["GBA", "GBC", "GB", "N64", "SNES", "NES"].includes(b)) {
    return "bg-[#5B21B6]/95 border-[#C4B5FD]/60 text-white shadow-[0_2px_8px_rgba(91,33,182,0.55)]";
  }
  // PC / Windows -> Slate Microsoft Blue
  if (b === "PC" || b === "WINDOWS") {
    return "bg-[#0284C7]/90 border-[#BAE6FD]/60 text-white shadow-[0_2px_8px_rgba(2,132,199,0.5)]";
  }
  // Steam -> Dark Navy + Steam Blue
  if (b === "STEAM") {
    return "bg-[#171A21]/92 border-[#66C0F4]/50 text-[#89D3FF]";
  }
  // Epic Games -> Dark Monochrome + White border
  if (b === "EPIC") {
    return "bg-zinc-900/95 border-white/35 text-white";
  }
  // Riot Games -> Riot Red
  if (b === "RIOT") {
    return "bg-[#D13639]/92 border-[#FCA5A5]/60 text-white shadow-[0_2px_8px_rgba(209,54,57,0.55)]";
  }
  // EA -> EA Blue
  if (b === "EA") {
    return "bg-[#0D47A1]/92 border-[#60A5FA]/60 text-white";
  }
  // Rockstar -> Rockstar Gold/Amber
  if (b === "ROCKSTAR") {
    return "bg-[#B45309]/92 border-[#FDE047]/65 text-[#FEF08A]";
  }
  // Microsoft Store / Xbox App -> Microsoft Blue
  if (b === "MS STORE" || b === "MSSTORE") {
    return "bg-[#0078D4]/92 border-[#7DD3FC]/60 text-white shadow-[0_2px_8px_rgba(0,120,212,0.5)]";
  }
  // GOG -> GOG Purple
  if (b === "GOG") {
    return "bg-[#6D28D9]/92 border-[#C4B5FD]/60 text-white";
  }
  // Ubisoft -> Ubisoft Blue
  if (b === "UBISOFT") {
    return "bg-[#1D4ED8]/92 border-[#93C5FD]/60 text-white";
  }
  // Game Launchers (Epic, Riot, Rockstar, Steam app, CurseForge, etc.)
  if (b === "LAUNCHER") {
    return "bg-amber-600/90 border-amber-300/55 text-white";
  }
  // Gaming Apps / Peripherals (Logitech G HUB, Unreal, Discord, etc.)
  if (b === "APP") {
    return "bg-emerald-700/88 border-emerald-300/50 text-white";
  }
  return "bg-black/78 border-white/20 text-white/95";
}

function getSpineBgClass(badge: string): string {
  const b = badge.trim().toUpperCase();
  if (
    ["PS4", "PS5", "PS3", "PS2", "PS1", "PSP", "PSV", "PS VITA"].includes(b)
  ) {
    return "bg-gradient-to-b from-[#00439C] to-[#002863] text-white border-r border-black/40";
  }
  if (b === "SWITCH 1" || b === "SWITCH" || b === "NSW" || b === "SWITCH 2") {
    return "bg-gradient-to-b from-[#E60012] to-[#B8000E] text-white border-r border-black/40";
  }
  if (
    ["XBOX", "X360", "XONE", "XBOX 360", "XBOX ONE", "XBOX SERIES", "XSX"].includes(b)
  ) {
    return "bg-gradient-to-b from-[#107C10] to-[#0A4E0A] text-white border-r border-black/40";
  }
  if (b === "PC" || b === "WINDOWS") {
    return "bg-gradient-to-b from-[#0284C7] to-[#075985] text-white border-r border-black/40";
  }
  if (b === "WII U" || b === "WIIU" || b === "WII") {
    return "bg-gradient-to-b from-[#009AC7] to-[#006687] text-white border-r border-black/40";
  }
  if (b === "GCN") {
    return "bg-gradient-to-b from-[#6A3AB2] to-[#3B1D6E] text-white border-r border-black/40";
  }
  return "bg-gradient-to-b from-[#1e263a] to-[#0f1420] text-slate-200 border-r border-black/50";
}

interface BadgePreset {
  label: string;
  badge: string;
  subBadge: string | null;
}

const CONSOLE_BADGE_GROUPS: Array<{ title: string; items: BadgePreset[] }> = [
  {
    title: "PC / Windows",
    items: [
      { label: "PC", badge: "PC", subBadge: "PORT" },
      { label: "Solo PORT", badge: "", subBadge: "PORT" },
      { label: "LAUNCHER", badge: "LAUNCHER", subBadge: null },
      { label: "APP", badge: "APP", subBadge: null },
    ],
  },
  {
    title: "Nintendo",
    items: [
      { label: "NES", badge: "NES", subBadge: "PORT" },
      { label: "SNES", badge: "SNES", subBadge: "PORT" },
      { label: "N64", badge: "N64", subBadge: "PORT" },
      { label: "GCN", badge: "GCN", subBadge: "PORT" },
      { label: "WII", badge: "WII", subBadge: "PORT" },
      { label: "WII U", badge: "WII U", subBadge: "PORT" },
      { label: "SWITCH 1", badge: "SWITCH 1", subBadge: "PORT" },
      { label: "SWITCH 2", badge: "SWITCH 2", subBadge: "PORT" },
      { label: "GB", badge: "GB", subBadge: "PORT" },
      { label: "GBC", badge: "GBC", subBadge: "PORT" },
      { label: "GBA", badge: "GBA", subBadge: "PORT" },
      { label: "NDS", badge: "NDS", subBadge: "PORT" },
      { label: "3DS", badge: "3DS", subBadge: "PORT" },
    ],
  },
  {
    title: "PlayStation",
    items: [
      { label: "PS1", badge: "PS1", subBadge: "PORT" },
      { label: "PS2", badge: "PS2", subBadge: "PORT" },
      { label: "PS3", badge: "PS3", subBadge: "PORT" },
      { label: "PS4", badge: "PS4", subBadge: "PORT" },
      { label: "PS5", badge: "PS5", subBadge: "PORT" },
      { label: "PSP", badge: "PSP", subBadge: "PORT" },
      { label: "PS VITA", badge: "PS VITA", subBadge: "PORT" },
    ],
  },
  {
    title: "Xbox",
    items: [
      { label: "XBOX", badge: "XBOX", subBadge: "PORT" },
      { label: "XBOX 360", badge: "XBOX 360", subBadge: "PORT" },
      { label: "XBOX ONE", badge: "XBOX ONE", subBadge: "PORT" },
      { label: "XBOX SERIES", badge: "XBOX SERIES", subBadge: "PORT" },
    ],
  },
];

const STORE_BADGE_PRESETS: BadgePreset[] = [
  { label: "STEAM", badge: "STEAM", subBadge: null },
  { label: "EPIC", badge: "EPIC", subBadge: null },
  { label: "RIOT", badge: "RIOT", subBadge: null },
  { label: "MS STORE", badge: "MS STORE", subBadge: null },
  { label: "EA", badge: "EA", subBadge: null },
  { label: "ROCKSTAR", badge: "ROCKSTAR", subBadge: null },
  { label: "XBOX", badge: "XBOX", subBadge: null },
  { label: "GOG", badge: "GOG", subBadge: null },
  { label: "UBISOFT", badge: "UBISOFT", subBadge: null },
];

export const GamesHubView: React.FC = () => {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [activeTabId, setActiveTabId] = useState<string>("steam");
  const [pinned, setPinned] = useState<boolean>(false);
  const [isVisible, setIsVisible] = useState<boolean>(() => !isTauriEnv());
  const visReceivedRef = useRef<boolean>(false);
  const [searchQuery, setSearchQuery] = useState<string>("");
  const [isDragHover, setIsDragHover] = useState<boolean>(false);
  const [syncingSteam, setSyncingSteam] = useState<boolean>(false);
  const [refreshingAllCovers, setRefreshingAllCovers] = useState<boolean>(false);
  const [refreshNotice, setRefreshNotice] = useState<string | null>(null);
  const [brokenPaths, setBrokenPaths] = useState<Record<string, true>>({});
  const markPathBroken = (path?: string | null) => {
    if (!path) return;
    setBrokenPaths((prev) => (prev[path] ? prev : { ...prev, [path]: true }));
  };

  const [hoveredGameId, setHoveredGameId] = useState<string | null>(null);
  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    game: GameEntry;
  } | null>(null);
  const [tabContextMenu, setTabContextMenu] = useState<{
    x: number;
    y: number;
    cat: GameCategory;
    confirmDelete: boolean;
    renaming: boolean;
    renameDraft: string;
  } | null>(null);
  const [coverModalState, setCoverModalState] = useState<{
    game: GameEntry;
    target: "front" | "box3d";
  } | null>(null);
  const [infoModalGame, setInfoModalGame] = useState<GameEntry | null>(null);
  const [emuModalState, setEmuModalState] = useState<{
    open: boolean;
    editing?: GameEntry | null;
  }>({ open: false, editing: null });
  const [addingCategory, setAddingCategory] = useState<boolean>(false);
  const [newCategoryName, setNewCategoryName] = useState<string>("");
  const [quickSettingsOpen, setQuickSettingsOpen] = useState<boolean>(false);
  const [previewSettings, setPreviewSettings] = useState<AppSettings | null>(null);
  const [systemPrefersLight, setSystemPrefersLight] = useState<boolean>(() =>
    typeof window !== "undefined" &&
    window.matchMedia?.("(prefers-color-scheme: light)").matches
  );

  const effectiveSettings = previewSettings ?? config?.settings;

  useEffect(() => {
    if (typeof window === "undefined" || !window.matchMedia) return;
    const mq = window.matchMedia("(prefers-color-scheme: light)");
    const onChange = (e: MediaQueryListEvent) => setSystemPrefersLight(e.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  const isLightTheme = useMemo(() => {
    const t = effectiveSettings?.hubTheme ?? effectiveSettings?.theme ?? "dark";
    if (t === "light") return true;
    if (t === "system") return systemPrefersLight;
    return false;
  }, [effectiveSettings?.hubTheme, effectiveSettings?.theme, systemPrefersLight]);

  const activeTabRef = useRef<string>("steam");
  activeTabRef.current = activeTabId;

  const categories: GameCategory[] = useMemo(
    () =>
      config?.gameCategories ?? [
        { id: "steam", name: "TIENDAS", kind: "steam" },
        { id: "ports", name: "PORTS / PC", kind: "ports" },
        { id: "emulators", name: "EMULADORES", kind: "emulators" },
      ],
    [config]
  );

  const visibleGames: GameEntry[] = useMemo(() => {
    const all = config?.games ?? [];
    const q = searchQuery.trim().toLowerCase();
    if (q) {
      return all.filter(
        (g) =>
          g.name.toLowerCase().includes(q) ||
          g.badge.toLowerCase().includes(q) ||
          (g.subBadge ?? "").toLowerCase().includes(q)
      );
    }
    return all.filter((g) => g.categoryId === activeTabId);
  }, [config, activeTabId, searchQuery]);

  useEffect(() => {
    if (!isTauriEnv()) return;

    let unlistenVis: (() => void) | undefined;
    let unlistenCfg: (() => void) | undefined;
    let unlistenDrag: (() => void) | undefined;
    let unlistenDrop: (() => void) | undefined;
    let unlistenSettings: (() => void) | undefined;

    void invoke<InitialStatePayload>("get_initial_state").then((res) => {
      if (res?.config) {
        setConfig(res.config);
        const firstId = res.config.gameCategories?.[0]?.id;
        if (firstId) setActiveTabId(firstId);
      }
      if (typeof res?.gamesPinned === "boolean") {
        setPinned(res.gamesPinned);
      }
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
      const vis = Boolean(ev.payload);
      setIsVisible(vis);
      if (!vis) {
        setContextMenu(null);
        setTabContextMenu(null);
        setIsDragHover(false);
      }
    }).then((fn) => {
      unlistenVis = fn;
    });

    void listen<ConfigUpdatedPayload>("games:config-updated", (ev) => {
      if (ev.payload?.config) {
        setConfig(ev.payload.config);
      }
    }).then((fn) => {
      unlistenCfg = fn;
    });

    void listen("games:open-settings", () => {
      if (isTauriEnv()) {
        void invoke("open_hub_settings");
      } else {
        setQuickSettingsOpen(true);
      }
    }).then((fn) => {
      unlistenSettings = fn;
    });

    void listen<boolean>("games:drag-hover", (ev) => {
      setIsDragHover(Boolean(ev.payload));
    }).then((fn) => {
      unlistenDrag = fn;
    });

    void listen<string[]>("games:dropped-paths", (ev) => {
      const paths = ev.payload ?? [];
      if (paths.length === 0) return;
      const targetTab =
        activeTabRef.current === "epic" ? "steam" : activeTabRef.current;
      void invoke<AppConfig>("add_paths_to_games", {
        categoryId: targetTab,
        paths,
      }).then((updated) => setConfig(updated));
    }).then((fn) => {
      unlistenDrop = fn;
    });

    const onWindowBlur = () => {
      void invoke("notify_window_blur");
    };
    window.addEventListener("blur", onWindowBlur);

    return () => {
      window.removeEventListener("blur", onWindowBlur);
      unlistenVis?.();
      unlistenCfg?.();
      unlistenDrag?.();
      unlistenDrop?.();
      unlistenSettings?.();
    };
  }, []);

  const cycleTab = useCallback(
    (delta: number) => {
      if (categories.length === 0) return;
      const curIdx = categories.findIndex((c) => c.id === activeTabId);
      const base = curIdx >= 0 ? curIdx : 0;
      const nextIdx =
        ((base + delta) % categories.length + categories.length) %
        categories.length;
      setActiveTabId(categories[nextIdx].id);
    },
    [categories, activeTabId]
  );

  useEffect(() => {
    if (!isVisible) return;

    const modalOpen =
      Boolean(coverModalState) ||
      Boolean(infoModalGame) ||
      emuModalState.open ||
      addingCategory ||
      quickSettingsOpen;

    const onKeyDown = (e: KeyboardEvent) => {
      const activeTag = (document.activeElement?.tagName ?? "").toLowerCase();
      const isTyping =
        activeTag === "input" ||
        activeTag === "textarea" ||
        activeTag === "select";

      if (e.key === "Escape") {
        e.preventDefault();
        if (tabContextMenu) {
          setTabContextMenu(null);
        } else if (contextMenu) {
          setContextMenu(null);
        } else if (coverModalState) {
          setCoverModalState(null);
        } else if (infoModalGame) {
          setInfoModalGame(null);
        } else if (emuModalState.open) {
          setEmuModalState({ open: false, editing: null });
        } else if (addingCategory) {
          setAddingCategory(false);
        } else if (quickSettingsOpen) {
          setQuickSettingsOpen(false);
          setPreviewSettings(null);
        } else if (searchQuery) {
          setSearchQuery("");
        } else if (isTauriEnv()) {
          void invoke("hide_window");
        }
        return;
      }

      if (!modalOpen && !isTyping) {
        if (e.key === "ArrowRight") {
          e.preventDefault();
          cycleTab(1);
        } else if (e.key === "ArrowLeft") {
          e.preventDefault();
          cycleTab(-1);
        }
      }
    };

    const onPaste = async (e: ClipboardEvent) => {
      if (coverModalState || modalOpen) return;
      const targetId = contextMenu?.game.id ?? hoveredGameId;
      if (!targetId) return;

      const items = e.clipboardData?.items;
      if (items) {
        for (const item of Array.from(items)) {
          if (item.type.startsWith("image/")) {
            e.preventDefault();
            const file = item.getAsFile();
            if (!file) return;
            const buf = await file.arrayBuffer();
            const bytes = Array.from(new Uint8Array(buf));
            const cfg = await invoke<AppConfig>("set_game_cover_from_bytes", {
              gameId: targetId,
              bytes,
            });
            setConfig(cfg);
            return;
          }
        }
      }

      const text = e.clipboardData?.getData("text/plain")?.trim();
      if (text && (text.startsWith("http://") || text.startsWith("https://"))) {
        e.preventDefault();
        const cfg = await invoke<AppConfig>("set_game_cover_from_url", {
          gameId: targetId,
          url: text,
        });
        setConfig(cfg);
      }
    };

    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("paste", onPaste);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("paste", onPaste);
    };
  }, [
    isVisible,
    coverModalState,
    infoModalGame,
    emuModalState.open,
    addingCategory,
    quickSettingsOpen,
    contextMenu,
    searchQuery,
    hoveredGameId,
    cycleTab,
  ]);

  const togglePin = async () => {
    const next = !pinned;
    setPinned(next);
    if (isTauriEnv()) {
      await invoke("set_window_pinned", { pinned: next });
    }
  };

  const handleResyncSteam = async () => {
    setSyncingSteam(true);
    try {
      const cfg = await invoke<AppConfig>("sync_steam_library");
      setConfig(cfg);
    } finally {
      setSyncingSteam(false);
    }
  };

  const handleLaunchGame = async (game: GameEntry) => {
    await invoke("launch_game_item", { gameId: game.id });
  };

  const handleAddFolder = () => {
    const targetTab = activeTabId === "epic" ? "steam" : activeTabId;
    void invoke<AppConfig | null>("pick_and_add_game_folder", {
      categoryId: targetTab,
    }).then((cfg) => {
      if (cfg) setConfig(cfg);
    });
  };

  const handleAddFiles = () => {
    const targetTab = activeTabId === "epic" ? "steam" : activeTabId;
    void invoke<AppConfig | null>("pick_and_add_port_files", {
      categoryId: targetTab,
    }).then((cfg) => {
      if (cfg) setConfig(cfg);
    });
  };

  const handleApplyQuickBadge = async (
    gameId: string,
    badge: string,
    subBadge: string | null
  ) => {
    const cfg = await invoke<AppConfig>("set_game_badges", {
      gameId,
      badge,
      subBadge,
    });
    setConfig(cfg);
    setContextMenu(null);
  };

  const handleCreateCategory = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newCategoryName.trim()) return;
    const cfg = await invoke<AppConfig>("add_game_category", {
      name: newCategoryName.trim(),
    });
    setConfig(cfg);
    const newest = cfg.gameCategories[cfg.gameCategories.length - 1];
    if (newest) setActiveTabId(newest.id);
    setNewCategoryName("");
    setAddingCategory(false);
  };

  const handleReorderCategory = async (
    categoryId: string,
    direction: "first" | "left" | "right"
  ) => {
    const cfg = await invoke<AppConfig>("reorder_game_category", {
      categoryId,
      direction,
    });
    setConfig(cfg);
    setTabContextMenu(null);
  };

  const handleRenameCategorySubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!tabContextMenu || !tabContextMenu.renameDraft.trim()) return;
    const cfg = await invoke<AppConfig>("rename_game_category", {
      categoryId: tabContextMenu.cat.id,
      newName: tabContextMenu.renameDraft.trim(),
    });
    setConfig(cfg);
    setTabContextMenu(null);
  };

  const handleConfirmDeleteCategory = async (cat: GameCategory) => {
    if (["steam", "epic", "ports", "emulators"].includes(cat.id)) return;
    const cfg = await invoke<AppConfig>("remove_game_category", {
      categoryId: cat.id,
    });
    setConfig(cfg);
    setTabContextMenu(null);
    if (activeTabId === cat.id) {
      setActiveTabId(cfg.gameCategories[0]?.id ?? "steam");
    }
  };

  const handleRefreshAllCovers = async () => {
    if (refreshingAllCovers) return;
    setRefreshingAllCovers(true);
    try {
      const count = await invoke<number>("refresh_all_launchbox_artwork", {
        forceAll: true,
      });
      setRefreshNotice(
        count > 0
          ? `Actualizando ${count} juegos…`
          : "No hay juegos elegibles"
      );
      window.setTimeout(() => setRefreshNotice(null), 4500);
    } catch (err) {
      setRefreshNotice(String(err));
      window.setTimeout(() => setRefreshNotice(null), 4500);
    } finally {
      window.setTimeout(() => setRefreshingAllCovers(false), 1200);
    }
  };

  const accentRgb = resolveAccentRgb(
    effectiveSettings?.hubAccentColor ?? effectiveSettings?.accentColor
  );
  const hubRadius = resolveHubRadius(effectiveSettings?.borderRadius);
  const hubOpacity = effectiveSettings?.hubOpacity ?? effectiveSettings?.glassOpacity ?? 0.55;
  const hubBgPath = effectiveSettings?.hubBackgroundPath ?? null;
  const hubBgDim = effectiveSettings?.hubBackgroundDim ?? 0.55;
  const hubBgBlur = effectiveSettings?.hubBackgroundBlur ?? 0;
  const hubBox3d = effectiveSettings?.hubBox3d ?? false;
  const hubHoverBackCover = effectiveSettings?.hubHoverBackCover ?? true;
  const hubSnow = effectiveSettings?.hubSnow ?? true;
  const hubShowBadges = effectiveSettings?.hubShowBadges ?? true;

  return (
    <div
      onClick={() => {
        setContextMenu(null);
        setTabContextMenu(null);
      }}
      onContextMenu={(e) => e.preventDefault()}
      style={
        {
          "--glass-opacity": String(hubOpacity),
          "--accent-rgb": accentRgb,
          "--hub-radius": hubRadius,
        } as React.CSSProperties
      }
      className={`hub-surface relative w-full h-full flex flex-col overflow-hidden transition-colors ${
        isLightTheme ? "theme-light" : ""
      } ${isDragHover ? "!border-indigo-400/80" : ""}`}
    >
      <WindowResizeHandles />
      <SnowfallOverlay
        active={hubSnow && isVisible}
        variant="hub"
        isLight={isLightTheme}
      />
      {/* Optional custom background photo layer */}
      {hubBgPath && (
        <div className="pointer-events-none absolute inset-0 z-0 overflow-hidden">
          <img
            src={convertFileSrc(hubBgPath)}
            alt=""
            aria-hidden="true"
            draggable={false}
            style={{
              filter: hubBgBlur > 0 ? `blur(${hubBgBlur}px)` : undefined,
              transform: hubBgBlur > 0 ? "scale(1.06)" : undefined,
            }}
            className="w-full h-full object-cover select-none"
          />
          <div
            style={{
              backgroundColor: isLightTheme
                ? `rgba(241, 245, 249, ${hubBgDim})`
                : `rgba(10, 14, 23, ${hubBgDim})`,
            }}
            className="absolute inset-0"
          />
        </div>
      )}

      {/* Drag & Drop visual overlay */}
      {isDragHover && (
        <div className="pointer-events-none absolute inset-0 z-40 bg-slate-950/65 backdrop-blur-[2px] flex items-center justify-center">
          <div className="px-5 py-3 rounded-2xl bg-indigo-500/20 border border-indigo-400/60 text-sm font-medium text-indigo-100">
            Soltar carpetas o accesos (.url / .lnk / .exe) en{" "}
            {categories.find((c) => c.id === activeTabId)?.name ??
              activeTabId.toUpperCase()}
          </div>
        </div>
      )}

      {/* Top-left subtle brand & Author credit */}
      <div className="pointer-events-none absolute top-3 left-3.5 z-20 flex items-center gap-1.5 opacity-65">
        <span className="text-[10px] font-semibold tracking-wider uppercase text-slate-300">
          FloatingAX
        </span>
        <span className="text-[9.5px] text-slate-400">· por AlexP</span>
      </div>

      {/* Top-right Drag (when pinned), Pin, Settings & Close icons */}
      <div className="absolute top-2.5 right-3.5 z-30 flex items-center gap-1.5">
        {pinned && (
          <button
            type="button"
            onMouseDown={(e) => {
              if (e.button === 0) void invoke("start_games_drag");
            }}
            title="Arrastra para mover la ventana"
            className="p-1.5 rounded-lg text-indigo-300/85 hover:text-white hover:bg-white/[0.1] cursor-grab active:cursor-grabbing transition-colors"
          >
            <GripHorizontal className="w-3.5 h-3.5" />
          </button>
        )}
        <button
          type="button"
          onClick={() => void togglePin()}
          title={
            pinned
              ? "Ventana fijada (puedes arrastrarla)"
              : "Fijar ventana (Pin)"
          }
          className={`p-1.5 rounded-lg border transition-colors ${
            pinned
              ? "accent-pill-active"
              : "border-transparent text-slate-400 hover:text-white hover:bg-white/[0.08]"
          }`}
        >
          <Pin className="w-3.5 h-3.5 rotate-45" />
        </button>
        <button
          type="button"
          onClick={() => {
            if (isTauriEnv()) {
              void invoke("open_hub_settings");
            } else {
              setQuickSettingsOpen((v) => {
                if (v) setPreviewSettings(null);
                return !v;
              });
            }
          }}
          title="Personalización y Ajustes"
          className="p-1.5 rounded-lg text-slate-400 hover:text-white hover:bg-white/[0.08] transition-colors"
        >
          <Settings className="w-3.5 h-3.5" />
        </button>
        <button
          type="button"
          onClick={() => {
            if (isTauriEnv()) {
              void invoke("hide_window");
            }
          }}
          title="Cerrar Hub de Juegos (Esc)"
          className="p-1.5 rounded-lg text-slate-400 hover:text-rose-200 hover:bg-rose-500/20 transition-colors"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>

      {/* Header Pill Tabs (draggable when pinned if grabbing empty header space) */}
      <div
        onMouseDown={(e) => {
          if (
            pinned &&
            e.button === 0 &&
            !(e.target as HTMLElement).closest("button,input,form")
          ) {
            void invoke("start_games_drag");
          }
        }}
        onWheel={(e) => {
          const d = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
          if (d !== 0) cycleTab(d > 0 ? 1 : -1);
        }}
        className={`relative z-10 pt-4 pb-2 px-36 flex items-center justify-center gap-2 overflow-x-auto no-scrollbar shrink-0 ${
          pinned ? "cursor-grab active:cursor-grabbing" : ""
        }`}
      >
        {categories.map((cat) => {
          const active = cat.id === activeTabId && !searchQuery.trim();
          return (
            <button
              key={cat.id}
              type="button"
              onClick={() => {
                setSearchQuery("");
                setActiveTabId(cat.id);
              }}
              onContextMenu={(e) => {
                e.preventDefault();
                e.stopPropagation();
                setContextMenu(null);
                setTabContextMenu({
                  x: Math.max(10, Math.min(e.clientX, window.innerWidth - 230)),
                  y: Math.max(10, Math.min(e.clientY, window.innerHeight - 230)),
                  cat,
                  confirmDelete: false,
                  renaming: false,
                  renameDraft: cat.name,
                });
              }}
              title={`${cat.name} (clic derecho para ordenar o editar)`}
              className={`flex items-center gap-1.5 px-3.5 py-1.5 rounded-full text-[11px] font-semibold tracking-wider uppercase border transition-all shrink-0 ${
                active
                  ? "accent-tab-active"
                  : "bg-white/[0.04] border-white/10 text-slate-300/85 hover:text-white hover:bg-white/[0.08]"
              }`}
            >
              {renderCategoryIcon(cat)}
              <span>{cat.name}</span>
            </button>
          );
        })}

        {addingCategory ? (
          <form
            onSubmit={(e) => void handleCreateCategory(e)}
            className="flex items-center gap-1 bg-white/[0.07] border border-indigo-400/60 rounded-full px-2.5 py-1"
          >
            <input
              autoFocus
              type="text"
              value={newCategoryName}
              onChange={(e) => setNewCategoryName(e.target.value)}
              placeholder="NUEVA..."
              className="w-20 bg-transparent text-[11px] uppercase text-white outline-none"
            />
            <button type="submit" className="text-emerald-300 hover:text-white">
              <Check className="w-3.5 h-3.5" />
            </button>
            <button
              type="button"
              onClick={() => setAddingCategory(false)}
              className="text-slate-400 hover:text-white"
            >
              <X className="w-3.5 h-3.5" />
            </button>
          </form>
        ) : (
          <button
            type="button"
            onClick={() => setAddingCategory(true)}
            title="Crear nueva categoría"
            className="w-7 h-7 rounded-full bg-white/[0.05] hover:bg-white/[0.12] border border-white/10 flex items-center justify-center text-slate-300 hover:text-white transition-colors shrink-0"
          >
            <Plus className="w-3.5 h-3.5" />
          </button>
        )}
      </div>

      {/* Central 4x2 Vertical Cover Grid */}
      <div className="relative z-10 flex-1 overflow-y-auto hub-scroll px-10 py-2 flex flex-col items-center">
        {visibleGames.length === 0 ? (
          <div className="w-full h-full flex flex-col items-center justify-center text-center gap-3">
            <div className="w-12 h-12 rounded-2xl bg-white/[0.05] border border-white/10 flex items-center justify-center">
              <Gamepad2 className="w-6 h-6 text-indigo-300/80" />
            </div>
            <div className="space-y-1 max-w-md">
              <p className="text-xs font-medium text-slate-200">
                {searchQuery.trim()
                  ? `Sin resultados para "${searchQuery}"`
                  : activeTabId === "steam"
                  ? "Sincroniza Steam / Epic / Riot / MS Store o añade juegos"
                  : activeTabId === "emulators"
                  ? "Importa tu carpeta de Emuladores y Launchers (Steam, Epic, Riot, Dolphin, Cemu, Logitech...)"
                  : "Importa tu carpeta de Juegos Port o selecciona accesos (.lnk / .exe)"}
              </p>
              <p className="text-[11px] text-slate-400">
                {activeTabId === "steam"
                  ? "Puedes sincronizar tiendas automáticamente o agregar cualquier acceso directo (.url / .lnk / .exe)."
                  : "Nota: al elegir carpeta en Windows los archivos .lnk/.exe no se muestran en la vista previa, solo pulsa 'Seleccionar carpeta' y FloatingAX los cargará todos."}
              </p>
            </div>
            <div className="flex items-center gap-2 flex-wrap justify-center">
              {activeTabId === "steam" ? (
                <>
                  <button
                    type="button"
                    onClick={() => void handleResyncSteam()}
                    className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-indigo-500/25 hover:bg-indigo-500/35 border border-indigo-400/50 text-xs font-medium text-indigo-100 transition-colors"
                  >
                    <RefreshCw
                      className={`w-3.5 h-3.5 ${syncingSteam ? "animate-spin" : ""}`}
                    />
                    <span>Sincronizar Tiendas</span>
                  </button>
                  <button
                    type="button"
                    onClick={handleAddFolder}
                    className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-white/[0.06] hover:bg-white/[0.11] border border-white/10 text-xs text-slate-200 hover:text-white transition-colors"
                  >
                    <FolderOpen className="w-3.5 h-3.5 text-amber-300" />
                    <span>Añadir carpeta</span>
                  </button>
                  <button
                    type="button"
                    onClick={handleAddFiles}
                    className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-white/[0.06] hover:bg-white/[0.11] border border-white/10 text-xs text-slate-200 hover:text-white transition-colors"
                  >
                    <Plus className="w-3.5 h-3.5 text-sky-300" />
                    <span>+ Juego</span>
                  </button>
                </>
              ) : (
                <>
                  <button
                    type="button"
                    onClick={handleAddFolder}
                    className="flex items-center gap-1.5 px-4 py-1.5 rounded-full bg-indigo-500/25 hover:bg-indigo-500/35 border border-indigo-400/55 text-xs font-medium text-indigo-100 transition-colors"
                  >
                    <FolderOpen className="w-3.5 h-3.5 text-amber-300" />
                    <span>Importar carpeta completa</span>
                  </button>
                  <button
                    type="button"
                    onClick={handleAddFiles}
                    className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-white/[0.06] hover:bg-white/[0.11] border border-white/10 text-xs text-slate-200 hover:text-white transition-colors"
                  >
                    <Plus className="w-3.5 h-3.5 text-sky-300" />
                    <span>Elegir archivos (.lnk / .exe)</span>
                  </button>
                  {activeTabId === "emulators" && (
                    <button
                      type="button"
                      onClick={() => setEmuModalState({ open: true, editing: null })}
                      className="flex items-center gap-1.5 px-3 py-1.5 rounded-full bg-white/[0.05] hover:bg-white/[0.1] border border-white/10 text-xs text-slate-300 hover:text-white transition-colors"
                    >
                      <Cpu className="w-3.5 h-3.5 text-indigo-300" />
                      <span>ROM con preset</span>
                    </button>
                  )}
                </>
              )}
            </div>
          </div>
        ) : (
          <div className="grid grid-cols-[repeat(auto-fill,minmax(116px,1fr))] w-full justify-items-center gap-x-5 gap-y-4">
            {visibleGames.map((game) => {
              const topBadge = game.badge?.trim() ?? "";
              const bottomBadge =
                game.subBadge?.trim() ||
                (game.categoryId === "ports" && topBadge !== "PORT"
                  ? "PORT"
                  : "");

              // Avoid showing duplicate "PORT" on both top and bottom
              const effectiveTop =
                topBadge === "PORT" && bottomBadge === "PORT" ? "" : topBadge;

              const validCoverPath =
                game.coverPath && !brokenPaths[game.coverPath]
                  ? game.coverPath
                  : null;
              const validBox3dPath =
                game.box3dCoverPath && !brokenPaths[game.box3dCoverPath]
                  ? game.box3dCoverPath
                  : null;
              const validBackPath =
                game.backCoverPath && !brokenPaths[game.backCoverPath]
                  ? game.backCoverPath
                  : null;

              const hasBackFlip =
                hubHoverBackCover && Boolean(validBackPath);

              const renderFrontMedia = () => (
                <>
                  {validCoverPath ? (
                    <img
                      src={convertFileSrc(validCoverPath)}
                      alt={game.name}
                      loading="lazy"
                      decoding="async"
                      draggable={false}
                      onError={() => markPathBroken(validCoverPath)}
                      className="w-full h-full object-cover"
                    />
                  ) : (
                    <div className="relative w-full h-full flex flex-col items-center justify-center p-3 overflow-hidden">
                      {game.iconPath && (
                        <img
                          src={convertFileSrc(game.iconPath)}
                          alt=""
                          aria-hidden="true"
                          draggable={false}
                          className="pointer-events-none absolute inset-0 w-full h-full object-cover scale-150 blur-xl opacity-30"
                        />
                      )}
                      {game.iconPath ? (
                        <img
                          src={convertFileSrc(game.iconPath)}
                          alt={game.name}
                          loading="lazy"
                          decoding="async"
                          draggable={false}
                          className="relative w-14 h-14 object-contain drop-shadow-[0_5px_12px_rgba(0,0,0,0.65)]"
                        />
                      ) : (
                        <Gamepad2 className="relative w-10 h-10 text-slate-400/70" />
                      )}
                    </div>
                  )}

                  {hubShowBadges && effectiveTop && (
                    <span
                      className={`absolute top-1.5 right-1.5 px-1.5 py-[2.5px] rounded-[5px] backdrop-blur-sm border text-[8.5px] leading-none font-extrabold tracking-wider uppercase inline-flex items-center gap-1 ${getBadgeColorClasses(
                        effectiveTop
                      )}`}
                    >
                      <BrandLogo badge={effectiveTop} className="w-2.5 h-2.5 shrink-0" />
                      <span>{effectiveTop}</span>
                    </span>
                  )}

                  {hubShowBadges && bottomBadge && (
                    <span className="absolute bottom-1.5 right-1.5 px-1.5 py-[2px] rounded-[5px] bg-black/80 backdrop-blur-sm border border-white/20 text-[8.5px] leading-none font-bold tracking-wider uppercase text-slate-100 shadow">
                      {bottomBadge}
                    </span>
                  )}
                </>
              );

              return (
                <div
                  key={game.id}
                  onMouseEnter={() => setHoveredGameId(game.id)}
                  onMouseLeave={() =>
                    setHoveredGameId((prev) => (prev === game.id ? null : prev))
                  }
                  onClick={() => void handleLaunchGame(game)}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    e.stopPropagation();
                    const clampedX = Math.max(
                      10,
                      Math.min(e.clientX, window.innerWidth - 280)
                    );
                    const clampedY = Math.max(
                      10,
                      Math.min(e.clientY, window.innerHeight - 385)
                    );
                    setContextMenu({ x: clampedX, y: clampedY, game });
                  }}
                  className="relative w-[114px] flex flex-col items-center group cursor-pointer select-none"
                >
                  {/* Quick Game Info button on hover (works cleanly in both 2D & 3D modes) */}
                  <button
                    type="button"
                    onClick={(e) => {
                      e.stopPropagation();
                      setContextMenu(null);
                      setInfoModalGame(game);
                    }}
                    title="Ver información del juego"
                    className="opacity-0 group-hover:opacity-100 transition-opacity duration-150 absolute top-1.5 left-1.5 z-30 w-5 h-5 rounded-full bg-black/75 hover:bg-indigo-500/90 border border-white/25 text-white flex items-center justify-center shadow-md"
                  >
                    <Info className="w-3 h-3" />
                  </button>
                  {hubBox3d ? (
                    validBox3dPath ? (
                      /* Real LaunchBox Transparent Box-3D Physical Case PNG */
                      <div className="game-card-scene relative w-[114px] h-[164px] flex items-center justify-center">
                        <div
                          className={`card-2d-flipper ${
                            hasBackFlip ? "has-back" : ""
                          }`}
                        >
                          <div className="card-face !bg-transparent !border-0 !shadow-none flex items-center justify-center p-0.5">
                            <img
                              src={convertFileSrc(validBox3dPath)}
                              alt={game.name}
                              loading="lazy"
                              decoding="async"
                              draggable={false}
                              onError={() => markPathBroken(validBox3dPath)}
                              className="max-w-full max-h-full object-contain drop-shadow-[0_12px_18px_rgba(0,0,0,0.72)] transition-transform duration-300 group-hover:-translate-y-1 group-hover:scale-[1.03]"
                            />
                          </div>

                          {hasBackFlip && validBackPath && (
                            <div className="card-face card-face-back bg-[#111622] border border-white/30 shadow-[0_10px_24px_rgba(0,0,0,0.65)]">
                              <img
                                src={convertFileSrc(validBackPath)}
                                alt={`${game.name} contraportada`}
                                loading="lazy"
                                decoding="async"
                                draggable={false}
                                onError={() => markPathBroken(validBackPath)}
                                className="w-full h-full object-cover"
                              />
                            </div>
                          )}
                        </div>
                      </div>
                    ) : (
                    /* Fallback CSS Physical 3D Game Case View */
                    <div className="game-card-scene relative w-[114px] h-[164px] flex items-center justify-center">
                      <div
                        className={`box3d-wrapper ${
                          hasBackFlip ? "has-back-hover" : ""
                        }`}
                      >
                        {/* Front Cover */}
                        <div className="box3d-face-front bg-gradient-to-b from-[#1e263a] to-[#111622] border border-white/20 shadow-xl">
                          {renderFrontMedia()}
                          <div className="box3d-plastic-sheen pointer-events-none absolute inset-0" />
                        </div>

                        {/* Left Physical Spine */}
                        <div
                          className={`box3d-face-spine flex items-center justify-center ${
                            game.spineCoverPath
                              ? "bg-[#111622]"
                              : getSpineBgClass(effectiveTop)
                          }`}
                        >
                          {game.spineCoverPath ? (
                            <img
                              src={convertFileSrc(game.spineCoverPath)}
                              alt=""
                              loading="lazy"
                              decoding="async"
                              draggable={false}
                              className="w-full h-full object-cover"
                            />
                          ) : (
                            <span
                              style={{ writingMode: "vertical-rl" }}
                              className="text-[7px] font-bold tracking-wider uppercase rotate-180 truncate max-h-[144px] px-0.5 opacity-90"
                            >
                              {game.name}
                            </span>
                          )}
                        </div>

                        {/* Right Plastic Edge */}
                        <div className="box3d-face-edge bg-[#0c101a]/95 border-l border-white/10" />

                        {/* Back Cover */}
                        <div className="box3d-face-back bg-gradient-to-b from-[#181f30] to-[#0c1019] border border-white/20 shadow-xl">
                          {validBackPath ? (
                            <img
                              src={convertFileSrc(validBackPath)}
                              alt={`${game.name} contraportada`}
                              loading="lazy"
                              decoding="async"
                              draggable={false}
                              onError={() => markPathBroken(validBackPath)}
                              className="w-full h-full object-cover"
                            />
                          ) : (
                            <div className="w-full h-full flex flex-col items-center justify-center p-2 text-center gap-1.5">
                              <span className="text-[10px] font-semibold text-slate-200 line-clamp-3">
                                {game.name}
                              </span>
                              {effectiveTop && (
                                <span
                                  className={`px-1.5 py-0.5 rounded text-[8px] font-bold border ${getBadgeColorClasses(
                                    effectiveTop
                                  )}`}
                                >
                                  {effectiveTop}
                                </span>
                              )}
                            </div>
                          )}
                          <div className="box3d-plastic-sheen pointer-events-none absolute inset-0" />
                        </div>
                      </div>
                      <div className="pointer-events-none absolute -bottom-1.5 left-1/2 -translate-x-1/2 w-24 h-2.5 rounded-full bg-black/55 blur-[4px] group-hover:w-20 group-hover:opacity-80 transition-all" />
                    </div>
                    )
                  ) : (
                    /* Standard 2D Cover Card with optional Hover Flip to Back Cover */
                    <div className="game-card-scene relative w-[114px] h-[164px]">
                      <div
                        className={`card-2d-flipper ${
                          hasBackFlip ? "has-back" : ""
                        }`}
                      >
                        <div className="card-face bg-gradient-to-b from-[#1e263a] to-[#111622] border border-white/15 shadow-lg group-hover:border-white/35 group-hover:shadow-[0_8px_20px_rgba(0,0,0,0.5)]">
                          {renderFrontMedia()}
                        </div>

                        {hasBackFlip && validBackPath && (
                          <div className="card-face card-face-back bg-[#111622] border border-white/30 shadow-[0_10px_24px_rgba(0,0,0,0.6)]">
                            <img
                              src={convertFileSrc(validBackPath)}
                              alt={`${game.name} contraportada`}
                              loading="lazy"
                              decoding="async"
                              draggable={false}
                              onError={() => markPathBroken(validBackPath)}
                              className="w-full h-full object-cover"
                            />
                          </div>
                        )}
                      </div>
                    </div>
                  )}

                  {/* Centered Title below cover */}
                  <span className="mt-1.5 text-[11px] leading-[1.2] font-medium text-slate-200 group-hover:text-white text-center line-clamp-2 max-w-[116px]">
                    {game.name}
                  </span>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Bottom Bar: Search Input + Folder/File Actions + Discrete Tab Dots */}
      <div className="hub-footer-bar relative z-10 h-[38px] px-5 border-t border-white/[0.08] flex items-center justify-between shrink-0">
        <div className="flex items-center gap-2 w-48">
          <Search className="w-3.5 h-3.5 text-slate-400 shrink-0" />
          <input
            type="text"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Buscar juego o launcher..."
            className="w-full bg-transparent text-xs text-slate-100 placeholder-slate-400/80 outline-none"
          />
          {searchQuery && (
            <button
              type="button"
              onClick={() => setSearchQuery("")}
              className="text-slate-400 hover:text-white"
            >
              <X className="w-3 h-3" />
            </button>
          )}
        </div>

        <div className="flex items-center gap-3">
          {refreshNotice && (
            <span className="text-[10.5px] text-indigo-300 truncate max-w-[160px]">
              {refreshNotice}
            </span>
          )}
          <button
            type="button"
            onClick={() => void handleRefreshAllCovers()}
            className="text-[11px] text-slate-300 hover:text-emerald-300 flex items-center gap-1 transition-colors shrink-0"
            title="Actualizar portadas, Box 3D, contraportadas y banners de todos los juegos"
          >
            <RefreshCw
              className={`w-3 h-3 text-emerald-300 ${
                refreshingAllCovers ? "animate-spin" : ""
              }`}
            />
            <span>Actualizar portadas</span>
          </button>
          {activeTabId === "steam" ? (
            <>
              <button
                type="button"
                onClick={() => void handleResyncSteam()}
                className="text-[11px] text-slate-300 hover:text-indigo-300 flex items-center gap-1 transition-colors"
                title="Sincronizar Steam, Epic Games, Riot y Microsoft Store"
              >
                <RefreshCw
                  className={`w-3 h-3 ${syncingSteam ? "animate-spin" : ""}`}
                />
                <span>Sincronizar</span>
              </button>
              <button
                type="button"
                onClick={handleAddFolder}
                className="text-[11px] text-slate-300 hover:text-indigo-300 flex items-center gap-1 transition-colors"
                title="Importar una carpeta de juegos (.url, .lnk, .exe)"
              >
                <FolderOpen className="w-3.5 h-3.5 text-amber-300/90" />
                <span>Carpeta</span>
              </button>
              <button
                type="button"
                onClick={handleAddFiles}
                className="text-[11px] text-slate-300 hover:text-white flex items-center gap-0.5 transition-colors"
                title="Agregar juego manualmente (.url, .lnk, .exe)"
              >
                <Plus className="w-3 h-3 text-sky-300" />
                <span>Juego</span>
              </button>
            </>
          ) : (
            <>
              <button
                type="button"
                onClick={handleAddFolder}
                className="text-[11px] text-slate-300 hover:text-indigo-300 flex items-center gap-1 transition-colors"
                title="Importar todos los .lnk, .url y .exe de una carpeta"
              >
                <FolderOpen className="w-3.5 h-3.5 text-amber-300/90" />
                <span>Añadir carpeta</span>
              </button>
              <button
                type="button"
                onClick={handleAddFiles}
                className="text-[11px] text-slate-400 hover:text-white flex items-center gap-0.5 transition-colors"
                title="Elegir accesos directos .lnk o ejecutables .exe"
              >
                <Plus className="w-3 h-3 text-sky-300" />
                <span>Archivos</span>
              </button>
              {activeTabId === "emulators" && (
                <button
                  type="button"
                  onClick={() => setEmuModalState({ open: true, editing: null })}
                  className="text-[11px] text-slate-400 hover:text-indigo-300 flex items-center gap-0.5 transition-colors"
                  title="Configurar ROM con argumentos de emulador"
                >
                  <Plus className="w-3 h-3" />
                  <span>ROM</span>
                </button>
              )}
            </>
          )}

          {/* Discrete tab indicator dots */}
          <div className="flex items-center gap-1.5 pl-1">
            {categories.map((cat) => {
              const active = cat.id === activeTabId;
              return (
                <button
                  key={cat.id}
                  type="button"
                  onClick={() => setActiveTabId(cat.id)}
                  title={cat.name}
                  className={`rounded-full transition-all ${
                    active
                      ? "w-2 h-2 bg-white shadow-[0_0_6px_rgba(255,255,255,0.8)]"
                      : "w-1.5 h-1.5 bg-transparent border border-slate-400/60 hover:border-white"
                  }`}
                />
              );
            })}
          </div>
        </div>
      </div>

      {/* Category Tab Context Menu (Reorder, Rename, Confirmed Delete — never accidental!) */}
      {tabContextMenu && (
        <div
          onClick={(e) => e.stopPropagation()}
          onWheel={(e) => e.stopPropagation()}
          style={{ left: tabContextMenu.x, top: tabContextMenu.y }}
          className="fixed z-50 w-[215px] max-h-[340px] overflow-y-auto hub-scroll rounded-xl bg-[#141926]/95 backdrop-blur-md border border-white/15 shadow-2xl py-1.5 px-1.5 text-xs text-slate-100"
        >
          <div className="px-2.5 py-1 text-[11px] font-semibold text-slate-400 truncate border-b border-white/[0.08] mb-1">
            Pestaña: {tabContextMenu.cat.name}
          </div>

          <button
            type="button"
            onClick={() =>
              void handleReorderCategory(tabContextMenu.cat.id, "first")
            }
            className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg hover:bg-white/10"
          >
            <ArrowUpToLine className="w-3.5 h-3.5 text-indigo-300" />
            <span>Poner primero</span>
          </button>

          <button
            type="button"
            onClick={() =>
              void handleReorderCategory(tabContextMenu.cat.id, "left")
            }
            className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg hover:bg-white/10"
          >
            <ArrowLeft className="w-3.5 h-3.5 text-slate-300" />
            <span>Mover a la izquierda</span>
          </button>

          <button
            type="button"
            onClick={() =>
              void handleReorderCategory(tabContextMenu.cat.id, "right")
            }
            className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg hover:bg-white/10"
          >
            <ArrowRight className="w-3.5 h-3.5 text-slate-300" />
            <span>Mover a la derecha</span>
          </button>

          <div className="my-1 border-t border-white/[0.08]" />

          {tabContextMenu.renaming ? (
            <form
              onSubmit={(e) => void handleRenameCategorySubmit(e)}
              className="px-1.5 py-1 flex items-center gap-1"
            >
              <input
                autoFocus
                type="text"
                value={tabContextMenu.renameDraft}
                onChange={(e) =>
                  setTabContextMenu((prev) =>
                    prev ? { ...prev, renameDraft: e.target.value } : null
                  )
                }
                className="flex-1 min-w-0 rounded-lg bg-white/[0.08] border border-indigo-400/60 px-2 py-1 text-[11px] uppercase text-white outline-none"
              />
              <button
                type="submit"
                className="p-1 rounded bg-emerald-500/25 text-emerald-200 hover:bg-emerald-500/40"
              >
                <Check className="w-3.5 h-3.5" />
              </button>
            </form>
          ) : (
            <button
              type="button"
              onClick={() =>
                setTabContextMenu((prev) =>
                  prev ? { ...prev, renaming: true } : null
                )
              }
              className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg hover:bg-white/10"
            >
              <Pencil className="w-3.5 h-3.5 text-sky-300" />
              <span>Renombrar pestaña…</span>
            </button>
          )}

          {!["steam", "epic", "ports", "emulators"].includes(
            tabContextMenu.cat.id
          ) && (
            <>
              <div className="my-1 border-t border-white/[0.08]" />
              {tabContextMenu.confirmDelete ? (
                <button
                  type="button"
                  onClick={() =>
                    void handleConfirmDeleteCategory(tabContextMenu.cat)
                  }
                  className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg bg-rose-500/25 text-rose-200 hover:bg-rose-500/40 font-semibold"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                  <span>Confirmar eliminar</span>
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() =>
                    setTabContextMenu((prev) =>
                      prev ? { ...prev, confirmDelete: true } : null
                    )
                  }
                  className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-rose-300 hover:bg-rose-500/15"
                >
                  <Trash2 className="w-3.5 h-3.5" />
                  <span>Eliminar pestaña…</span>
                </button>
              )}
            </>
          )}
        </div>
      )}

      {/* Card Right-Click Context Menu with 1-Click Console Badge Selector */}
      {contextMenu && (
        <div
          onClick={(e) => e.stopPropagation()}
          onWheel={(e) => e.stopPropagation()}
          style={{ left: contextMenu.x, top: contextMenu.y }}
          className="fixed z-50 w-[264px] max-h-[372px] overflow-y-auto hub-scroll rounded-xl bg-[#141926]/95 backdrop-blur-md border border-white/15 shadow-2xl py-1.5 px-1.5 text-xs text-slate-100"
        >
          <div className="px-2.5 py-1 text-[11px] font-semibold text-slate-400 truncate border-b border-white/[0.08] mb-1">
            {contextMenu.game.name}
          </div>

          <button
            type="button"
            onClick={() => {
              const g = contextMenu.game;
              setContextMenu(null);
              void handleLaunchGame(g);
            }}
            className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg hover:bg-white/10"
          >
            <Play className="w-3.5 h-3.5 text-emerald-300" />
            <span>Abrir / Jugar</span>
          </button>

          <button
            type="button"
            onClick={() => {
              const g = contextMenu.game;
              setContextMenu(null);
              setInfoModalGame(g);
            }}
            className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg hover:bg-white/10"
          >
            <Info className="w-3.5 h-3.5 text-sky-300" />
            <span>Ver información del juego</span>
          </button>

          <button
            type="button"
            onClick={() => {
              const g = contextMenu.game;
              setContextMenu(null);
              setEmuModalState({ open: true, editing: g });
            }}
            className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg hover:bg-white/10"
          >
            <Pencil className="w-3.5 h-3.5 text-sky-300" />
            <span>Editar nombre / rutas…</span>
          </button>

          <button
            type="button"
            onClick={() => {
              const g = contextMenu.game;
              setContextMenu(null);
              setCoverModalState({ game: g, target: "front" });
            }}
            className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg hover:bg-white/10"
          >
            <ImageIcon className="w-3.5 h-3.5 text-indigo-300" />
            <span>Buscar / pegar portada…</span>
          </button>

          <button
            type="button"
            onClick={() => {
              const g = contextMenu.game;
              setContextMenu(null);
              void invoke<AppConfig>("refresh_game_launchbox_artwork", {
                gameId: g.id,
              }).then((cfg) => setConfig(cfg));
            }}
            className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg hover:bg-white/10"
          >
            <RefreshCw className="w-3.5 h-3.5 text-emerald-300" />
            <span>Actualizar portada + contraportada</span>
          </button>

          <div className="px-2 py-1 space-y-1">
            <span className="block text-[10px] text-slate-400">
              Elegir portada desde archivo:
            </span>
            <div className="grid grid-cols-2 gap-1">
              <button
                type="button"
                onClick={() => {
                  const g = contextMenu.game;
                  setContextMenu(null);
                  void invoke<AppConfig | null>("pick_and_set_game_cover", {
                    gameId: g.id,
                    targetSlot: "front",
                  }).then((cfg) => {
                    if (cfg) setConfig(cfg);
                  });
                }}
                className="flex items-center justify-center gap-1 px-2 py-1 rounded-lg bg-white/[0.06] hover:bg-white/14 border border-white/10 text-[10.5px] text-slate-100"
              >
                <FolderOpen className="w-3 h-3 text-amber-300 shrink-0" />
                <span>Vista frontal</span>
              </button>
              <button
                type="button"
                onClick={() => {
                  const g = contextMenu.game;
                  setContextMenu(null);
                  void invoke<AppConfig | null>("pick_and_set_game_cover", {
                    gameId: g.id,
                    targetSlot: "box3d",
                  }).then((cfg) => {
                    if (cfg) setConfig(cfg);
                  });
                }}
                className="flex items-center justify-center gap-1 px-2 py-1 rounded-lg bg-white/[0.06] hover:bg-white/14 border border-white/10 text-[10.5px] text-slate-100"
              >
                <FolderOpen className="w-3 h-3 text-sky-300 shrink-0" />
                <span>Box 3D</span>
              </button>
            </div>
          </div>

          {(contextMenu.game.coverPath || contextMenu.game.box3dCoverPath) && (
            <button
              type="button"
              onClick={() => {
                const g = contextMenu.game;
                setContextMenu(null);
                void invoke<AppConfig>("clear_game_cover", {
                  gameId: g.id,
                }).then((cfg) => setConfig(cfg));
              }}
              className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg hover:bg-white/10"
            >
              <AppWindow className="w-3.5 h-3.5 text-sky-300" />
              <span>Usar ícono normal (quitar portada)</span>
            </button>
          )}

          <div className="my-1 border-t border-white/[0.08]" />
          <div className="px-2 py-1 space-y-1.5">
            <span className="block text-[10px] text-slate-400">
              {contextMenu.game.categoryId === "steam"
                ? "Tienda / Etiqueta rápida:"
                : "Consola / Plataforma:"}
            </span>
            {contextMenu.game.categoryId === "steam" ? (
              <div className="flex flex-wrap gap-1">
                {STORE_BADGE_PRESETS.map((preset) => (
                  <button
                    key={preset.label}
                    type="button"
                    onClick={() =>
                      void handleApplyQuickBadge(
                        contextMenu.game.id,
                        preset.badge,
                        null
                      )
                    }
                    className={`px-1.5 py-0.5 rounded text-[9px] font-bold border transition-transform hover:scale-105 inline-flex items-center gap-1 ${
                      preset.badge
                        ? getBadgeColorClasses(preset.badge)
                        : "bg-black/80 border-white/25 text-slate-200"
                    }`}
                  >
                    {preset.badge && (
                      <BrandLogo badge={preset.badge} className="w-2.5 h-2.5 shrink-0" />
                    )}
                    <span>{preset.label}</span>
                  </button>
                ))}
              </div>
            ) : (
              <div className="space-y-1.5">
                {CONSOLE_BADGE_GROUPS.map((group) => (
                  <div key={group.title} className="space-y-1">
                    <span className="block text-[9px] font-semibold uppercase tracking-wider text-slate-400/90">
                      {group.title}
                    </span>
                    <div className="flex flex-wrap gap-1">
                      {group.items.map((preset) => (
                        <button
                          key={preset.label}
                          type="button"
                          onClick={() =>
                            void handleApplyQuickBadge(
                              contextMenu.game.id,
                              preset.badge,
                              contextMenu.game.categoryId === "ports"
                                ? preset.subBadge
                                : null
                            )
                          }
                          className={`px-1.5 py-0.5 rounded text-[9px] font-bold border transition-transform hover:scale-105 inline-flex items-center gap-1 ${
                            preset.badge
                              ? getBadgeColorClasses(preset.badge)
                              : "bg-black/80 border-white/25 text-slate-200"
                          }`}
                        >
                          {preset.badge && (
                            <BrandLogo badge={preset.badge} className="w-2.5 h-2.5 shrink-0" />
                          )}
                          <span>{preset.label}</span>
                        </button>
                      ))}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          <div className="my-1 border-t border-white/[0.08]" />

          <button
            type="button"
            onClick={() => {
              const g = contextMenu.game;
              setContextMenu(null);
              void invoke<AppConfig>("remove_game_item", { gameId: g.id }).then(
                (cfg) => setConfig(cfg)
              );
            }}
            className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-lg text-rose-300 hover:bg-rose-500/15"
          >
            <Trash2 className="w-3.5 h-3.5" />
            <span>Quitar de la lista</span>
          </button>
        </div>
      )}

      {/* Cover Selector Modal */}
      {coverModalState && (
        <CoverPickerModal
          game={coverModalState.game}
          initialTarget={coverModalState.target}
          hasSgdbKey={Boolean(config?.settings.steamgriddbApiKey?.trim())}
          onUpdated={(cfg) => setConfig(cfg)}
          onClose={() => setCoverModalState(null)}
        />
      )}

      {/* Game Info Modal (LaunchBox Metadata + Front/Back preview) */}
      {infoModalGame && (
        <GameInfoModal
          game={
            config?.games.find((g) => g.id === infoModalGame.id) ??
            infoModalGame
          }
          badgeColorClass={getBadgeColorClasses(infoModalGame.badge ?? "")}
          onUpdated={(cfg, updatedGame) => {
            setConfig(cfg);
            setInfoModalGame(updatedGame);
          }}
          onLaunch={(g) => void handleLaunchGame(g)}
          onClose={() => setInfoModalGame(null)}
        />
      )}

      {/* Add / Edit Emulator or Port Modal */}
      {emuModalState.open && (
        <EmulatorGameModal
          initialCategoryId={activeTabId}
          editingGame={emuModalState.editing}
          onSaved={(cfg) => setConfig(cfg)}
          onClose={() => setEmuModalState({ open: false, editing: null })}
        />
      )}

      {/* Full Settings Modal (Cápsula, Hub de Juegos, Cápsulas y Taskbar, Sistema y Tiendas) */}
      {quickSettingsOpen && config && (
        <SettingsModal
          config={config}
          syncingStores={syncingSteam}
          onSyncStores={handleResyncSteam}
          onPreviewSettings={(nextDraft) => setPreviewSettings(nextDraft)}
          onConfigUpdated={(cfg) => setConfig(cfg)}
          onClose={() => {
            setQuickSettingsOpen(false);
            setPreviewSettings(null);
          }}
        />
      )}
    </div>
  );
};
