import React, { useMemo } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { CapsuleView } from "./components/CapsuleView";
import { GamesHubView } from "./components/GamesHubView";
import { SettingsWindowView } from "./components/SettingsWindowView";
import { StartupToastView } from "./components/StartupToastView";

type ViewMode = "capsule" | "games" | "settings" | "toast";

function detectViewMode(): ViewMode {
  if (typeof window !== "undefined") {
    const params = new URLSearchParams(window.location.search);
    const qView = params.get("view");
    if (qView === "games" || qView === "capsule" || qView === "settings" || qView === "toast") {
      return qView;
    }

    if ("__TAURI_INTERNALS__" in window) {
      try {
        const label = getCurrentWebviewWindow().label;
        if (label === "games" || label === "settings" || label === "toast") {
          return label;
        }
      } catch {
        // Fallback to capsule
      }
    }
  }
  return "capsule";
}

export const App: React.FC = () => {
  const mode = useMemo(() => detectViewMode(), []);
  if (mode === "toast") return <StartupToastView />;
  if (mode === "settings") return <SettingsWindowView />;
  if (mode === "games") return <GamesHubView />;
  return <CapsuleView />;
};

export default App;
