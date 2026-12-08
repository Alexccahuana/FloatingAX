export interface AppSettings {
  theme: string;
  glassOpacity: number;
  autostart: boolean;
  shortcutCapsule: string;
  shortcutGames: string;
  steamgriddbApiKey: string;
  useNativeAcrylicCapsule: boolean;
  capsuleTheme?: string;
  capsuleOpacity?: number;
  capsuleAccentColor?: string;
  capsulePosition?: "bottom" | "top" | "left" | "right" | string;
  capsuleVisibleCount?: number;
  capsuleIconScale?: number;
  capsuleShowLabels?: boolean;
  capsuleMacosDock?: boolean;
  capsuleSnow?: boolean;
  accentColor?: string;
  borderRadius?: "compact" | "normal" | "soft" | string;
  hubTheme?: string;
  hubOpacity?: number;
  hubAccentColor?: string;
  hubAcrylic?: boolean;
  hubBackgroundPath?: string | null;
  hubBackgroundDim?: number;
  hubBackgroundBlur?: number;
  hubHoverBackCover?: boolean;
  hubBox3d?: boolean;
  hubSnow?: boolean;
  hubShowBadges?: boolean;
  hubWidth?: number;
  hubHeight?: number;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  downloadUrl?: string | null;
  releaseUrl: string;
  releaseNotes?: string | null;
}

export interface CapsuleItem {
  id: string;
  name: string;
  target: string;
  args?: string | null;
  workingDir?: string | null;
  iconPath?: string | null;
}

export interface CapsuleConfig {
  id: string;
  name: string;
  items: CapsuleItem[];
  hotkey?: string | null;
}

export interface GameCategory {
  id: string;
  name: string;
  kind: string;
}

export interface GameMetadata {
  overview?: string | null;
  releaseDate?: string | null;
  developers: string[];
  publishers: string[];
  genres: string[];
  platform?: string | null;
  rating?: number | null;
  esrb?: string | null;
  maxPlayers?: number | null;
  translatedEs?: boolean;
}

export interface GameEntry {
  id: string;
  name: string;
  categoryId: string;
  badge: string;
  subBadge?: string | null;
  target: string;
  args?: string | null;
  romPath?: string | null;
  emulatorPreset?: string | null;
  steamAppId?: number | null;
  coverPath?: string | null;
  backCoverPath?: string | null;
  spineCoverPath?: string | null;
  box3dCoverPath?: string | null;
  bannerPath?: string | null;
  launchboxSlug?: string | null;
  iconPath?: string | null;
  coverManual?: boolean;
  metadata?: GameMetadata | null;
}

export interface AppConfig {
  version: number;
  settings: AppSettings;
  capsules: CapsuleConfig[];
  gameCategories: GameCategory[];
  games: GameEntry[];
}

export interface InitialStatePayload {
  config: AppConfig;
  activeCapsuleId: string;
  capsulePinned: boolean;
  gamesPinned: boolean;
}

export interface ConfigUpdatedPayload {
  config: AppConfig;
  focusItemId?: string | null;
}

export interface StartMenuEntry {
  name: string;
  target: string;
  iconPath?: string | null;
  priority: number;
}

export interface CoverCandidate {
  id: string;
  title: string;
  source: string;
  thumbUrl: string;
  fullUrl: string;
  detectedConsole?: string | null;
  detailsSlug?: string | null;
}

export interface SaveGameEntryInput {
  id?: string | null;
  name: string;
  categoryId: string;
  badge: string;
  target: string;
  args?: string | null;
  romPath?: string | null;
  emulatorPreset?: string | null;
}
