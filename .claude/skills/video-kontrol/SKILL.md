---
name: video-kontrol
description: West Client'ın TikTok, Reels ve Shorts videolarını hazırlarken ya da kullanıcının attığı bir kaydı incelerken kullan. Videoyu izler ve dinler (kareler, kesmeler, konuşma, ses düzeyi, ritim) ve araştırmaya dayalı kurgu kurallarıyla karşılaştırır.
---

# Video hazırlama ve kontrol

## İzle ve dinle

```bash
pip install faster-whisper librosa soundfile pillow matplotlib   # ffmpeg de gerekir
python .claude/skills/video-kontrol/izle.py video.mp4 /gecici/klasor
```

Sonra üçüne de bak: `rapor.txt` (sayılar ve duyulan metin), `kareler.jpg` (ilk 3 saniye sık), `ses.png`. Kullanıcıdan gelen kayıtta önce bunu çalıştır; iyi anların saniyesini buradan seç. Bitmiş videoyu göndermeden önce yine çalıştır.

Sınırlar: kareler örneklemedir, hızlı bir anı görmek için o saniyenin karelerini ayrıca çıkar. Duyulan metin yanlış çıkarsa önce telaffuzdan şüphelen: yazılım anlamıyorsa izleyici de zorlanır. Müziğin "güzel" olup olmadığını araç söylemez.

## Teslimden önce geçmesi gerekenler

- 1080x1920, en az 30 fps, -16 ile -13 LUFS arası, tepe -1 dB'nin altında.
- İlk karede gerçek Minecraft görüntüsü ve okunur tek cümle var. Boş gökyüzü, logo ya da menüyle açılmaz.
- Görüntünün en az üçte ikisi oyun içi. Launcher penceresi yalnızca iş yaparken, yakınlaştırılmış görünür.
- 1,5 saniyeden uzun donuk görüntü yok; her 1,5-3 saniyede bir kesme, yakınlaşma ya da yeni olay.
- Konuşma 0,5 saniye içinde başlar, 3-4 kelime/sn, 0,7 saniyeden uzun boşluk yok.
- Altyazı 1-3 kelime, kalın, beyaz, siyah kenarlı, kadrajın ortasına yakın; vurgu kelimesi turuncu.
- Yazı ve yüz güvenli alanda: üstten 220, alttan 400, sağdan 130, soldan 60 piksel boş.
- Logo ve adres en fazla son 1,5 saniye. Son kare ilk kareye bağlanabiliyorsa döngü yap.
- Başka uygulamanın filigranı yok (Instagram öne çıkarmıyor). Oyunun kendi müziği fona konmaz.

## Araştırma (1 Ocak 2027, YouTube Shorts)

Rakiplerin kanallarındaki en çok izlenenler tek bir özelliği gösterenler: Lunar "The best way to play Minecraft" 5,5 Mn (8 sn), "Best way to install Mods" 2,3 Mn (8 sn), "Did you know about this feature?" 1,1 Mn; Feather "Customize your sword & shield" 1,2 Mn, "Mods That Make You Better" 823 B, "Installing Mods Has Never Been Easier" 547 B. Aylık özet ve duyuru videoları listelerin başında yok.

Kalıplar:
1. **Şaka şablonu (8 sn):** kesilmiş komik kişi/hayvan + üstte tek cümle + arkada sıradan menü; son anda bizim menüye geçiş. Yalnızca kendi çizdiğimiz ya da lisanslı görsellerle.
2. **Skeç (15-25 sn):** "ARKADAŞIMIN KULLANDIĞI MINECRAFT LAUNCHERİ:" (Türkçe, 2,2 Mn, 24 sn). Üstte sabit başlık, tek çekim oyun görüntüsü, iki kişi konuşuyor, kelime kelime altyazı.
3. **Ters köşe liste (20-25 sn):** "5 Reasons you SHOULDN'T download..." Her cümle şikâyet gibi görünen bir övgü; yaklaşık 4 kelime/sn.
4. **Tek özellik, önce/sonra (15-20 sn):** karakter kameraya bakar, sorar, ekranda "önce", sonra "sonra", yakınlaşmış ayar.
5. **Mod listesi:** üstte küçük mod kartı, altta etkisi; en büyük sayılar burada (27-48 Mn, mod derleme kanalları).

"I made my own client" videoları tek başına tutmuyor (83-1.500 izlenme). Küçük Türkçe client tanıtımları 5-225 izlenmede: hepsi launcher penceresi ya da duran karakterle açılıyor.

Uzunluk: 916 bin Shorts'luk bir incelemede 46-60 sn olanlar 21-30 sn olanlardan %15 daha sık büyük başarı oluyor (ilişki, neden değil). Ama doldurma: fikir 8 saniyelikse video 8 saniyedir.

YouTube bu ortamda video oynatmaz ("bot değilsin"); aşmaya çalışma. Kapak ve ara kareler herkese açık: `https://i.ytimg.com/vi/<id>/{frame0,hq1,hq2,hq3}.jpg`. Belirli bir videoyu incelemek gerekirse kullanıcı ekran kaydını atar.
