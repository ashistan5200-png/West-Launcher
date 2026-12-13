/**
 * West Client logosu ("Batan güneş"): basamaklı voxel ufkun ardında alçalan piksel güneş.
 * Güneş kullanıcının vurgu rengini alır, ufuk yazı rengini; `mono` ikisini de tek renge çeker.
 * Uygulama ikonu (src-tauri/icons/source/west-icon.svg) aynı fikrin gökyüzü zeminli halidir.
 */
const CELL = 2;
const SUN: { x: number; y: number }[] = (() => {
  const out: { x: number; y: number }[] = [];
  const cx = 12, cy = 13, r = 8;
  for (let y = 0; y < 24; y += CELL) {
    for (let x = 0; x < 24; x += CELL) {
      const dx = x + CELL / 2 - cx, dy = y + CELL / 2 - cy;
      if (dx * dx + dy * dy <= r * r) out.push({ x, y });
    }
  }
  return out;
})();
/** Ufuk: sütun yükseklikleri (2 birimlik bloklar) */
const HORIZON = [3, 3, 2, 2, 4, 3, 2, 2, 3, 3, 2, 3];

export function Logo({ size = 18, mono = false }: { size?: number; mono?: boolean }) {
  return (
    <svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true" shapeRendering="crispEdges">
      <g fill={mono ? "currentColor" : "rgb(var(--accent))"}>
        {SUN.filter((c) => c.y < 18).map((c) => <rect key={`${c.x}-${c.y}`} x={c.x} y={c.y} width={CELL} height={CELL} />)}
      </g>
      <g fill={mono ? "currentColor" : "rgb(var(--text))"} fillOpacity={mono ? 0.55 : 0.9}>
        {HORIZON.map((h, i) => <rect key={i} x={i * 2} y={24 - h * 2 - 2} width="2" height={h * 2 + 2} />)}
      </g>
    </svg>
  );
}
