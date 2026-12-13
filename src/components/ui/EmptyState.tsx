import clsx from "clsx";
import type { ReactNode } from "react";

/** Boş ya da hatalı liste durumu: simge, kısa başlık, bir cümle açıklama ve (varsa) tek eylem */
export function EmptyState({ icon, title, children, action, error }: { icon?: ReactNode; title?: ReactNode; children?: ReactNode; action?: ReactNode; error?: boolean }) {
  return (
    <div className={clsx("rota-empty-box", error && "err")} role={error ? "alert" : undefined}>
      {icon}
      {title && <strong>{title}</strong>}
      {children && <span>{children}</span>}
      {action}
    </div>
  );
}
