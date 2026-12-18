import type { ReactNode } from "react";
import steamPixelLogo from "../../../assets/steamy-friends-20.png";
import "../../styles/pixel-spinner.css";

type IconProps = { size?: number; className?: string };
type IconName =
  | "check" | "back" | "alert"
  | "folder" | "library" | "preview" | "restart" | "settings"
  | "wifi" | "wifiOff" | "share" | "close" | "play" | "pause" | "plus" | "upload" | "download";

// Shared pixel icons, named for what they mean in the app. Glyphs are from
// Pixelarticons 2.4.1 (MIT, Gerrit Halfmann), except Wi-Fi, Wi-Fi off and Share:
// RBX glyphs on a 13-pixel grid, drawn from ./art/*.txt with the pixel-art
// tool. Show those at 13, 26 or 39px so every pixel stays whole.
const glyphs: Record<IconName, ReactNode> = {
  // RBX adaptation of the Pixelarticons up arrow with a stepped strike-through.
  upload: <path d="M11 20h2V8h2V6h-2V4h-2v2H9v2h2v12zM7 10V8h2v2H7zm0 0v2H5v-2h2zm10 0V8h-2v2h2zm0 0v2h2v-2h-2z" />,
  download: <path d="M11 4h2v12h2v2h-2v2h-2v-2H9v-2h2V4zM7 14v2h2v-2H7zm0 0v-2H5v2h2zm10 0v2h-2v-2h2zm0 0v-2h2v2h-2z" />,
  share: <path d="M10 1h1v1h-1zM9 2h3v1h-3zM7 3h2v1h-2zM10 3h1v1h-1zM6 4h1v1h-1zM2 5h1v1h-1zM4 5h2v1h-2zM1 6h3v1h-3zM2 7h1v1h-1zM4 7h2v1h-2zM6 8h1v1h-1zM7 9h2v1h-2zM10 9h1v1h-1zM9 10h3v1h-3zM10 11h1v1h-1z" />,
  plus: <path d="M10 4h4v6h6v4h-6v6h-4v-6H4v-4h6z" />,
  play: <path d="M3 1h2v14H3z M5 2h1v1H5z M5 3h2v1H5z M6 4h2v1H6z M7 5h2v1H7z M8 6h2v1H8z M9 7h2v2H9z M8 9h2v1H8z M7 10h2v1H7z M6 11h2v1H6z M5 12h2v1H5z M5 13h1v1H5z" />,
  pause: <path d="M10 20H4V4h6v16Zm8-16v16h-6V4h6Zm-4 2v12h2V6h-2ZM6 18h2V6H6v12Z" />,
  check: <path d="M10 18H8v-2h2v2Zm-2-2H6v-2h2v2Zm4-2v2h-2v-2h2Zm-6 0H4v-2h2v2Zm8 0h-2v-2h2v2Zm2-2h-2v-2h2v2Zm2-2h-2V8h2v2Zm2-2h-2V6h2v2Z" />,
  restart: <path d="M13 20H9V18H13V20ZM19 16H21V18H19V20H17V18H15V16H17V8H19V16ZM9 18H7V16H9V18ZM7 6H9V8H7V16H5V8H3V6H5V4H7V6ZM15 16H13V14H15V16ZM23 16H21V14H23V16ZM3 10H1V8H3V10ZM11 10H9V8H11V10ZM17 8H15V6H17V8ZM15 6H11V4H15V6Z" />,
  library: <path d="M3 4h2v17H3zm4 4h2v13H7zm4-2h2v15h-2zm4 0h2v5h-2zm2 5h2v5h-2zm2 5h2v5h-2z" />,
  settings: <path d="M8 14H7v6H5v-6H2v-2h6v2Zm5 6h-2V10h2v10Zm9-2h-3v2h-2v-2h-1v-2h6v2Zm-3-4h-2V4h2v10ZM7 10H5V4h2v6Zm6-4h2v2H9V6h2V4h2v2Z" />,
  folder: <path d="M2 4h10v2H2zm0 14h20v2H2zM20 6h2v12h-2zM2 6h2v12H2zm8 0h10v2H10z" />,
  wifi: <path d="M3 1h7v1h-7zM2 2h1v1h-1zM10 2h1v1h-1zM1 3h1v1h-1zM11 3h1v1h-1zM0 4h1v1h-1zM4 4h5v1h-5zM12 4h1v1h-1zM3 5h1v1h-1zM9 5h1v1h-1zM2 6h1v1h-1zM10 6h1v1h-1zM5 7h3v1h-3zM4 8h1v1h-1zM8 8h1v1h-1zM6 10h1v1h-1z" />,
  back: <path d="M8 13v-2h2v2H8Zm2-2V9h2v2h-2Zm0 4v-2h2v2h-2Zm2-6V7h2v2h-2Zm0 8v-2h2v2h-2Zm2-10V5h2v2h-2Zm0 12v-2h2v2h-2Z" />,
  alert: <path d="M4 2h16v2H4zm0 18h16v2H4zM20 4h2v16h-2zM2 4h2v16H2zm9 2h2v8h-2zm0 10h2v2h-2z" />,
  preview: <path d="M4 2h16v2H4zm0 18h16v2H4zM2 4h2v16H2zm18 0h2v16h-2zm-9 5h2V7h-2zm0 8h2v-6h-2z" />,
  close: <path d="M7 19H5V17H7V19ZM19 19H17V17H19V19ZM9 15V17H7V15H9ZM17 17H15V15H17V17ZM11 15H9V13H11V15ZM15 15H13V13H15V15ZM13 13H11V11H13V13ZM11 11H9V9H11V11ZM15 11H13V9H15V11ZM9 9H7V7H9V9ZM17 9H15V7H17V9ZM7 7H5V5H7V7ZM19 7H17V5H19V7Z" />,
  wifiOff: <path d="M0 0h1v1h-1zM1 1h1v1h-1zM3 1h7v1h-7zM2 2h1v1h-1zM10 2h1v1h-1zM1 3h1v1h-1zM3 3h1v1h-1zM11 3h1v1h-1zM0 4h1v1h-1zM4 4h5v1h-5zM12 4h1v1h-1zM3 5h1v1h-1zM5 5h1v1h-1zM9 5h1v1h-1zM2 6h1v1h-1zM6 6h1v1h-1zM10 6h1v1h-1zM5 7h3v1h-3zM4 8h1v1h-1zM8 8h1v1h-1zM9 9h1v1h-1zM6 10h1v1h-1zM10 10h1v1h-1zM11 11h1v1h-1zM12 12h1v1h-1z" />,
};

