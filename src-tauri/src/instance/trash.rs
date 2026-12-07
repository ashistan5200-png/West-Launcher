//! Çöp Kutusu: silinen paketler 30 gün saklanır, istenirse geri alınır.

use super::{Instance, InstanceManager};
use crate::error::{AppError, Result};
use crate::util::{dir_size, write_json_atomic};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Çöpteki bir paketin saklanma süresi (gün)
pub const KEEP_DAYS: i64 = 30;
const SIDECAR: &str = ".west-silindi.json";

#[derive(Debug, Serialize, Deserialize)]
struct Sidecar {
    deleted_at: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrashItem {
    /// Çöp Kutusu içindeki klasör adı
    pub key: String,
    pub name: String,
    pub mc_version: String,
    pub loader: String,
    pub deleted_at: i64,
    pub days_left: i64,
    pub size: u64,
}

fn now() -> i64 {
    chrono::Utc::now().timestamp()
}

impl InstanceManager<'_> {
    fn trash_entry(&self, key: &str) -> Result<PathBuf> {
        let ok = !key.is_empty() && !key.contains(['/', '\\']) && key != ".." && key != ".";
        if !ok {
            return Err(AppError::msg(crate::i18n::t("Geçersiz instance kimliği")));
        }
        let p = self.paths.trash().join(key);
        if !p.is_dir() {
            return Err(AppError::NotFound(key.to_string()));
        }
        Ok(p)
    }

    /// Paket klasörünü Çöp Kutusu'na taşır. Bir dosya başka bir program tarafından kullanılıyorsa taşıma
    /// başarısız olur ve paket olduğu gibi kalır (yarım silinmiş paket olmaz).
    pub fn move_to_trash(&self, id: &str) -> Result<()> {
        let dir = self.paths.instance_root(id);
        if !dir.starts_with(self.paths.instances()) || dir == self.paths.instances() || id.is_empty() || id.contains("..") {
            return Err(AppError::msg(crate::i18n::t("Geçersiz instance kimliği")));
        }
        if !dir.is_dir() {
            return Err(AppError::NotFound(format!("instance {id}")));
        }
        let trash = self.paths.trash();
        std::fs::create_dir_all(&trash)?;
        let base = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| id.to_string());
        let mut target = trash.join(&base);
        let mut n = 2;
        while target.exists() {
            target = trash.join(format!("{base} ({n})"));
            n += 1;
        }
        std::fs::rename(&dir, &target).map_err(|e| {
            AppError::msg(crate::i18n::t("Paket klasörü taşınamadı; başka bir program içindeki bir dosyayı kullanıyor olabilir ({0})").replace("{0}", &e.to_string()))
        })?;
        let _ = write_json_atomic(&target.join(SIDECAR), &Sidecar { deleted_at: now() });
        self.paths.unregister_folder(id);
        Ok(())
    }

    pub fn trash_list(&self) -> Vec<TrashItem> {
        let mut out = Vec::new();
        let Ok(rd) = std::fs::read_dir(self.paths.trash()) else { return out };
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_dir() {
                continue;
            }
            let deleted_at = std::fs::read(p.join(SIDECAR))
                .ok()
                .and_then(|b| serde_json::from_slice::<Sidecar>(&b).ok())
                .map(|s| s.deleted_at)
                .unwrap_or_else(|| {
                    std::fs::metadata(&p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or_else(now)
                });
            let meta = std::fs::read(p.join(crate::paths::META_DIR).join("instance.json")).ok().and_then(|b| serde_json::from_slice::<Instance>(&b).ok());
            let key = e.file_name().to_string_lossy().to_string();
            let (name, mc_version, loader) = match &meta {
                Some(i) => (i.name.clone(), i.mc_version.clone(), format!("{:?}", i.loader.kind)),
                None => (key.clone(), String::new(), String::new()),
            };
            out.push(TrashItem { key, name, mc_version, loader, deleted_at, days_left: (KEEP_DAYS - (now() - deleted_at) / 86_400).max(0), size: dir_size(&p) });
        }
        out.sort_by_key(|i| std::cmp::Reverse(i.deleted_at));
        out
    }

    /// Çöpteki paketi geri koyar. Aynı kimlik ya da klasör adı bu arada kullanıldıysa yenisi seçilir.
    pub fn trash_restore(&self, key: &str) -> Result<Instance> {
        let src = self.trash_entry(key)?;
        let meta = src.join(crate::paths::META_DIR).join("instance.json");
        let mut inst: Instance = serde_json::from_slice(&std::fs::read(&meta).map_err(|_| AppError::NotFound(key.to_string()))?)?;
        let dest = self.paths.free_folder(&inst.name);
        std::fs::create_dir_all(self.paths.instances())?;
        std::fs::rename(&src, &dest)?;
        let _ = std::fs::remove_file(dest.join(SIDECAR));
        if self.paths.instance_id_taken(&inst.id) {
            inst.id = self.unique_id(&inst.name);
            write_json_atomic(&dest.join(crate::paths::META_DIR).join("instance.json"), &inst)?;
        }
        self.paths.register_folder(&inst.id, dest);
        self.get(&inst.id)
    }

    pub fn trash_purge(&self, key: &str) -> Result<()> {
        std::fs::remove_dir_all(self.trash_entry(key)?)?;
        Ok(())
    }

    pub fn trash_empty(&self) -> Result<()> {
        for i in self.trash_list() {
            self.trash_purge(&i.key)?;
        }
        Ok(())
    }

    /// Süresi dolanları kalıcı siler (açılışta)
    pub fn trash_clean_expired(&self) -> usize {
        let mut n = 0;
        for i in self.trash_list() {
            if i.days_left == 0 && self.trash_purge(&i.key).is_ok() {
                n += 1;
            }
        }
        n
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::{Loader, LoaderKind, NewInstance};
    use crate::paths::Paths;

    fn mk(root: &std::path::Path) -> Paths {
        Paths::new(root.to_path_buf())
    }

    #[test]
    fn deleted_pack_goes_to_trash_and_comes_back() {
        let tmp = std::env::temp_dir().join(format!("west-trash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let paths = mk(&tmp);
        let mgr = InstanceManager::new(&paths);
        let inst = mgr
            .create(NewInstance { name: "Test Paket".into(), mc_version: "1.21.1".into(), loader: Loader { kind: LoaderKind::Vanilla, version: None }, icon: None, group: None })
            .unwrap();
        let game = paths.instance_game_dir(&inst.id);
        std::fs::create_dir_all(game.join("saves/Dunya")).unwrap();
        std::fs::write(game.join("saves/Dunya/level.dat"), b"x").unwrap();

        mgr.delete(&inst.id).unwrap();
        assert!(mgr.list().unwrap().is_empty());
        let items = mgr.trash_list();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "Test Paket");
        assert_eq!(items[0].days_left, KEEP_DAYS);

        let back = mgr.trash_restore(&items[0].key).unwrap();
        assert_eq!(back.id, inst.id);
        assert!(paths.instance_game_dir(&back.id).join("saves/Dunya/level.dat").is_file());
        assert!(mgr.trash_list().is_empty());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
