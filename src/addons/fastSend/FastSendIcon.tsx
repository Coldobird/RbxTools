/** LoadShare's mark: a two-way folder. Drawn on a 20x20 grid (art/mark.txt); show at 20 or 60px. */
export function FastSendIcon({ size = 20, className }: { size?: number; className?: string }) {
  return (
    <svg className={`pixel-icon${className ? ` ${className}` : ""}`} width={size} height={size} viewBox="0 0 20 20"
      fill="currentColor" shapeRendering="crispEdges" aria-hidden="true">
      <path d="M2 2h6v1h-6zM1 3h8v1h-8zM1 4h17v1h-17zM1 5h18v1h-18zM12 6h7v1h-7zM1 6h10v2h-10zM13 7h6v1h-6zM1 8h4v1h-4zM14 8h5v1h-5zM13 9h6v1h-6zM1 9h10v2h-10zM12 10h7v1h-7zM1 11h7v1h-7zM9 11h10v2h-10zM1 12h6v1h-6zM1 13h5v1h-5zM15 13h4v1h-4zM1 14h6v1h-6zM9 14h10v2h-10zM1 15h7v1h-7zM1 16h18v1h-18zM2 17h16v1h-16z" />
    </svg>
  );
}

/** The connected badge, from art/connected.txt at 2x; its own palette, not currentColor. */
export function ConnectedBadge() {
  return (
    <svg width={38} height={38} viewBox="0 0 19 19" shapeRendering="crispEdges" aria-hidden="true">
      <path fill="#d9efb6" d="M0 0h19v1h-19zM0 1h5v1h-5zM0 2h2v3h-2zM0 5h1v13h-1z" />
      <path fill="#bed79e" d="M5 1h13v1h-13zM2 2h16v2h-16zM2 4h4v1h-4zM13 4h5v1h-5zM1 5h4v1h-4zM6 5h7v1h-7zM14 5h4v1h-4zM1 6h3v1h-3zM5 6h9v1h-9zM15 6h3v1h-3zM1 7h2v1h-2zM4 7h3v1h-3zM12 7h3v1h-3zM16 7h2v1h-2zM1 8h5v1h-5zM7 8h5v1h-5zM13 8h5v1h-5zM1 9h4v1h-4zM6 9h7v1h-7zM14 9h4v1h-4zM1 10h7v1h-7zM11 10h7v1h-7zM1 11h6v1h-6zM8 11h3v1h-3zM12 11h6v1h-6zM1 12h17v1h-17zM1 13h8v1h-8zM10 13h8v1h-8zM1 14h16v3h-16zM1 17h13v1h-13z" />
      <path fill="#9fbd7f" d="M18 1h1v13h-1zM17 14h2v3h-2zM14 17h5v1h-5zM0 18h19v1h-19z" />
      <path fill="#351d28" d="M6 4h7v1h-7zM5 5h1v1h-1zM13 5h1v1h-1zM4 6h1v1h-1zM14 6h1v1h-1zM3 7h1v1h-1zM7 7h5v1h-5zM15 7h1v1h-1zM6 8h1v1h-1zM12 8h1v1h-1zM5 9h1v1h-1zM13 9h1v1h-1zM8 10h3v1h-3zM7 11h1v1h-1zM11 11h1v1h-1zM9 13h1v1h-1z" />
    </svg>
  );
}
