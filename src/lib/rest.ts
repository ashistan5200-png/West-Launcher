/**
 * Launcher'ın dinlenme hali: oyun açıkken ya da pencere görünmezken süs animasyonları (gökyüzü, Ashi) durur;
 * ekran kartı ve işlemci oyuna kalır. `data-game` niteliğini App, oyun sürerken koyar.
 */
export const resting = () => document.hidden || document.documentElement.dataset.game === "1";

/** Dinlenme hali değişince (oyun başladı/bitti, pencere gizlendi/göründü) çağrılır */
export function onRestChange(fn: (resting: boolean) => void): () => void {
  const fire = () => fn(resting());
  const mo = new MutationObserver(fire);
  mo.observe(document.documentElement, { attributes: true, attributeFilter: ["data-game"] });
  document.addEventListener("visibilitychange", fire);
  return () => {
    mo.disconnect();
    document.removeEventListener("visibilitychange", fire);
  };
}
