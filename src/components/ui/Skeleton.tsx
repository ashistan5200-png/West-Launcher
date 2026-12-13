import clsx from "clsx";
import type { CSSProperties } from "react";

/** Yükleniyor yer tutucusu: içerik gelince yerini aynı boyuttaki gerçek içerik alır (zıplama yok) */
export function Sk({ w, h, r, className, style }: { w?: number | string; h?: number | string; r?: number | string; className?: string; style?: CSSProperties }) {
  return <i aria-hidden className={clsx("sk", className)} style={{ width: w, height: h, borderRadius: r, ...style }} />;
}

/** Alt alta n satırlık liste yer tutucusu */
export function SkRows({ n = 3, h = 34 }: { n?: number; h?: number }) {
  return (
    <div className="sk-rows" aria-hidden>
      {Array.from({ length: n }, (_, i) => <Sk key={i} h={h} r={8} />)}
    </div>
  );
}
