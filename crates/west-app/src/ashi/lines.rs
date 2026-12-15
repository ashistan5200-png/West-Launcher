//! Ashi'nin sözleri ve çökme nedenlerinin açıklamaları (`src/lib/ashi.ts` ve `AshiSolver.tsx` portu).
//! Her cümle `tr("…")` ile çevrilir; dizi yerine `match` kullanılır ki çeviri anahtarları taranabilsin.

use crate::i18n::{tr, trf};
use west_core::crash::analyze::Cause;

/// Rastgele bir sayıyı (tohum) 0..n aralığına indirir
fn ix(seed: usize, n: usize) -> usize {
    seed % n
}

// ───────── köşe maskotu ─────────
pub fn pet_line(seed: usize) -> String {
    match ix(seed, 5) {
        0 => tr("Merhaba!"),
        1 => tr("Beni istediğin kenara oturtabilirsin."),
        2 => tr("Bir altın elma fena olmazdı."),
        3 => tr("Oyna'ya basmayı unutma!"),
        _ => tr("Buradan manzara güzel."),
    }
}

pub fn ouch_line(seed: usize) -> String {
    match ix(seed, 3) {
        0 => tr("Ah!"),
        1 => tr("Auu!"),
        _ => tr("Kafam!"),
    }
}

pub fn hold_line(seed: usize) -> String {
    match ix(seed, 4) {
        0 => tr("Bırak beni!"),
        1 => tr("Yeter ama!"),
        2 => tr("İndir beni!"),
        _ => tr("Bıraaak!"),
    }
}

// ───────── suçlu avı ─────────
pub fn offer(name: &str, seed: usize) -> String {
    match ix(seed, 3) {
        0 => trf("{0} çöktü gibi görünüyor. İstersen suçlu modu ben bulayım?", &[&name]),
        1 => trf("Ah, {0} yere düştü. İzini sürüp hangi modun yaptığını bulabilirim!", &[&name]),
        _ => trf("{0} yine mi? Bana biraz zaman ver, suçluyu yakalarım.", &[&name]),
    }
}

pub fn baseline(seed: usize) -> String {
    match ix(seed, 2) {
        0 => tr("Önce çökmeyi kendi gözümle göreyim, tüm modlar açık deniyorum…"),
        _ => tr("İlk iş: olay yerini incelemek. Her şey açıkken bir deneme yapıyorum."),
    }
}

pub fn testing(seed: usize) -> String {
    match ix(seed, 5) {
        0 => tr("Modların yarısını uyuttum, bakalım oyun ayakta kalacak mı…"),
        1 => tr("Haritayı ikiye böldüm, şimdi bu yarıyı arıyorum."),
        2 => tr("İz tazeleniyor… şu grubu deniyorum."),
        3 => tr("Pusula bu tarafı gösteriyor, bir tur daha!"),
        _ => tr("Şüpheliler azaldıkça kalbim hızlanıyor. Deneme başladı."),
    }
}

pub fn verify(seed: usize) -> String {
    match ix(seed, 2) {
        0 => tr("Sanırım buldum! Emin olmak için son bir kez deniyorum…"),
        _ => tr("Şüpheliyi köşeye sıkıştırdım. Doğrulama turu!"),
    }
}

pub fn crashed(seed: usize) -> String {
    match ix(seed, 3) {
        0 => tr("Bonk! Yine çöktü — demek ki suçlu bu grupta."),
        1 => tr("Yakaladım bir çöküş! Şüpheliler bu tarafta."),
        _ => tr("Çöktü! Güzel, bu iz doğru yolda olduğumuzu söylüyor."),
    }
}

pub fn survived(seed: usize) -> String {
    match ix(seed, 3) {
        0 => tr("Oyun ayakta kaldı, bu grup masum. Diğer tarafa geçiyorum."),
        1 => tr("Sorunsuz açıldı! Suçlu burada değil."),
        _ => tr("Temiz. Bu modları şüpheli listesinden siliyorum."),
    }
}

pub fn other(seed: usize) -> String {
    match ix(seed, 2) {
        0 => tr("Bu sefer başka bir hata çıktı; bir mod ötekine gizlice bağlı. Diğer yarıyı deniyorum."),
        _ => tr("Farklı bir çökme — bu iz yanıltıcı, sayıma katmıyorum."),
    }
}

pub fn culprit(n: usize) -> String {
    if n == 1 {
        tr("Buldum! Suçlu bu:")
    } else {
        tr("Buldum! Bu modlar birlikte suçlu:")
    }
}

pub fn combination() -> String {
    tr("Tek bir suçlu yok; çökme birkaç modun bir arada olmasından çıkıyor. En güçlü şüpheliler şunlar:")
}

pub fn library_culprit() -> String {
    tr("Sorun bir kütüphanede görünüyor. Kütüphaneyi kapatmak ona bağlı modları da bozar; önce güncellemeni öneririm.")
}

