import React, { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Cpu, FolderOpen, X } from "lucide-react";
import { AppConfig, GameEntry, SaveGameEntryInput } from "../types";

interface EmulatorPreset {
  id: string;
  label: string;
  badge: string;
  argsTemplate: string;
}

const EMULATOR_PRESETS: EmulatorPreset[] = [
  { id: "pcsx2", label: "PCSX2 (PlayStation 2)", badge: "PS2", argsTemplate: "-batch -- {rom}" },
  { id: "dolphin", label: "Dolphin (GameCube / Wii)", badge: "GCN", argsTemplate: "-b -e {rom}" },
  { id: "ppsspp", label: "PPSSPP (PSP)", badge: "PSP", argsTemplate: "{rom}" },
  { id: "retroarch", label: "RetroArch (Multi-core)", badge: "MULTI", argsTemplate: "-L \"core.dll\" {rom}" },
  { id: "switch", label: "Ryujinx / Switch", badge: "NSW", argsTemplate: "{rom}" },
  { id: "mgba", label: "mGBA (Game Boy Advance)", badge: "GBA", argsTemplate: "-f {rom}" },
  { id: "direct", label: "Ejecutable / Emulador directo (sin ROM)", badge: "PORT", argsTemplate: "" },
];

function inferTitleFromPath(p: string): string {
  const file = p.replace(/\\/g, "/").split("/").pop() ?? "";
  const stem = file.replace(/\.[^/.]+$/, "");
  return stem
    .replace(/\[[^\]]*\]/g, "")
    .replace(/\([^)]*\)/g, "")
    .replace(/[._]+/g, " ")
    .trim();
}

interface EmulatorGameModalProps {
  initialCategoryId: string;
  editingGame?: GameEntry | null;
  onSaved: (cfg: AppConfig) => void;
  onClose: () => void;
}

