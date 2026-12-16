/** Fast Send's mark: a stepped lightning bolt in the app's pixel-icon style. */
export function FastSendIcon({ size = 16, className }: { size?: number; className?: string }) {
  return (
    <svg className={`pixel-icon${className ? ` ${className}` : ""}`} width={size} height={size} viewBox="0 0 24 24"
      fill="currentColor" shapeRendering="crispEdges" aria-hidden="true">
      <path d="M12 1h7v2h-7zM10 3h7v2h-7zM8 5h7v2H8zM6 7h7v2H6zM4 9h16v3H4zM11 12h7v2h-7zM9 14h7v2H9zM7 16h7v2H7zM5 18h7v2H5zM5 20h5v2H5z" />
    </svg>
  );
}