/** Glyphs not on the 24-unit Pixelarticons grid. */
const grid: Partial<Record<IconName, number>> = { play: 16, wifi: 13, wifiOff: 13, share: 13 };

function makeIcon(name: IconName) {
  const cells = grid[name] ?? 24;
  function PixelIcon({ size = 16, className }: IconProps) {
    return <svg className={`pixel-icon pixel-grid-${cells}${className ? ` ${className}` : ""}`} width={size} height={size} viewBox={`0 0 ${cells} ${cells}`} fill="currentColor" shapeRendering="crispEdges" aria-hidden="true">{glyphs[name]}</svg>;
  }
  PixelIcon.displayName = `Pixel${name[0].toUpperCase()}${name.slice(1)}`;
  return PixelIcon;
}

export const IconCheck = makeIcon("check");
export const IconBack = makeIcon("back");
export const IconAlert = makeIcon("alert");
export const IconFolder = makeIcon("folder");
export const IconLibrary = makeIcon("library");
export const IconPreview = makeIcon("preview");
export const IconPlay = makeIcon("play");
export const IconPause = makeIcon("pause");
export const IconPlus = makeIcon("plus");
/** Sending: arrow up. */
export const IconUpload = makeIcon("upload");
/** Receiving: arrow down. */
export const IconDownload = makeIcon("download");
export const IconRestart = makeIcon("restart");
export const IconSettings = makeIcon("settings");
export const IconShare = makeIcon("share");
export const IconWifi = makeIcon("wifi");
export const IconWifiOff = makeIcon("wifiOff");
export const IconClose = makeIcon("close");

/**
 * The busy indicator: a four-block chase adapted from SVG Spinners'
 * blocks-scale pattern (MIT, Utkarsh Verma). Each square pulses in turn for
 * stepped GBA-style motion.
 */
export function IconSpinner({ size = 16, className }: IconProps) {
  return <svg className={`pixel-icon pixel-spinner${className ? ` ${className}` : ""}`} width={size} height={size} viewBox="0 0 24 24" fill="currentColor" shapeRendering="crispEdges" aria-hidden="true">
    {[[2, 2], [15, 2], [15, 15], [2, 15]].map(([x, y], index) => <rect className="pixel-spinner-block" key={index} x={x} y={y} width="7" height="7" style={{ animationDelay: `${-index * .3}s` }} />)}
  </svg>;
}

/** The Steamy Friends tool mark. */
export function SteamFriendLogo({ small = false }: { small?: boolean }) {
  return <img className={small ? "steam-friend-logo small" : "steam-friend-logo"} src={steamPixelLogo} alt="" aria-hidden="true" />;
}
