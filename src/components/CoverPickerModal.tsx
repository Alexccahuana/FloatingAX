import React, { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  AppWindow,
  Box,
  ClipboardPaste,
  FolderOpen,
  Image as ImageIcon,
  Link2,
  Loader2,
  Search,
  X,
} from "lucide-react";
import { AppConfig, CoverCandidate, GameEntry } from "../types";

interface CoverPickerModalProps {
  game: GameEntry;
  hasSgdbKey: boolean;
  initialTarget?: "front" | "box3d";
  onUpdated: (cfg: AppConfig) => void;
  onClose: () => void;
}

export const CoverPickerModal: React.FC<CoverPickerModalProps> = ({
  game,
  hasSgdbKey,
  initialTarget = "front",
  onUpdated,
  onClose,
}) => {
  const [targetSlot, setTargetSlot] = useState<"front" | "box3d">(initialTarget);
  const [query, setQuery] = useState(game.name);
  const [urlInput, setUrlInput] = useState("");
  const [candidates, setCandidates] = useState<CoverCandidate[]>([]);
  const [searching, setSearching] = useState(false);
  const [applyingId, setApplyingId] = useState<string | null>(null);
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [brokenIds, setBrokenIds] = useState<Record<string, true>>({});

  const runSearch = useCallback(
    async (q: string, slot: "front" | "box3d") => {
      const trimmed = q.trim();
      if (!trimmed) return;
      setSearching(true);
      setStatusMsg(null);
      setBrokenIds({});
      try {
        const list =
          slot === "box3d"
            ? await invoke<CoverCandidate[]>("search_game_box3d_covers", {
                query: trimmed,
                preferredSlug:
                  trimmed.toLowerCase() === game.name.trim().toLowerCase()
                    ? (game.launchboxSlug ?? null)
                    : null,
              })
            : await invoke<CoverCandidate[]>("search_game_covers", {
                query: trimmed,
              });
        setCandidates(list ?? []);
      } catch (err) {
        setStatusMsg(String(err));
      } finally {
        setSearching(false);
      }
    },
    [game.launchboxSlug, game.name]
  );

  useEffect(() => {
    void runSearch(query, targetSlot);
    // Re-search when switching between Vista frontal and Box 3D
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [targetSlot, runSearch]);

  // Listen to Ctrl+V for direct image or URL paste while modal is open
  useEffect(() => {
    const onPaste = async (e: ClipboardEvent) => {
      const items = e.clipboardData?.items;
      if (!items) return;

      for (const item of Array.from(items)) {
        if (item.type.startsWith("image/")) {
          e.preventDefault();
          const file = item.getAsFile();
          if (!file) continue;
          setApplyingId("clipboard");
          setStatusMsg("Optimizando imagen pegada...");
          try {
            const buf = await file.arrayBuffer();
            const bytes = Array.from(new Uint8Array(buf));
            const cfg = await invoke<AppConfig>("set_game_cover_from_bytes", {
              gameId: game.id,
              bytes,
              targetSlot,
            });
            onUpdated(cfg);
            onClose();
          } catch (err) {
            setStatusMsg(String(err));
          } finally {
            setApplyingId(null);
          }
          return;
        }
      }

      const text = e.clipboardData?.getData("text/plain")?.trim();
      if (text && (text.startsWith("http://") || text.startsWith("https://"))) {
        e.preventDefault();
        setApplyingId("clipboard");
        setStatusMsg("Descargando portada desde URL pegada...");
        try {
          const cfg = await invoke<AppConfig>("set_game_cover_from_url", {
            gameId: game.id,
            url: text,
            targetSlot,
          });
          onUpdated(cfg);
          onClose();
        } catch (err) {
          setStatusMsg(String(err));
        } finally {
          setApplyingId(null);
        }
      }
    };

    window.addEventListener("paste", onPaste);
    return () => window.removeEventListener("paste", onPaste);
  }, [game.id, onClose, onUpdated, targetSlot]);

  const handleSelectCandidate = async (cand: CoverCandidate) => {
    setApplyingId(cand.id);
    setStatusMsg(null);
    try {
      let cfg = await invoke<AppConfig>("set_game_cover_from_url", {
        gameId: game.id,
        url: cand.fullUrl,
        detailsSlug: cand.detailsSlug ?? null,
        targetSlot,
      });
      if (
        cand.detectedConsole &&
        game.categoryId === "ports" &&
        (!game.badge || game.badge === "PORT")
      ) {
        cfg = await invoke<AppConfig>("set_game_badges", {
          gameId: game.id,
          badge: cand.detectedConsole,
          subBadge: "PORT",
        });
      }
      onUpdated(cfg);
      onClose();
    } catch (err) {
      setStatusMsg(String(err));
      setApplyingId(null);
    }
  };

  const handlePickLocalFile = async () => {
    try {
      const cfg = await invoke<AppConfig | null>("pick_and_set_game_cover", {
        gameId: game.id,
        targetSlot,
      });
      if (cfg) {
        onUpdated(cfg);
        onClose();
      }
    } catch (err) {
      setStatusMsg(String(err));
    }
  };

  const handleApplyUrl = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = urlInput.trim();
    if (!trimmed) return;
    setApplyingId("url-input");
    setStatusMsg("Descargando portada desde el link...");
    try {
      const cfg = await invoke<AppConfig>("set_game_cover_from_url", {
        gameId: game.id,
        url: trimmed,
        targetSlot,
      });
      onUpdated(cfg);
      onClose();
    } catch (err) {
      setStatusMsg(String(err));
      setApplyingId(null);
    }
  };

  const handleUseNormalIcon = async () => {
    setApplyingId("clear");
    try {
      const cfg = await invoke<AppConfig>("clear_game_cover", {
        gameId: game.id,
      });
      onUpdated(cfg);
      onClose();
    } catch (err) {
      setStatusMsg(String(err));
      setApplyingId(null);
    }
  };

  return (
    <div
      onClick={onClose}
      className="absolute inset-0 z-50 bg-slate-950/75 backdrop-blur-sm flex items-center justify-center p-5"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="w-[580px] max-h-[430px] rounded-2xl bg-[#131824] border border-white/15 shadow-2xl flex flex-col overflow-hidden"
      >
        <div className="flex items-center justify-between px-4 py-3 border-b border-white/10">
          <div className="flex items-center gap-2 min-w-0">
            {targetSlot === "box3d" ? (
              <Box className="w-4 h-4 text-sky-400 shrink-0" />
            ) : (
              <ImageIcon className="w-4 h-4 text-indigo-400 shrink-0" />
            )}
            <span className="text-xs font-semibold text-white truncate">
              {targetSlot === "box3d" ? "Portada Box 3D" : "Portada vista frontal"} ·{" "}
              {game.name}
            </span>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="p-1 rounded-lg text-slate-400 hover:text-white hover:bg-white/10"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        {/* Mode Selector: Front Cover vs Physical Box 3D PNG */}
        <div className="px-4 pt-2.5 flex items-center gap-2">
          <button
            type="button"
            onClick={() => setTargetSlot("front")}
            className={`flex-1 flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-lg border text-xs font-medium transition-colors ${
              targetSlot === "front"
                ? "bg-indigo-500/25 border-indigo-400/70 text-white"
                : "bg-white/[0.04] border-white/10 text-slate-300 hover:bg-white/[0.08]"
            }`}
          >
            <ImageIcon className="w-3.5 h-3.5 text-indigo-300" />
            <span>Portada vista frontal</span>
          </button>
          <button
            type="button"
            onClick={() => setTargetSlot("box3d")}
            className={`flex-1 flex items-center justify-center gap-1.5 px-3 py-1.5 rounded-lg border text-xs font-medium transition-colors ${
              targetSlot === "box3d"
                ? "bg-sky-500/25 border-sky-400/70 text-white"
                : "bg-white/[0.04] border-white/10 text-slate-300 hover:bg-white/[0.08]"
            }`}
          >
            <Box className="w-3.5 h-3.5 text-sky-300" />
            <span>Portada Box 3D</span>
          </button>
        </div>

        <div className="px-4 py-2.5 border-b border-white/[0.08] space-y-2">
          <div className="flex items-center gap-2">
            <form
              onSubmit={(e) => {
                e.preventDefault();
                void runSearch(query, targetSlot);
              }}
              className="flex-1 flex items-center gap-2 px-3 py-1.5 rounded-lg bg-white/[0.06] border border-white/10 focus-within:border-indigo-400/60"
            >
              <Search className="w-3.5 h-3.5 text-slate-400 shrink-0" />
              <input
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Buscar portada en LaunchBox GamesDB (PS4, Switch, PC, SteamGridDB)..."
                className="w-full bg-transparent text-xs text-white placeholder-slate-400 outline-none"
              />
            </form>

            <button
              type="button"
              onClick={() => void handlePickLocalFile()}
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/[0.07] hover:bg-white/[0.12] border border-white/10 text-xs text-slate-200 shrink-0"
            >
              <FolderOpen className="w-3.5 h-3.5 text-amber-300" />
              <span>Archivo…</span>
            </button>

            <button
              type="button"
              onClick={() => void handleUseNormalIcon()}
              disabled={applyingId !== null}
              title="Quitar carátula y mostrar el ícono normal de la app"
              className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/[0.07] hover:bg-white/[0.12] border border-white/10 text-xs text-slate-200 shrink-0"
            >
              <AppWindow className="w-3.5 h-3.5 text-sky-300" />
              <span>Usar ícono</span>
            </button>
          </div>

          <form onSubmit={(e) => void handleApplyUrl(e)} className="flex items-center gap-2">
            <div className="flex-1 flex items-center gap-2 px-3 py-1.5 rounded-lg bg-white/[0.04] border border-white/10 focus-within:border-indigo-400/60">
              <Link2 className="w-3.5 h-3.5 text-indigo-300 shrink-0" />
              <input
                type="text"
                value={urlInput}
                onChange={(e) => setUrlInput(e.target.value)}
                placeholder="Pegar link directo de imagen (https://... .jpg / .png)"
                className="w-full bg-transparent text-xs text-white placeholder-slate-500 outline-none"
              />
            </div>
            <button
              type="submit"
              disabled={!urlInput.trim() || applyingId !== null}
              className="px-3 py-1.5 rounded-lg bg-indigo-500/80 hover:bg-indigo-500 disabled:opacity-40 text-xs font-medium text-white shrink-0"
            >
              Usar link
            </button>
          </form>
        </div>

        {statusMsg && (
          <div className="px-4 py-1.5 bg-indigo-500/15 border-b border-indigo-400/20 text-[11px] text-indigo-200">
            {statusMsg}
          </div>
        )}

        <div className="flex-1 overflow-y-auto hub-scroll p-4">
          {searching ? (
            <div className="h-44 flex items-center justify-center gap-2 text-xs text-slate-400">
              <Loader2 className="w-4 h-4 animate-spin text-indigo-400" />
              <span>Buscando portadas verticales...</span>
            </div>
          ) : candidates.length === 0 ? (
            <div className="h-44 flex flex-col items-center justify-center gap-1.5 text-center text-xs text-slate-400">
              <span>No se encontraron portadas para &ldquo;{query}&rdquo;.</span>
              {!hasSgdbKey && (
                <span className="text-[11px] text-slate-500">
                  Para juegos exclusivos de consola (Zelda, Pokémon, PS2), puedes añadir tu API Key gratuita de SteamGridDB en Ajustes o pegar una imagen con Ctrl+V.
                </span>
              )}
            </div>
          ) : (
            <div className="grid grid-cols-4 gap-3">
              {candidates
                .filter((cand) => !brokenIds[cand.id])
                .map((cand) => (
                <button
                  key={cand.id}
                  type="button"
                  disabled={applyingId !== null}
                  onClick={() => void handleSelectCandidate(cand)}
                  className="group relative aspect-[2/3] rounded-xl overflow-hidden bg-slate-900/90 border border-white/10 hover:border-indigo-400/80 transition-all"
                >
                  <img
                    src={cand.thumbUrl}
                    alt={cand.title}
                    loading="lazy"
                    onError={() =>
                      setBrokenIds((prev) => ({ ...prev, [cand.id]: true }))
                    }
                    className={`w-full h-full transition-transform duration-200 group-hover:scale-105 ${
                      targetSlot === "box3d" ? "object-contain p-1.5" : "object-cover"
                    }`}
                  />
                  <span className="absolute top-1.5 right-1.5 px-1.5 py-0.5 rounded bg-black/80 text-[9px] font-semibold text-white/95">
                    {cand.detectedConsole ? `${cand.source} · ${cand.detectedConsole}` : cand.source}
                  </span>
                  <div className="absolute inset-x-0 bottom-0 bg-gradient-to-t from-black/85 via-black/45 to-transparent px-1.5 pt-4 pb-1">
                    <span className="block text-[9.5px] leading-tight text-white/95 font-medium line-clamp-2">
                      {cand.title}
                    </span>
                  </div>
                  {applyingId === cand.id && (
                    <div className="absolute inset-0 bg-slate-950/70 flex items-center justify-center">
                      <Loader2 className="w-5 h-5 animate-spin text-indigo-300" />
                    </div>
                  )}
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="px-4 py-2 border-t border-white/[0.08] flex items-center justify-between text-[11px] text-slate-400">
          <span className="flex items-center gap-1.5">
            <ClipboardPaste className="w-3.5 h-3.5 text-indigo-300" />
            <span>Presiona Ctrl+V aquí para pegar una imagen o URL del portapapeles</span>
          </span>
          <span>
            {targetSlot === "box3d"
              ? "Máx. 420px PNG transparente (Box 3D)"
              : "Máx. 400px JPEG caché"}
          </span>
        </div>
      </div>
    </div>
  );
};
