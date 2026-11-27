import type { Size } from "../api/vault";

const COS30 = Math.cos(Math.PI / 6);
const SIN30 = 0.5;

/** Isometric box drawn at a schematic's real proportions: the stand-in for a preview. */
export function DimensionBox({ size, width = 240, height = 180 }: { size: Size; width?: number; height?: number }) {
  const [X, Y, Z] = size.map((n) => Math.max(1, n));
  const project = (x: number, y: number, z: number): [number, number] => [(x - z) * COS30, (x + z) * SIN30 - y];

  const corners = [0, X].flatMap((x) => [0, Y].flatMap((y) => [0, Z].map((z) => project(x, y, z))));
  const xs = corners.map((c) => c[0]);
  const ys = corners.map((c) => c[1]);
  const [minX, maxX, minY, maxY] = [Math.min(...xs), Math.max(...xs), Math.min(...ys), Math.max(...ys)];
  const pad = 12;
  const scale = Math.min((width - pad * 2) / (maxX - minX), (height - pad * 2) / (maxY - minY));
  const offX = (width - (maxX - minX) * scale) / 2 - minX * scale;
  const offY = (height - (maxY - minY) * scale) / 2 - minY * scale;

  const face = (pts: [number, number, number][]) =>
    pts
      .map(([x, y, z]) => {
        const [sx, sy] = project(x, y, z);
        return `${(sx * scale + offX).toFixed(1)},${(sy * scale + offY).toFixed(1)}`;
      })
      .join(" ");

  return (
    <svg
      className="dimension-box"
      viewBox={`0 0 ${width} ${height}`}
      role="img"
      aria-label={`Box of ${size[0]} by ${size[1]} by ${size[2]} blocks`}
    >
      <polygon className="face-top" points={face([[0, Y, 0], [X, Y, 0], [X, Y, Z], [0, Y, Z]])} />
      <polygon className="face-left" points={face([[0, 0, Z], [X, 0, Z], [X, Y, Z], [0, Y, Z]])} />
      <polygon className="face-right" points={face([[X, 0, 0], [X, 0, Z], [X, Y, Z], [X, Y, 0]])} />
    </svg>
  );
}
