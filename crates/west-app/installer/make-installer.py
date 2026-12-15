#!/usr/bin/env python3
"""West Client (Rust) için Windows kurulum dosyasını üretir.

Kurulum penceresi, kısayollar, kaldırıcı kaydı ve /P /R /S bayrakları klasik sürümle birebir aynı kalsın
diye ayrı bir betik çatallanmaz. Klasik uygulamanın `tauri build --bundles nsis` çıktısındaki, Tauri'nin
doldurduğu `installer.nsi` (kaynağı src-tauri/installer/installer.nsi) alınır ve yalnızca şunlar değişir:

  * ana program west-client.exe olur (kısayollar, "Aç" düğmesi, /R ile yeniden açma, westclient:// kaydı);
  * klasik ikili (west-launcher.exe) kurulum klasörüne ayrıca kopyalanır ("Klasik sürüme geç" için);
  * kurulum ve kaldırma sırasında çalışan klasik kopya kapatılır;
  * çıktı dosyası verilen yola yazılır.

Kullanım: make-installer.py <tauri'nin ürettiği installer.nsi> <west-client.exe yolu> <çıktı .exe yolu> <yazılacak .nsi>
Sonra Tauri'nin NSIS klasöründeki makensis ile derlenir (scripts/package-rust.sh yapar)."""
import re
import sys
from pathlib import Path

MAIN_NAME = "west-client"
CLASSIC_EXE = "west-launcher.exe"


def read_text(p: Path) -> str:
    raw = p.read_bytes()
    if raw.startswith(b"\xff\xfe") or raw.startswith(b"\xfe\xff"):
        return raw.decode("utf-16").replace("\r\n", "\n")
    return raw.decode("utf-8-sig").replace("\r\n", "\n")


def replace_define(text: str, name: str, value: str) -> tuple[str, str]:
    """`!define NAME "..."` satırının değerini değiştirir; eski değeri de döndürür."""
    m = re.search(r'^!define %s "(.*)"$' % re.escape(name), text, re.M)
    if not m:
        sys.exit(f"HATA: !define {name} bulunamadı; Tauri şablonu değişmiş olabilir")
    old = m.group(1)
    text = text[: m.start()] + f'!define {name} "{value}"' + text[m.end():]
    return text, old


# Klasik kopya çalışırken dosyaları kilitler. /T kullanılmaz: güncelleyici bu kurulumu klasik uygulamanın
# alt süreci olarak başlatır, ağaç kapatılırsa kurulum da ölür.
KILL_CLASSIC = (
    "  ; West: çalışan klasik sürümü kapat (dosyaları kilitler)\n"
    "  nsExec::Exec 'taskkill /F /IM %s'\n"
    "  Pop $R9\n"
    "  Sleep 300\n"
) % CLASSIC_EXE

COPY_CLASSIC = (
    "  ; West: klasik sürümün ikilisi (Ayarlar > Klasik sürüme geç). Eski ana ikili silindikten sonra kopyalanır.\n"
    '  File "/oname=%s" "${CLASSICBINARYSRCPATH}"\n' % CLASSIC_EXE
)


def main() -> None:
    if len(sys.argv) != 5:
        sys.exit(__doc__)
    src, client_exe, out_exe, dest = map(Path, sys.argv[1:])
    t = read_text(src)

    t, classic_src = replace_define(t, "MAINBINARYSRCPATH", str(client_exe))
    if not classic_src.lower().endswith(CLASSIC_EXE):
        sys.exit(f"HATA: beklenen klasik ikili {CLASSIC_EXE}, bulunan {classic_src}")
    t = t.replace('!define MAINBINARYSRCPATH', f'!define CLASSICBINARYSRCPATH "{classic_src}"\n!define MAINBINARYSRCPATH', 1)
    t, _ = replace_define(t, "MAINBINARYNAME", MAIN_NAME)
    t, _ = replace_define(t, "OUTFILE", str(out_exe))

    # Kurulum: çalışan klasik kopyayı kapat (ana ikilinin kopyalanmasından önce)
    marker = '  File "${MAINBINARYSRCPATH}"\n'
    if t.count(marker) != 1:
        sys.exit("HATA: ana ikili kopyalama satırı bulunamadı")
    t = t.replace(marker, KILL_CLASSIC + marker)

    # Kurulum: klasik ikiliyi kopyala. MainBinaryName geçişi (eski west-launcher.exe'yi siler) ondan önce
    # çalışır; bu yüzden kopyalama kurulum sonrası kancasının hemen önüne konur.
    post = "  !ifmacrodef NSIS_HOOK_POSTINSTALL\n"
    if t.count(post) != 1:
        sys.exit("HATA: NSIS_HOOK_POSTINSTALL noktası bulunamadı")
    t = t.replace(post, COPY_CLASSIC + post)

    # Kaldırma: klasik ikiliyi de sil, çalışıyorsa kapat
    uninst_main = '  Delete "$INSTDIR\\${MAINBINARYNAME}.exe"\n'
    if t.count(uninst_main) != 1:
        sys.exit("HATA: kaldırıcıdaki ana ikili silme satırı bulunamadı")
    t = t.replace(uninst_main, KILL_CLASSIC + uninst_main + '  Delete "$INSTDIR\\%s"\n' % CLASSIC_EXE)

    # Tauri'nin yazdığı gibi UTF-16 (BOM'lu)
    dest.write_bytes(b"\xff\xfe" + t.replace("\n", "\r\n").encode("utf-16-le"))
    print(f"{dest} written (main: {MAIN_NAME}.exe, classic: {CLASSIC_EXE}, out: {out_exe})".encode("ascii", "replace").decode())


if __name__ == "__main__":
    main()
