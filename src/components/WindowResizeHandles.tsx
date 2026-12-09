import React from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

type ResizeDirection =
  | "North"
  | "South"
  | "East"
  | "West"
  | "NorthEast"
  | "NorthWest"
  | "SouthEast"
  | "SouthWest";

function beginResize(e: React.MouseEvent, dir: ResizeDirection) {
  if (e.button !== 0) return;
  e.preventDefault();
  e.stopPropagation();
  try {
    void getCurrentWebviewWindow().startResizeDragging(dir);
  } catch {
    // Ignore outside Tauri runtime
  }
}

export const WindowResizeHandles: React.FC = () => (
  <>
    <div
      onMouseDown={(e) => beginResize(e, "North")}
      className="fixed top-0 left-2 right-2 h-[4px] z-40 cursor-n-resize"
    />
    <div
      onMouseDown={(e) => beginResize(e, "South")}
      className="fixed bottom-0 left-2 right-2 h-[4px] z-40 cursor-s-resize"
    />
    <div
      onMouseDown={(e) => beginResize(e, "West")}
      className="fixed top-2 bottom-2 left-0 w-[4px] z-40 cursor-w-resize"
    />
    <div
      onMouseDown={(e) => beginResize(e, "East")}
      className="fixed top-2 bottom-2 right-0 w-[4px] z-40 cursor-e-resize"
    />
    <div
      onMouseDown={(e) => beginResize(e, "NorthWest")}
      className="fixed top-0 left-0 w-2 h-2 z-40 cursor-nw-resize"
    />
    <div
      onMouseDown={(e) => beginResize(e, "NorthEast")}
      className="fixed top-0 right-0 w-2 h-2 z-40 cursor-ne-resize"
    />
    <div
      onMouseDown={(e) => beginResize(e, "SouthWest")}
      className="fixed bottom-0 left-0 w-2 h-2 z-40 cursor-sw-resize"
    />
    <div
      onMouseDown={(e) => beginResize(e, "SouthEast")}
      className="fixed bottom-0 right-0 w-2 h-2 z-40 cursor-se-resize"
    />
  </>
);
