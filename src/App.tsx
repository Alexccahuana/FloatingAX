import React, { useMemo } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { CapsuleView } from "./components/CapsuleView";
import { GamesHubView } from "./components/GamesHubView";

function detectViewMode(): "capsule" | "games" {
  if (typeof window !== "undefined") {
    const params = new URLSearchParams(window.location.search);
    const qView = params.get("view");
    if (qView === "games") return "games";
    if (qView === "capsule") return "capsule";

    if ("__TAURI_INTERNALS__" in window) {
      try {
        const label = getCurrentWebviewWindow().label;
        if (label === "games") return "games";
      } catch {
        // Fallback to capsule
      }
    }
  }
  return "capsule";
}

export const App: React.FC = () => {
  const mode = useMemo(() => detectViewMode(), []);
  return mode === "games" ? <GamesHubView /> : <CapsuleView />;
};

export default App;