export const EmulatorGameModal: React.FC<EmulatorGameModalProps> = ({
  initialCategoryId,
  editingGame,
  onSaved,
  onClose,
}) => {
  const defaultPreset =
    editingGame?.emulatorPreset ??
    (initialCategoryId === "emulators" ? "pcsx2" : "direct");

  const [presetId, setPresetId] = useState<string>(defaultPreset);
  const [name, setName] = useState<string>(editingGame?.name ?? "");
  const [badge, setBadge] = useState<string>(
    editingGame?.badge ??
      (initialCategoryId === "emulators" ? "PS2" : "PORT")
  );
  const [target, setTarget] = useState<string>(editingGame?.target ?? "");
  const [romPath, setRomPath] = useState<string>(editingGame?.romPath ?? "");
  const [args, setArgs] = useState<string>(
    editingGame?.args ??
      (initialCategoryId === "emulators" ? "-batch -- {rom}" : "")
  );
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const handlePresetChange = (nextId: string) => {
    setPresetId(nextId);
    const found = EMULATOR_PRESETS.find((p) => p.id === nextId);
    if (found) {
      setBadge(found.badge);
      setArgs(found.argsTemplate);
      if (nextId === "direct") {
        setRomPath("");
      }
    }
  };

  const browseExecutable = async () => {
    const picked = await invoke<string | null>("pick_single_file_for_hub");
    if (picked) {
      setTarget(picked);
      if (!name.trim() && (presetId === "direct" || !romPath)) {
        setName(inferTitleFromPath(picked));
      }
    }
  };

  const browseRom = async () => {
    const picked = await invoke<string | null>("pick_single_file_for_hub");
    if (picked) {
      setRomPath(picked);
      if (!name.trim()) {
        setName(inferTitleFromPath(picked));
      }
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!target.trim()) {
      setError("Selecciona la ruta del ejecutable (.exe / .lnk).");
      return;
    }
    setSaving(true);
    setError(null);
    try {
      const input: SaveGameEntryInput = {
        id: editingGame?.id ?? null,
        name: name.trim(),
        categoryId: editingGame?.categoryId ?? initialCategoryId,
        badge: badge.trim() || "PORT",
        target: target.trim(),
        args: args.trim() || null,
        romPath: presetId === "direct" ? null : romPath.trim() || null,
        emulatorPreset: presetId,
      };
      const cfg = await invoke<AppConfig>("save_game_entry", { input });
      onSaved(cfg);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      onClick={onClose}
      className="absolute inset-0 z-50 bg-slate-950/75 backdrop-blur-sm flex items-center justify-center p-5"
    >
      <form
        onSubmit={(e) => void handleSubmit(e)}
        onClick={(e) => e.stopPropagation()}
        className="w-[500px] rounded-2xl bg-[#131824] border border-white/15 shadow-2xl p-4 space-y-3 text-xs text-slate-200"
      >
        <div className="flex items-center justify-between border-b border-white/10 pb-2.5">
          <div className="flex items-center gap-2">
            <Cpu className="w-4 h-4 text-indigo-400" />
            <span className="font-semibold text-white">
              {editingGame ? "Editar Juego / Emulador" : "Agregar Juego o Emulador"}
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

        {error && (
          <div className="px-3 py-1.5 rounded-lg bg-rose-500/15 border border-rose-400/30 text-rose-200 text-[11px]">
            {error}
          </div>
        )}

        <div className="grid grid-cols-3 gap-2.5">
          <div className="col-span-2 space-y-1">
            <label className="text-[11px] text-slate-400">Preset / Tipo</label>
            <select
              value={presetId}
              onChange={(e) => handlePresetChange(e.target.value)}
              className="w-full rounded-lg bg-[#1b2233] border border-white/15 px-2.5 py-1.5 text-xs text-white outline-none focus:border-indigo-400/60"
            >
              {EMULATOR_PRESETS.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.label}
                </option>
              ))}
            </select>
          </div>

          <div className="space-y-1">
            <label className="text-[11px] text-slate-400">Etiqueta (Badge)</label>
            <input
              type="text"
              maxLength={6}
              value={badge}
              onChange={(e) => setBadge(e.target.value.toUpperCase())}
              placeholder="PS2 / NSW / PORT"
              className="w-full rounded-lg bg-white/[0.06] border border-white/15 px-2.5 py-1.5 text-xs uppercase font-semibold text-white outline-none focus:border-indigo-400/60"
            />
          </div>
        </div>

        <div className="space-y-1">
          <label className="text-[11px] text-slate-400">
            {presetId === "direct" ? "Ejecutable (.exe / .lnk)" : "Ejecutable del Emulador (.exe)"}
          </label>
          <div className="flex gap-2">
            <input
              type="text"
              value={target}
              onChange={(e) => setTarget(e.target.value)}
              placeholder="C:\Emuladores\PCSX2\pcsx2-qt.exe"
              className="flex-1 rounded-lg bg-white/[0.06] border border-white/15 px-2.5 py-1.5 text-xs text-white outline-none focus:border-indigo-400/60"
            />
            <button
              type="button"
              onClick={() => void browseExecutable()}
              className="px-2.5 py-1.5 rounded-lg bg-white/[0.08] hover:bg-white/[0.14] border border-white/10 flex items-center gap-1.5 shrink-0"
            >
              <FolderOpen className="w-3.5 h-3.5 text-amber-300" />
              <span>Examinar</span>
            </button>
          </div>
        </div>

        {presetId !== "direct" && (
          <div className="space-y-1">
            <label className="text-[11px] text-slate-400">
              Archivo ROM / ISO (opcional si lanzas solo el emulador)
            </label>
            <div className="flex gap-2">
              <input
                type="text"
                value={romPath}
                onChange={(e) => {
                  setRomPath(e.target.value);
                  if (!name.trim() && e.target.value) {
                    setName(inferTitleFromPath(e.target.value));
                  }
                }}
                placeholder="D:\ROMs\PS2\Kingdom Hearts II.iso"
                className="flex-1 rounded-lg bg-white/[0.06] border border-white/15 px-2.5 py-1.5 text-xs text-white outline-none focus:border-indigo-400/60"
              />
              <button
                type="button"
                onClick={() => void browseRom()}
                className="px-2.5 py-1.5 rounded-lg bg-white/[0.08] hover:bg-white/[0.14] border border-white/10 flex items-center gap-1.5 shrink-0"
              >
                <FolderOpen className="w-3.5 h-3.5 text-sky-300" />
                <span>ROM</span>
              </button>
            </div>
          </div>
        )}

        <div className="grid grid-cols-2 gap-2.5">
          <div className="space-y-1">
            <label className="text-[11px] text-slate-400">Nombre en cuadrícula</label>
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Kingdom Hearts II"
              className="w-full rounded-lg bg-white/[0.06] border border-white/15 px-2.5 py-1.5 text-xs text-white outline-none focus:border-indigo-400/60"
            />
          </div>

          <div className="space-y-1">
            <label className="text-[11px] text-slate-400">
              Argumentos CLI (usa {"{rom}"} para insertar ruta)
            </label>
            <input
              type="text"
              value={args}
              onChange={(e) => setArgs(e.target.value)}
              placeholder="-batch -- {rom}"
              className="w-full rounded-lg bg-white/[0.06] border border-white/15 px-2.5 py-1.5 text-xs text-white outline-none focus:border-indigo-400/60"
            />
          </div>
        </div>

        <div className="flex justify-end gap-2 pt-2 border-t border-white/10">
          <button
            type="button"
            onClick={onClose}
            className="px-3 py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/10 text-slate-300"
          >
            Cancelar
          </button>
          <button
            type="submit"
            disabled={saving}
            className="px-4 py-1.5 rounded-lg bg-indigo-500/80 hover:bg-indigo-500 text-white font-medium"
          >
            {saving ? "Guardando..." : "Guardar"}
          </button>
        </div>
      </form>
    </div>
  );
};
