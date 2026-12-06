import React, { useState } from "react";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import {
  Calendar,
  Check,
  Gamepad2,
  Loader2,
  Pencil,
  Play,
  RefreshCw,
  RotateCw,
  Shield,
  Star,
  Tag,
  Users,
  X,
} from "lucide-react";
import { AppConfig, GameEntry, GameMetadata } from "../types";
import { BrandLogo } from "./BrandIcons";

interface GameInfoModalProps {
  game: GameEntry;
  badgeColorClass: string;
  onUpdated: (cfg: AppConfig, updatedGame: GameEntry) => void;
  onLaunch: (game: GameEntry) => void;
  onClose: () => void;
}

export const GameInfoModal: React.FC<GameInfoModalProps> = ({
  game,
  badgeColorClass,
  onUpdated,
  onLaunch,
  onClose,
}) => {
  const [refreshing, setRefreshing] = useState(false);
  const [saving, setSaving] = useState(false);
  const [editing, setEditing] = useState(false);
  const [showBack, setShowBack] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const [draftName, setDraftName] = useState(game.name);
  const [draftReleaseDate, setDraftReleaseDate] = useState(
    game.metadata?.releaseDate ?? ""
  );
  const [draftRating, setDraftRating] = useState(
    typeof game.metadata?.rating === "number" ? String(game.metadata.rating) : ""
  );
  const [draftGenres, setDraftGenres] = useState(
    (game.metadata?.genres ?? []).join(", ")
  );
  const [draftDevelopers, setDraftDevelopers] = useState(
    (game.metadata?.developers ?? []).join(", ")
  );
  const [draftPublishers, setDraftPublishers] = useState(
    (game.metadata?.publishers ?? []).join(", ")
  );
  const [draftOverview, setDraftOverview] = useState(
    game.metadata?.overview ?? ""
  );

  const meta = game.metadata;
  const topBadge = game.badge?.trim() ?? "";

  const startEditing = () => {
    setDraftName(game.name);
    setDraftReleaseDate(meta?.releaseDate ?? "");
    setDraftRating(typeof meta?.rating === "number" ? String(meta.rating) : "");
    setDraftGenres((meta?.genres ?? []).join(", "));
    setDraftDevelopers((meta?.developers ?? []).join(", "));
    setDraftPublishers((meta?.publishers ?? []).join(", "));
    setDraftOverview(meta?.overview ?? "");
    setErrorMsg(null);
    setEditing(true);
  };

  const splitList = (raw: string) =>
    raw
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);

  const handleSaveEdit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    setErrorMsg(null);
    const parsedRating = Number.parseFloat(draftRating.replace(",", "."));
    const nextMeta: GameMetadata = {
      overview: draftOverview.trim() || null,
      releaseDate: draftReleaseDate.trim() || null,
      developers: splitList(draftDevelopers),
      publishers: splitList(draftPublishers),
      genres: splitList(draftGenres),
      platform: meta?.platform ?? (topBadge || null),
      rating:
        Number.isFinite(parsedRating) && parsedRating > 0
          ? Math.min(5, Math.max(0, Math.round(parsedRating * 10) / 10))
          : null,
      esrb: meta?.esrb ?? null,
      maxPlayers: meta?.maxPlayers ?? null,
      translatedEs: true,
    };
    try {
      const cfg = await invoke<AppConfig>("update_game_info", {
        gameId: game.id,
        name: draftName.trim() || game.name,
        metadata: nextMeta,
      });
      const updatedGame = cfg.games.find((g) => g.id === game.id) ?? game;
      onUpdated(cfg, updatedGame);
      setEditing(false);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleFetchFromLaunchBox = async () => {
    setRefreshing(true);
    setErrorMsg(null);
    try {
      const cfg = await invoke<AppConfig>("refresh_game_launchbox_artwork", {
        gameId: game.id,
      });
      const updatedGame = cfg.games.find((g) => g.id === game.id) ?? game;
      onUpdated(cfg, updatedGame);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setRefreshing(false);
    }
  };

  const activeImg =
    showBack && game.backCoverPath ? game.backCoverPath : game.coverPath;

  return (
    <div
      onClick={onClose}
      className="absolute inset-0 z-50 bg-slate-950/55 backdrop-blur-sm flex items-center justify-center p-5"
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="w-[620px] max-h-[452px] rounded-2xl bg-[#121723]/96 border border-white/15 shadow-2xl flex flex-col overflow-hidden text-xs text-slate-200"
      >
        {/* Header */}
        <div className="flex items-center justify-between px-4 py-2.5 border-b border-white/10 shrink-0">
          <div className="flex items-center gap-2 min-w-0">
            <Gamepad2 className="w-4 h-4 text-indigo-400 shrink-0" />
            <span className="font-semibold text-white truncate">
              Información · {game.name}
            </span>
          </div>
          <div className="flex items-center gap-1.5">
            {!editing && (
              <button
                type="button"
                onClick={startEditing}
                className="flex items-center gap-1 px-2.5 py-1 rounded-lg bg-white/[0.07] hover:bg-white/15 border border-white/10 text-[11px] text-sky-200 font-medium"
                title="Editar nombre e información del juego"
              >
                <Pencil className="w-3 h-3" />
                <span>Editar</span>
              </button>
            )}
            <button
              type="button"
              onClick={onClose}
              className="p-1 rounded-lg text-slate-400 hover:text-white hover:bg-white/10"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        </div>

        {/* Hero Banner Strip (when game has a LaunchBox Banner) */}
        {game.bannerPath && (
          <div className="relative w-full h-[108px] shrink-0 overflow-hidden bg-slate-950/90 border-b border-white/10">
            <img
              src={convertFileSrc(game.bannerPath)}
              alt={`${game.name} banner`}
              draggable={false}
              className="w-full h-full object-cover object-center"
            />
            <div className="pointer-events-none absolute inset-x-0 bottom-0 h-8 bg-gradient-to-t from-[#121723] to-transparent" />
          </div>
        )}

        {/* Body */}
        <div className="flex-1 overflow-y-auto hub-scroll p-4 flex gap-4">
          {/* Left column: Cover / Back Toggle */}
          <div className="w-[144px] shrink-0 flex flex-col items-center gap-2">
            <div className="relative w-[144px] h-[206px] rounded-xl overflow-hidden bg-slate-900 border border-white/15 shadow-xl flex items-center justify-center">
              {activeImg ? (
                <img
                  src={convertFileSrc(activeImg)}
                  alt={game.name}
                  className="w-full h-full object-cover"
                />
              ) : game.iconPath ? (
                <img
                  src={convertFileSrc(game.iconPath)}
                  alt={game.name}
                  className="w-16 h-16 object-contain"
                />
              ) : (
                <Gamepad2 className="w-10 h-10 text-slate-500" />
              )}
              {topBadge && (
                <span
                  className={`absolute top-1.5 right-1.5 px-1.5 py-0.5 rounded-[5px] border text-[9px] font-extrabold uppercase flex items-center gap-1 ${badgeColorClass}`}
                >
                  <BrandLogo badge={topBadge} className="w-2.5 h-2.5 shrink-0" />
                  <span>{topBadge}</span>
                </span>
              )}
            </div>

            {game.backCoverPath && (
              <button
                type="button"
                onClick={() => setShowBack((v) => !v)}
                className="w-full flex items-center justify-center gap-1.5 px-2.5 py-1 rounded-lg bg-white/[0.06] hover:bg-white/12 border border-white/10 text-[11px] text-slate-200"
              >
                <RotateCw className="w-3 h-3 text-indigo-300" />
                <span>{showBack ? "Ver portada" : "Ver contraportada"}</span>
              </button>
            )}
          </div>

          {/* Right column: Edit Form OR LaunchBox Metadata */}
          <div className="flex-1 min-w-0 space-y-3">
            {editing ? (
              <form onSubmit={(e) => void handleSaveEdit(e)} className="space-y-2.5">
                <div>
                  <label className="block text-[10px] uppercase text-slate-400 mb-1">
                    Nombre del juego
                  </label>
                  <input
                    type="text"
                    value={draftName}
                    onChange={(e) => setDraftName(e.target.value)}
                    className="w-full rounded-lg bg-white/[0.06] border border-white/15 px-2.5 py-1.5 text-xs text-white outline-none focus:border-indigo-400"
                    required
                  />
                </div>

                <div className="grid grid-cols-2 gap-2">
                  <div>
                    <label className="block text-[10px] uppercase text-slate-400 mb-1">
                      Fecha de lanzamiento
                    </label>
                    <input
                      type="text"
                      value={draftReleaseDate}
                      onChange={(e) => setDraftReleaseDate(e.target.value)}
                      placeholder="2021-02-12"
                      className="w-full rounded-lg bg-white/[0.06] border border-white/15 px-2.5 py-1.5 text-xs text-white outline-none focus:border-indigo-400"
                    />
                  </div>
                  <div>
                    <label className="block text-[10px] uppercase text-slate-400 mb-1">
                      Calificación (0 - 5)
                    </label>
                    <input
                      type="number"
                      step="0.1"
                      min="0"
                      max="5"
                      value={draftRating}
                      onChange={(e) => setDraftRating(e.target.value)}
                      placeholder="4.7"
                      className="w-full rounded-lg bg-white/[0.06] border border-white/15 px-2.5 py-1.5 text-xs text-white outline-none focus:border-indigo-400"
                    />
                  </div>
                </div>

                <div>
                  <label className="block text-[10px] uppercase text-slate-400 mb-1">
                    Géneros (separados por coma)
                  </label>
                  <input
                    type="text"
                    value={draftGenres}
                    onChange={(e) => setDraftGenres(e.target.value)}
                    placeholder="Plataformas, Aventura"
                    className="w-full rounded-lg bg-white/[0.06] border border-white/15 px-2.5 py-1.5 text-xs text-white outline-none focus:border-indigo-400"
                  />
                </div>

                <div className="grid grid-cols-2 gap-2">
                  <div>
                    <label className="block text-[10px] uppercase text-slate-400 mb-1">
                      Desarrollador
                    </label>
                    <input
                      type="text"
                      value={draftDevelopers}
                      onChange={(e) => setDraftDevelopers(e.target.value)}
                      className="w-full rounded-lg bg-white/[0.06] border border-white/15 px-2.5 py-1.5 text-xs text-white outline-none focus:border-indigo-400"
                    />
                  </div>
                  <div>
                    <label className="block text-[10px] uppercase text-slate-400 mb-1">
                      Distribuidora
                    </label>
                    <input
                      type="text"
                      value={draftPublishers}
                      onChange={(e) => setDraftPublishers(e.target.value)}
                      className="w-full rounded-lg bg-white/[0.06] border border-white/15 px-2.5 py-1.5 text-xs text-white outline-none focus:border-indigo-400"
                    />
                  </div>
                </div>

                <div>
                  <label className="block text-[10px] uppercase text-slate-400 mb-1">
                    Sinopsis
                  </label>
                  <textarea
                    rows={4}
                    value={draftOverview}
                    onChange={(e) => setDraftOverview(e.target.value)}
                    className="w-full rounded-lg bg-white/[0.06] border border-white/15 px-2.5 py-1.5 text-xs text-white outline-none focus:border-indigo-400 resize-none hub-scroll"
                  />
                </div>

                <div className="flex items-center justify-end gap-2 pt-1">
                  <button
                    type="button"
                    onClick={() => setEditing(false)}
                    className="px-3 py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/12 text-slate-300"
                  >
                    Cancelar
                  </button>
                  <button
                    type="submit"
                    disabled={saving}
                    className="flex items-center gap-1.5 px-3.5 py-1.5 rounded-lg bg-indigo-500/85 hover:bg-indigo-500 text-white font-semibold"
                  >
                    <Check className="w-3.5 h-3.5" />
                    <span>{saving ? "Guardando…" : "Guardar cambios"}</span>
                  </button>
                </div>
              </form>
            ) : (
              <>
            <div>
              <h3 className="text-base font-bold text-white leading-tight">
                {game.name}
              </h3>
              <div className="flex flex-wrap items-center gap-2 mt-1.5 text-[11px] text-slate-300">
                {(meta?.platform || topBadge) && (
                  <span className="inline-flex items-center gap-1 px-2 py-0.5 rounded-full bg-white/[0.07] border border-white/10">
                    {topBadge && (
                      <BrandLogo badge={topBadge} className="w-3 h-3 shrink-0" />
                    )}
                    <span>{meta?.platform || topBadge}</span>
                  </span>
                )}
                {meta?.releaseDate && (
                  <span className="inline-flex items-center gap-1 text-slate-300">
                    <Calendar className="w-3 h-3 text-sky-300" />
                    <span>{meta.releaseDate}</span>
                  </span>
                )}
                {typeof meta?.rating === "number" && (
                  <span className="inline-flex items-center gap-1 text-amber-300 font-semibold">
                    <Star className="w-3 h-3 fill-amber-300" />
                    <span>{meta.rating.toFixed(1)} / 5</span>
                  </span>
                )}
                {meta?.esrb && (
                  <span className="inline-flex items-center gap-1 text-emerald-300/90">
                    <Shield className="w-3 h-3" />
                    <span>{meta.esrb}</span>
                  </span>
                )}
                {typeof meta?.maxPlayers === "number" && (
                  <span className="inline-flex items-center gap-1 text-slate-300">
                    <Users className="w-3 h-3 text-indigo-300" />
                    <span>{meta.maxPlayers} jug.</span>
                  </span>
                )}
              </div>
            </div>

            {meta ? (
              <>
                {meta.genres.length > 0 && (
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Tag className="w-3 h-3 text-indigo-300 shrink-0" />
                    {meta.genres.map((genre) => (
                      <span
                        key={genre}
                        className="px-2 py-0.5 rounded-md bg-indigo-500/20 border border-indigo-400/35 text-[10.5px] text-indigo-200"
                      >
                        {genre}
                      </span>
                    ))}
                  </div>
                )}

                {(meta.developers.length > 0 || meta.publishers.length > 0) && (
                  <div className="grid grid-cols-2 gap-2 p-2.5 rounded-xl bg-white/[0.04] border border-white/10 text-[11px]">
                    {meta.developers.length > 0 && (
                      <div>
                        <span className="block text-[10px] uppercase text-slate-400">
                          Desarrollador
                        </span>
                        <span className="text-white font-medium">
                          {meta.developers.join(", ")}
                        </span>
                      </div>
                    )}
                    {meta.publishers.length > 0 && (
                      <div>
                        <span className="block text-[10px] uppercase text-slate-400">
                          Distribuidora
                        </span>
                        <span className="text-white font-medium">
                          {meta.publishers.join(", ")}
                        </span>
                      </div>
                    )}
                  </div>
                )}

                {meta.overview ? (
                  <div className="text-[11.5px] leading-relaxed text-slate-300 whitespace-pre-line">
                    {meta.overview}
                  </div>
                ) : (
                  <div className="text-[11px] italic text-slate-400">
                    Sin sinopsis registrada en LaunchBox para este título.
                  </div>
                )}
              </>
            ) : (
              <div className="p-4 rounded-xl bg-white/[0.04] border border-white/10 text-center space-y-2.5">
                <p className="text-xs text-slate-300">
                  Este juego aún no tiene información descargada desde LaunchBox GamesDB.
                </p>
                <button
                  type="button"
                  disabled={refreshing}
                  onClick={() => void handleFetchFromLaunchBox()}
                  className="inline-flex items-center gap-1.5 px-3.5 py-1.5 rounded-full bg-indigo-500/80 hover:bg-indigo-500 text-white font-medium"
                >
                  {refreshing ? (
                    <Loader2 className="w-3.5 h-3.5 animate-spin" />
                  ) : (
                    <RefreshCw className="w-3.5 h-3.5" />
                  )}
                  <span>
                    {refreshing
                      ? "Descargando info..."
                      : "Buscar info en LaunchBox"}
                  </span>
                </button>
              </div>
            )}
              </>
            )}

            {errorMsg && (
              <div className="text-[11px] text-rose-300 bg-rose-500/15 border border-rose-400/25 rounded-lg px-2.5 py-1">
                {errorMsg}
              </div>
            )}
          </div>
        </div>

        {/* Footer Actions */}
        <div className="px-4 py-2.5 border-t border-white/10 bg-black/25 flex items-center justify-between shrink-0">
          <button
            type="button"
            disabled={refreshing}
            onClick={() => void handleFetchFromLaunchBox()}
            className="flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/12 border border-white/10 text-[11px] text-slate-200"
          >
            <RefreshCw
              className={`w-3.5 h-3.5 text-indigo-300 ${
                refreshing ? "animate-spin" : ""
              }`}
            />
            <span>Actualizar desde LaunchBox</span>
          </button>

          <button
            type="button"
            onClick={() => {
              onLaunch(game);
              onClose();
            }}
            className="flex items-center gap-1.5 px-4 py-1.5 rounded-lg bg-emerald-500/85 hover:bg-emerald-500 text-xs font-semibold text-white"
          >
            <Play className="w-3.5 h-3.5 fill-current" />
            <span>Jugar ahora</span>
          </button>
        </div>
      </div>
    </div>
  );
};
