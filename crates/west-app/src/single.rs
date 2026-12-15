//! Tek örnek: ikinci başlatma birincisine iletilir (Paket A doldurur).

pub enum Claim {
    /// Bu süreç birincil örnek
    Primary,
    /// İstek birincil örneğe iletildi; çıkılmalı
    Forwarded,
}

/// Birincil örneği talep eder; varsa urls'i ona yollar
pub fn claim_or_forward(_urls: &[String]) -> Claim {
    Claim::Primary
}
