export interface AccentPreset {
  id: string;
  label: string;
  rgb: string;
  hex: string;
}

export const ACCENT_PRESETS: AccentPreset[] = [
  { id: "indigo", label: "Índigo", rgb: "129, 140, 248", hex: "#818CF8" },
  { id: "cyan", label: "Cian", rgb: "56, 189, 248", hex: "#38BDF8" },
  { id: "emerald", label: "Esmeralda", rgb: "52, 211, 153", hex: "#34D399" },
  { id: "rose", label: "Rosa", rgb: "251, 113, 133", hex: "#FB7185" },
  { id: "amber", label: "Ámbar", rgb: "251, 191, 36", hex: "#FBBF24" },
  { id: "violet", label: "Violeta", rgb: "167, 139, 250", hex: "#A78BFA" },
];

export function resolveAccentRgb(accentId?: string): string {
  return (
    ACCENT_PRESETS.find((a) => a.id === accentId)?.rgb ?? "129, 140, 248"
  );
}

export function resolveHubRadius(borderRadius?: string): string {
  if (borderRadius === "compact") return "8px";
  if (borderRadius === "soft") return "22px";
  return "14px";
}

export function capsuleMainLength(visibleCount?: number): number {
  const count = Math.max(3, Math.min(9, Math.round(visibleCount ?? 5)));
  const map: Record<number, number> = {
    3: 248,
    4: 304,
    5: 360,
    6: 414,
    7: 468,
    8: 522,
    9: 576,
  };
  return map[count] ?? 360;
}
