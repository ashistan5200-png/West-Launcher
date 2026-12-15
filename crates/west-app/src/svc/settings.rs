//! Services (settings): Ayarlar sayfasının ağ ve disk işleri; sonuçlar arayüz iş parçacığında `crate::settings` işlevlerine döner.

use super::Services;
use crate::SettingsState;
use slint::ComponentHandle as _;
use west_core::commands::{cloud, instance as inst, java, security, settings as cs};

impl Services {
    /// Kurulu Java sürümlerini tarar
    pub fn load_java(&self) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let list = java::list_java(state).await.unwrap_or_default();
            let _ = ui.upgrade_in_event_loop(move |a| crate::settings::got_java(&a, list));
        });
    }

    /// Java çalışma ortamı indirir; bitince listeyi yeniler
    pub fn install_java(&self, major: u32) {
        let (state, app, ui) = (self.state, self.app.clone(), self.ui.clone());
        self.rt.spawn(async move {
            let res = java::install_java(app, state, major).await;
            let list = java::list_java(state).await.unwrap_or_default();
            let _ = ui.upgrade_in_event_loop(move |a| {
                crate::settings::got_java(&a, list);
                match res {
                    Ok(_) => crate::ui_util::toast(&a, "ok", &crate::i18n::trf("Java {0} kuruldu", &[&major])),
                    Err(e) => crate::ui_util::toast(&a, "error", &e.to_string()),
                }
            });
        });
    }

    /// İndirme önbelleği ve depolama dökümü
    pub fn load_storage(&self) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let cache = cs::cache_size(state).await.unwrap_or(0);
            let rep = cs::storage_report(state).await.ok();
            let _ = ui.upgrade_in_event_loop(move |a| {
                let st = rep.map(|r| crate::settings::Storage {
                    total: r.total,
                    areas: r.areas.into_iter().map(|x| (x.key, x.size)).collect(),
                    packs: r.packs.into_iter().map(|p| (p.name, p.size)).collect(),
                });
                crate::settings::got_storage(&a, cache, st);
            });
        });
    }

    pub fn clear_cache(&self) {
        let (state, ui) = (self.state, self.ui.clone());
        let me = self.clone();
        self.rt.spawn(async move {
            let ok = cs::clear_cache(state).await.is_ok();
            let _ = ui.upgrade_in_event_loop(move |a| {
                crate::ui_util::toast(&a, if ok { "ok" } else { "error" }, &crate::i18n::tr(if ok { "Önbellek temizlendi" } else { "Önbellek temizlenemedi" }));
            });
            me.load_storage();
        });
    }

    /// CurseForge anahtarı kayıtlı mı
    pub fn cf_key_set(&self) -> bool {
        security::secret_status(self.state).curseforge
    }

    /// Boş değer anahtarı siler
    pub fn set_curseforge(&self, value: String) -> bool {
        security::set_secret(self.state, "curseforge".into(), value).map(|s| s.curseforge).unwrap_or(false)
    }

    pub fn reset_settings(&self) -> Result<west_core::settings::Settings, String> {
        cs::reset_settings(self.state).map_err(|e| e.to_string())
    }

    /// En son oynanan paket: ortak ayarlar buradan eşitlenir
    pub fn last_played(&self) -> Option<(String, String)> {
        let mut list: Vec<_> = west_core::instance::InstanceManager::new(&self.state.paths).list().ok()?.into_iter().filter(|i| !i.is_template).collect();
        list.sort_by_key(|i| std::cmp::Reverse(i.last_played));
        list.into_iter().next().map(|i| (i.id, i.name))
    }

    pub fn instance_count(&self) -> usize {
        west_core::instance::InstanceManager::new(&self.state.paths).list().map(|l| l.iter().filter(|i| !i.is_template).count()).unwrap_or(0)
    }

    /// Seçili ayar gruplarını `from` paketinden bütün paketlere kopyalar
    pub fn copy_options(&self, from: String, groups: Vec<String>) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn_blocking(move || {
            let res = inst::copy_game_options(state, from, vec![], groups);
            let _ = ui.upgrade_in_event_loop(move |a| match res {
                Ok(n) => crate::ui_util::toast(&a, "ok", &crate::i18n::trf("{0} pakete uygulandı", &[&n])),
                Err(e) => crate::ui_util::toast(&a, "error", &e.to_string()),
            });
        });
    }

    /// West hesabı durumunu okur
    pub fn load_west(&self) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let st = cloud::west_status(state).await;
            let _ = ui.upgrade_in_event_loop(move |a| {
                let s = a.global::<SettingsState>();
                match st {
                    Ok(st) if !st.configured => s.set_west_state(3),
                    Ok(st) => match st.account {
                        Some(acc) => {
                            s.set_west_user(acc.username.into());
                            s.set_west_email(acc.email.into());
                            s.set_west_state(2);
                        }
                        None => s.set_west_state(1),
                    },
                    Err(_) => s.set_west_state(1),
                }
            });
        });
    }

    pub fn west_login(&self, email: String, password: String) {
        let (state, ui) = (self.state, self.ui.clone());
        let _ = ui.upgrade_in_event_loop(|a| {
            let s = a.global::<SettingsState>();
            s.set_west_busy(true);
            s.set_west_msg("".into());
        });
        let me = self.clone();
        self.rt.spawn(async move {
            let res = cloud::west_login(state, email, password).await;
            let _ = ui.upgrade_in_event_loop(move |a| {
                let s = a.global::<SettingsState>();
                s.set_west_busy(false);
                match res {
                    Ok(_) => {
                        s.set_west_pass_in("".into());
                        s.set_west_msg("".into());
                    }
                    Err(e) => s.set_west_msg(e.to_string().into()),
                }
            });
            me.load_west();
        });
    }

    pub fn west_logout(&self) {
        let (state, ui) = (self.state, self.ui.clone());
        let me = self.clone();
        self.rt.spawn(async move {
            let _ = cloud::west_logout(state).await;
            let _ = ui.upgrade_in_event_loop(|a| a.global::<SettingsState>().set_west_msg("".into()));
            me.load_west();
        });
    }
}

/// Launcher kilidi
impl Services {
    pub fn lock_set(&self) -> bool {
        security::lock_status(self.state).has_password
    }

    /// `None` ya da boş: kilidi kaldırır. Dönüş: kilit açık mı
    pub fn set_launcher_password(&self, password: Option<String>) -> Result<bool, String> {
        security::set_launcher_password(self.state, password).map(|s| s.has_password).map_err(|e| e.to_string())
    }

    /// Şifreyi arka planda doğrular (Argon2 yavaştır); sonuç arayüz iş parçacığında `done`'a gelir
    pub fn verify_launcher_password(&self, password: String, done: impl FnOnce(&crate::App, bool) + Send + 'static) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let ok = security::verify_launcher_password(state, password).await.unwrap_or(false);
            let _ = ui.upgrade_in_event_loop(move |a| done(&a, ok));
        });
    }

    /// "Şifremi unuttum": kilidi ve kayıtlı hesapları siler
    pub fn reset_launcher_lock(&self) -> Result<(), String> {
        security::reset_launcher_lock(self.state).map_err(|e| e.to_string())
    }
}