pub fn dependency() -> String {
    tr("Oyun bir bağımlılık hatasıyla hiç açılmıyor; avlanmaya gerek yok. Mod yükleyicinin söylediği şu:")
}

pub fn not_reproduced() -> String {
    tr("Tüm modlar açıkken denedim ama oyun çökmedi. Çökme rastgele olabilir ya da dünyaya girince oluyor olabilir.")
}

pub fn cancelled() -> String {
    tr("Peki, avı bıraktım. Bütün modlarını eskisi gibi geri açtım.")
}

pub fn error() -> String {
    tr("Bir şeyler ters gitti, avı durdurdum. Modların eski haline döndü:")
}

// ───────── çökme çözücü ─────────
/// (başlık, neden, öneri)
pub fn cause_text(c: &Cause) -> (String, String, String) {
    match c {
        Cause::BadResourcePath => (
            tr("Geçersiz dosya adı"),
            tr("Bir mod, adında Minecraft'ın kabul etmediği bir karakter (Türkçe harf, büyük harf ya da boşluk) olan bir dosya kullanmaya çalışmış. Bu modun kendi hatası; senin bir şey yanlış yapmadın."),
            tr("Modun yeni bir sürümü varsa güncelle; yoksa modu kapat ve geliştiricisine bildir."),
        ),
        Cause::OutOfMemory => (
            tr("Bellek yetmedi"),
            tr("Oyuna ayrılan bellek (RAM) doldu. Çok modlu paketlerde ve yüksek görüş mesafesinde olur."),
            tr("Instance ayarlarından belleği artır (çok modlu paketlerde 6–8 GB önerilir) ya da görüş mesafesini düşür."),
        ),
        Cause::MixinFailed => (
            tr("Mod bu sürümle ya da başka bir modla uyumsuz"),
            tr("Bir mod, oyunun kodunu değiştirmeye çalışırken başarısız oldu. Genelde mod bu Minecraft sürümü için değildir ya da başka bir modla çakışır."),
            tr("Modu güncelle; düzelmezse kapat."),
        ),
        Cause::MissingClass => (
            tr("Eksik bir parça var"),
            tr("Bir mod, yüklü olmayan başka bir modun ya da kütüphanenin kodunu arıyor."),
            tr("Eksik bağımlılığı kur ya da modları güncelle. İçerik sekmesindeki \"Tümünü güncelle\" çoğu zaman çözer."),
        ),
        Cause::MissingDependency => (
            tr("Eksik ya da uyumsuz bağımlılık"),
            tr("Mod yükleyici, bazı modların istediği başka modları bulamadı ya da sürümleri uymuyor."),
            tr("Aşağıda istenenleri Keşfet'ten kur ya da uyumsuz modu kaldır."),
        ),
        Cause::JavaVersion => (
            tr("Yanlış Java sürümü"),
            tr("Bir mod, kullanılan Java'dan daha yeni bir Java ile derlenmiş."),
            tr("Instance ayarlarında Java yolunu boşalt; West Client doğru Java'yı kendisi indirir."),
        ),
        Cause::Graphics => (
            tr("Ekran kartı / sürücü sorunu"),
            tr("Oyun, ekran kartıyla konuşurken hata aldı. Genelde eski bir sürücü ya da shader/grafik modu yüzünden olur."),
            tr("Ekran kartı sürücünü güncelle; shader veya grafik modu kullanıyorsan onu kapatıp dene."),
        ),
        Cause::DuplicateMod => (
            tr("Aynı mod iki kez yüklü"),
            tr("mods klasöründe aynı modun iki farklı dosyası var."),
            tr("İçerik sekmesinde kopyalardan birini kaldır."),
        ),
        Cause::Unknown => (
            tr("Beklenmeyen hata"),
            tr("Oyun beklenmedik bir hatayla kapandı."),
            tr("Aşağıdaki suçlu modu güncellemeyi ya da kapatmayı dene."),
        ),
    }
}

pub fn via_tag(via: Option<&str>) -> String {
    match via {
        Some("mixin") => tr("Oyun kodunu değiştiren mod"),
        Some("loader") => tr("Yükleyici bildirdi"),
        _ => tr("Çökme anında çalışıyordu"),
    }
}

/// Ashi'nin çözücü başındaki cümlesi
pub fn solver_line(has_report: bool, culprit: Option<(&str, bool)>) -> String {
    if !has_report {
        return tr("Bu çökme için bir rapor bulamadım.");
    }
    match culprit {
        Some((_, true)) => tr("İz West Companion'a çıkıyor; yani hata bizde. Kusura bakma!"),
        Some((name, false)) => trf("Buldum! Çökme anında çalışan kod {0} moduna ait.", &[&name]),
        None => tr("Suçlu modu kesin bulamadım ama nedeni belli."),
    }
}
