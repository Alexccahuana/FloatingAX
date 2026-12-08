import React from "react";

interface BrandLogoProps {
  badge: string;
  className?: string;
}

/**
 * Crisp inline SVG brand marks for gaming consoles and digital PC storefronts.
 * Returns null for generic badges (`PORT`, `APP`, `LAUNCHER`, empty).
 */
export const BrandLogo: React.FC<BrandLogoProps> = ({
  badge,
  className = "w-2.5 h-2.5 shrink-0",
}) => {
  const b = badge.trim().toUpperCase();

  // PlayStation family (PS1 - PS5, PSP, PS VITA) -> stylized PS wave glyph
  if (["PS5", "PS4", "PS3", "PS2", "PS1", "PSP", "PSV", "PS VITA"].includes(b)) {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M9.7 4.2v15.4l3.3 1.1V8.4c0-.9.4-1.3.9-1.1.7.2.9.8.9 1.7v4.5c2.2 1 3.9-.1 3.9-2.9 0-2.8-1-4-3.7-4.9-1.3-.4-3.5-1-5.3-1.5zm-7 11.4c-1.5.5-2.1 1.4-1.2 2.2 1 .8 2.8 1.1 4.5.6l3-1v-2l-2.8 1c-.6.2-1.2.1-1.5-.1-.3-.2-.1-.5.5-.7l2.5-.8v-1.8l-5 2.6zm18.7-.9c-1.5-.5-3.4-.5-4.9.1l-2.3.8v2.1l3.6-1.3c.6-.2 1.2-.2 1.5.1.3.2.1.6-.6.8l-4.5 1.5v2l6.9-2.4c1.7-.6 2.3-1.7 1.2-2.7-.3-.4-.6-.8-.9-1z" />
      </svg>
    );
  }

  // Nintendo Switch -> Iconic Joy-Con dock emblem
  if (["SWITCH 1", "SWITCH 2", "SWITCH", "NSW"].includes(b)) {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M10.2 2.5H7.6C4.7 2.5 2.5 4.7 2.5 7.6v8.8c0 2.9 2.2 5.1 5.1 5.1h2.6c.5 0 .8-.3.8-.8V3.3c0-.5-.3-.8-.8-.8zM7.1 10.6a1.7 1.7 0 1 1 0-3.4 1.7 1.7 0 0 1 0 3.4zM16.4 2.5h-2.5c-.5 0-.8.3-.8.8v17.4c0 .5.3.8.8.8h2.5c2.9 0 5.1-2.2 5.1-5.1V7.6c0-2.9-2.2-5.1-5.1-5.1zm.4 12.8a1.9 1.9 0 1 1 0-3.8 1.9 1.9 0 0 1 0 3.8z" />
      </svg>
    );
  }

  // Xbox family -> Xbox sphere X
  if (
    ["XBOX", "X360", "XONE", "XBOX 360", "XBOX ONE", "XBOX SERIES", "XSX"].includes(b)
  ) {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm5.95 4.24c1.48 1.68 2.27 3.88 2.02 6.13-.19 1.69-.89 3.24-1.95 4.46-.45-2.06-2.06-4.46-4.13-6.29 1.24-1.69 2.66-3.17 4.06-4.3zM12 4.05c1.55 0 3.01.44 4.25 1.21-1.36 1.07-2.82 2.49-4.25 4.06-1.43-1.57-2.89-2.99-4.25-4.06A7.94 7.94 0 0 1 12 4.05zM6.05 6.24c1.4 1.13 2.82 2.61 4.06 4.3-2.07 1.83-3.68 4.23-4.13 6.29A7.93 7.93 0 0 1 4.03 12.37c-.25-2.25.54-4.45 2.02-6.13zM12 12.57c2.04 1.87 3.49 4.1 3.74 5.75A7.95 7.95 0 0 1 12 19.95a7.95 7.95 0 0 1-3.74-1.63c.25-1.65 1.7-3.88 3.74-5.75z" />
      </svg>
    );
  }

  // Steam -> Piston crank logo
  if (b === "STEAM") {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M12 2a10 10 0 0 0-9.9 8.6l5.3 2.2a2.9 2.9 0 0 1 1.7-.5l2.4-3.5v-.1a4 4 0 1 1 4 4h-.1l-3.4 2.4a2.9 2.9 0 0 1-5.6 1.2l-3.8-1.6A10 10 0 1 0 12 2zm3.5 4.3a2.4 2.4 0 1 0 0 4.8 2.4 2.4 0 0 0 0-4.8zm-6.4 8.9a1.8 1.8 0 1 0 0 3.6 1.8 1.8 0 0 0 0-3.6z" />
      </svg>
    );
  }

  // Epic Games -> Shield with bold E
  if (b === "EPIC") {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M4 2h16v14.8l-8 5.2-8-5.2V2zm4.5 4v9.5h7v-2.1h-4.5v-1.7h3.8V9.6H11V8.1h4.5V6h-7z" />
      </svg>
    );
  }

  // Microsoft Store / Windows PC -> 4-pane Microsoft window squares
  if (b === "MS STORE" || b === "MSSTORE" || b === "PC" || b === "WINDOWS") {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M3 3h8.5v8.5H3V3zm9.5 0H21v8.5h-8.5V3zM3 12.5h8.5V21H3v-8.5zm9.5 0H21V21h-8.5v-8.5z" />
      </svg>
    );
  }

  // Riot Games -> Stylized fist / R blade
  if (b === "RIOT") {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M13.6 2.5L4.5 6.8v7.4l2.7 1.3v-5.3l1.3-.6v6.5l2.6 1.3v-7.7l1.3-.6v8.8l2.6 1.3v-9.9l1.3-.6V19l3.2 1.5V6.6l-5.9-4.1zM7 18.2l11.5 3.3v-1.9L7 16.5v1.7z" />
      </svg>
    );
  }

  // EA -> Stylized geometric EA mark
  if (b === "EA") {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M4.2 8h8l-1.4 2.4H6.4l-.8 1.4h4.2l-1.4 2.4H4.2l-.7 1.4h7.1l4.7-7.6L20 15.6h-3l-.9-1.5h-2.4l-1.2 1.9H2.2L4.2 8zm11.1 3.7l-1.1 1.7h2.1l-1-1.7z" />
      </svg>
    );
  }

  // Rockstar -> Bold R with star
  if (b === "ROCKSTAR") {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M5 4h8.5c2.8 0 4.6 1.5 4.6 4.1 0 1.9-1 3.3-2.7 3.9l2.4 5h-3.6l-2-4.3H8.7V17H5V4zm3.7 2.8v3.1h4.1c1 0 1.7-.6 1.7-1.5 0-1-.7-1.6-1.7-1.6H8.7zm9.3 8.4l1.1 2.2 2.4.3-1.8 1.7.4 2.4-2.1-1.1-2.1 1.1.4-2.4-1.8-1.7 2.4-.3 1.1-2.2z" />
      </svg>
    );
  }

  // Ubisoft -> Spiral swirl mark
  if (b === "UBISOFT") {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M12 2.5a9.5 9.5 0 1 0 9.5 9.5c0-3.7-2.2-6.8-5.4-8.3-1.4-.6-2.9.4-2.6 1.9.4 1.8 2.8 2.3 3.7 4.4.9 2.2-.2 5-2.6 5.8-2.3.8-4.8-.6-5.2-3-.3-1.8.9-3.6 2.6-3.7 1.2-.1 2.2.8 2.1 2-.1.8-.8 1.4-1.6 1.3-.5-.1-.9-.5-.9-1-.8.2-1.2 1-.9 1.8.4 1.2 1.8 1.8 2.9 1.4 1.4-.5 2-2.2 1.4-3.7-.7-1.7-2.6-2.5-4.3-1.9-2.1.7-3.4 2.9-3 5.2.5 3.1 3.5 5.1 6.6 4.3 3.4-.9 5.5-4.5 4.4-8-.6-1.9-2-3.4-3.7-4.3A9.4 9.4 0 0 0 12 2.5z" />
      </svg>
    );
  }

  // GOG -> Violet circle-dot badge
  if (b === "GOG") {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M12 2a10 10 0 1 0 10 10A10 10 0 0 0 12 2zm0 14.2a4.2 4.2 0 1 1 4.2-4.2 4.2 4.2 0 0 1-4.2 4.2z" />
      </svg>
    );
  }

  // GameCube -> Iconic Isometric Cube G emblem
  if (b === "GCN") {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M12 2.2L3.5 7.1v9.8L12 21.8l8.5-4.9v-5.2l-3.2 1.8v1.6L12 18.2l-5.3-3.1V8.9L12 5.8l4.4 2.5 2.9-1.7L12 2.2zm.1 6.1L7.8 10.8v2.4l4.3 2.5 4.2-2.4v-2.5l-4.2-2.5z" />
      </svg>
    );
  }

  // Wii / Wii U -> Sleek rounded Wii U / Wii optical disc & cradle emblem
  if (["WII U", "WIIU", "WII"].includes(b)) {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M5 4h14a3 3 0 0 1 3 3v10a3 3 0 0 1-3 3H5a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3zm4.2 4.5v5.1c0 1.8 1.1 2.9 2.8 2.9s2.8-1.1 2.8-2.9V8.5h-2.1v5c0 .7-.3 1.1-.7 1.1s-.7-.4-.7-1.1v-5H9.2z" />
      </svg>
    );
  }

  // Nintendo Dual Screen Handhelds (NDS, 3DS) -> crisp clamshell handheld glyph
  if (["NDS", "3DS"].includes(b)) {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M5 3h14a2 2 0 0 1 2 2v6H3V5a2 2 0 0 1 2-2zm2 2v4h10V5H7zm-4 8h18v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-6zm5 1.5v4h8v-4H8z" />
      </svg>
    );
  }

  // Classic Nintendo Retro -> Cartridge / Cube glyph
  if (["GBA", "GBC", "GB", "N64", "SNES", "NES"].includes(b)) {
    return (
      <svg viewBox="0 0 24 24" fill="currentColor" className={className} aria-hidden="true">
        <path d="M6 3h12a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zm2 3v5h8V6H8zm2 7.5H8v2h2v2h2v-2h2v-2h-2v-2h-2v2z" />
      </svg>
    );
  }

  return null;
};
