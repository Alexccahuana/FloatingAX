import React, { useEffect, useMemo, useRef, useState } from "react";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { AppWindow, Plus, Search, X } from "lucide-react";
import { StartMenuEntry } from "../types";

interface StartMenuModalProps {
  onSelect: (targetPath: string) => void;
  onClose: () => void;
}

const StartMenuRow: React.FC<{
  entry: StartMenuEntry;
  iconCache: Record<string, string>;
  onIconLoaded: (target: string, iconPath: string) => void;
  onPick: () => void;
}> = ({ entry, iconCache, onIconLoaded, onPick }) => {
  const cached = iconCache[entry.target] ?? entry.iconPath ?? null;

  useEffect(() => {
    if (cached) return;
    let cancelled = false;
    void invoke<string | null>("ensure_icon", { target: entry.target }).then(
      (res) => {
        if (!cancelled && res) {
          onIconLoaded(entry.target, res);
        }
      }
    );
    return () => {
      cancelled = true;
    };
  }, [cached, entry.target, onIconLoaded]);

  return (
    <button
      type="button"
      onClick={onPick}
      className="w-full flex items-center gap-2.5 px-2.5 py-1.5 rounded-lg text-left hover:bg-white/[0.09] active:bg-white/[0.14] transition-colors group"
    >
      <div className="w-7 h-7 rounded-md bg-white/[0.05] border border-white/10 flex items-center justify-center shrink-0 overflow-hidden">
        {cached ? (
          <img
            src={convertFileSrc(cached)}
            alt={entry.name}
            draggable={false}
            className="w-5 h-5 object-contain"
          />
        ) : (
          <AppWindow className="w-4 h-4 text-slate-400" />
        )}
      </div>
      <span className="text-xs font-medium text-slate-100 truncate flex-1">
        {entry.name}
      </span>
      <Plus className="w-3.5 h-3.5 text-slate-400 opacity-0 group-hover:opacity-100 transition-opacity shrink-0" />
    </button>
  );
};

export const StartMenuModal: React.FC<StartMenuModalProps> = ({
  onSelect,
  onClose,
}) => {
  const [entries, setEntries] = useState<StartMenuEntry[]>([]);
  const [loading, setLoading] = useState(true);
  const [query, setQuery] = useState("");
  const [iconCache, setIconCache] = useState<Record<string, string>>({});
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    inputRef.current?.focus();
    let cancelled = false;
    void invoke<StartMenuEntry[]>("scan_start_menu")
      .then((list) => {
        if (!cancelled) {
          setEntries(list ?? []);
          setLoading(false);
        }
      })
      .catch(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return entries.slice(0, 36);
    return entries
      .filter((e) => e.name.toLowerCase().includes(q))
      .slice(0, 40);
  }, [entries, query]);

  const handleIconLoaded = (target: string, iconPath: string) => {
    setIconCache((prev) =>
      prev[target] === iconPath ? prev : { ...prev, [target]: iconPath }
    );
  };

  return (
    <div
      onClick={(e) => e.stopPropagation()}
      className="mb-2 w-[404px] h-[306px] rounded-2xl bg-[rgba(18,22,33,0.95)] border border-white/15 shadow-2xl flex flex-col overflow-hidden"
    >
      <div className="flex items-center justify-between px-3.5 py-2.5 border-b border-white/10">
        <span className="text-xs font-semibold text-white/90 tracking-wide">
          Agregar desde Menú Inicio
        </span>
        <button
          type="button"
          onClick={onClose}
          className="p-1 rounded-md text-slate-400 hover:text-white hover:bg-white/10 transition-colors"
        >
          <X className="w-3.5 h-3.5" />
        </button>
      </div>

      <div className="px-3 py-2 border-b border-white/[0.07]">
        <div className="flex items-center gap-2 px-2.5 py-1.5 rounded-lg bg-white/[0.06] border border-white/10 focus-within:border-sky-400/50">
          <Search className="w-3.5 h-3.5 text-slate-400 shrink-0" />
          <input
            ref={inputRef}
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                e.stopPropagation();
                onClose();
              } else if (e.key === "Enter" && filtered.length > 0) {
                e.preventDefault();
                onSelect(filtered[0].target);
              }
            }}
            placeholder="Buscar Word, Excel, Chrome, PDF..."
            className="w-full bg-transparent text-xs text-white placeholder-slate-400 outline-none"
          />
        </div>
      </div>

      <div className="flex-1 overflow-y-auto px-2 py-1.5 space-y-0.5">
        {loading ? (
          <div className="h-full flex items-center justify-center text-xs text-slate-400">
            Escaneando accesos directos...
          </div>
        ) : filtered.length === 0 ? (
          <div className="h-full flex items-center justify-center text-xs text-slate-400">
            No se encontraron aplicaciones con ese nombre.
          </div>
        ) : (
          filtered.map((entry) => (
            <StartMenuRow
              key={entry.target}
              entry={entry}
              iconCache={iconCache}
              onIconLoaded={handleIconLoaded}
              onPick={() => onSelect(entry.target)}
            />
          ))
        )}
      </div>
    </div>
  );
};
