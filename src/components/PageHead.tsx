import type { ReactNode } from "react";

/** Her sayfanın üstündeki başlık: küçük üst yazı, büyük başlık, alt açıklama ve sağda eylemler. */
export function PageHead({ eyebrow, title, sub, children }: { eyebrow?: ReactNode; title: ReactNode; sub?: ReactNode; children?: ReactNode }) {
  return (
    <header className="ux-head">
      <div className="ux-head-text">
        {eyebrow && <span className="ux-eyebrow">{eyebrow}</span>}
        <h1 className="ux-h1">{title}</h1>
        {sub && <p className="ux-sub">{sub}</p>}
      </div>
      {children && <div className="ux-head-actions">{children}</div>}
    </header>
  );
}
