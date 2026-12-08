import React, { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { AppConfig, ConfigUpdatedPayload, InitialStatePayload } from "../types";
import { SettingsModal } from "./SettingsModal";
import { WindowResizeHandles } from "./WindowResizeHandles";

export const SettingsWindowView: React.FC = () => {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [syncingStores, setSyncingStores] = useState(false);

  useEffect(() => {
    void invoke<InitialStatePayload>("get_initial_state").then((res) => {
      setConfig(res.config);
    });
    const unlisten = listen<ConfigUpdatedPayload>(
      "settings:config-updated",
      (ev) => setConfig(ev.payload.config)
    );
    return () => {
      void unlisten.then((fn) => fn());
    };
  }, []);

  const handleSyncStores = async () => {
    setSyncingStores(true);
    try {
      const cfg = await invoke<AppConfig>("sync_steam_library");
      setConfig(cfg);
    } finally {
      setSyncingStores(false);
    }
  };

  if (!config) {
    return (
      <div className="w-full h-full rounded-2xl bg-[#111622]/95 border border-white/15 flex items-center justify-center text-xs text-slate-300">
        Cargando FloatingAX…
      </div>
    );
  }

  return (
    <div className="relative w-full h-full">
      <WindowResizeHandles />
      <SettingsModal
        standalone
        config={config}
        syncingStores={syncingStores}
        onSyncStores={handleSyncStores}
        onConfigUpdated={(cfg) => setConfig(cfg)}
        onClose={() => void invoke("hide_window")}
      />
    </div>
  );
};
