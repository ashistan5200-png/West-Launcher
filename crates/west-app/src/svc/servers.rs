//! Services (servers)

use crate::i18n::tr;
use super::Services;

impl Services {
    /// Sunucuya en son oynanan pakette katıl
    pub fn join_server(&self, addr: String) {
        let paths = &self.state.paths;
        let mut list = west_core::instance::InstanceManager::new(paths).list().unwrap_or_default();
        list.retain(|i| !i.is_template);
        list.sort_by(|a, b| b.last_played.cmp(&a.last_played));
        match list.first() {
            Some(i) => self.launch(i.id.clone(), Some(addr)),
            None => {
                let _ = self.ui.upgrade_in_event_loop(|a| a.set_status(tr("Önce bir instance oluştur.").into()));
            }
        }
    }

    pub fn spawn_servers(&self) {
        static SRV_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let my = SRV_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let list = west_core::features::server_list(&state.http).await;
            let rows: Vec<crate::servers::Row> = list
                .into_iter()
                .filter(|s| s.java != Some(false))
                .map(|s| crate::servers::Row { name: s.name, address: s.address, desc: s.desc, region: s.region, tags: s.tags.join(" "), ..Default::default() })
                .collect();
            *crate::servers::ROWS.lock().unwrap() = rows.clone();
            let u = ui.clone();
            let _ = u.upgrade_in_event_loop(|a| crate::servers::push(&a));
            let next = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let rows = std::sync::Arc::new(rows);
            let mut workers = Vec::new();
            for _ in 0..4 {
                let (next, rows, ui) = (next.clone(), rows.clone(), ui.clone());
                workers.push(tokio::spawn(async move {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= rows.len() {
                            break;
                        }
                        if SRV_GEN.load(std::sync::atomic::Ordering::SeqCst) != my {
                            break;
                        }
                        let addr = rows[i].address.clone();
                        let res = west_core::features::probe(&addr).await;
                        if SRV_GEN.load(std::sync::atomic::Ordering::SeqCst) != my {
                            break;
                        }
                        {
                            let mut g = crate::servers::ROWS.lock().unwrap();
                            if let Some(r) = g.iter_mut().find(|r| r.address == addr) {
                                match &res {
                                    Ok(p) => {
                                        r.state = 1;
                                        r.online = p.online;
                                        r.max = p.max;
                                        r.ping = p.ping_ms;
                                        r.version = p.mc_version.clone().unwrap_or_else(|| p.version_name.clone());
                                        r.motd = p.motd.clone();
                                    }
                                    Err(_) => r.state = 2,
                                }
                            }
                        }
                        let _ = ui.upgrade_in_event_loop(|a| crate::servers::push(&a));
                    }
                }));
            }
            for w in workers {
                let _ = w.await;
            }
        });
    }
}
