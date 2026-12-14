import mark from "@/assets/west-mark.svg";

/**
 * West Client logosu ("Batan güneş"): gün batımı gökyüzü zeminli yuvarlak karonun içinde, basamaklı
 * voxel ufkun ardında alçalan piksel güneş. Uygulama ikonuyla (src-tauri/icons/source/west-icon.svg) aynı çizim.
 */
export function Logo({ size = 18 }: { size?: number }) {
  return <img src={mark} width={size} height={size} alt="" aria-hidden="true" draggable={false} style={{ display: "block", flex: "none" }} />;
}
