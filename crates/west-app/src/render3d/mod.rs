//! Yazılım 3B çizici: CPU üzerinde dokulu dörtgen (quad) çizer; Slint'te `Image::from_rgba8` ile gösterilir.
//! Başsız (headless) yazılım çiziciyle de aynı çalıştığı için ekran görüntüleriyle doğrulanır.
//!
//! # Ashi paketi için API (C1 kilometre taşı)
//!
//! ```ignore
//! use crate::render3d::{Camera, Frame, Scene, Shadow, Texture, render, render_ids, unpack_id};
//! use crate::render3d::mesh::{Cuboid, Mesh, Quad, FACE_FRONT};
//! use crate::skin3d::player::{self, Options};
//! use crate::skin3d::anim::{self, Anim, Pose};
//!
//! // 1) Doku: 64×64 RGBA (legacy 64×32 için `skin3d::upgrade_legacy` kullan)
//! let tex = Texture::from_rgba(64, 64, rgba_bytes);
//! // 2) Oyuncu geometrisi (dünya uzayında, ayak y=0, birim = 1 doku pikseli, ön yüz +Z)
//! let pose = anim::pose(Anim::Wave, t);                 // ya da kendi `Pose` değerlerin
//! let mut quads = player::build(&Options::new(false), &pose);
//! // 3) Ek parçalar (elma, büyüteç...): küçük kutular, 1×1 dokulu ayrı Texture (tex = 1)
//! quads.extend(Cuboid::new(center, size).uv(0.0, 0.0, 1.0, 1.0, 1.0).tex(1).quads());
//! // 4) Kamera: yörünge. yaw=0 öne bakar; dist ~ 80 tüm oyuncuyu sığdırır
//! let cam = Camera { yaw: 0.5, pitch: 0.12, dist: 80.0, ..Camera::default() };
//! // 5) Çiz: w×h piksel, ss = süper örnekleme (1 ya da 2)
//! let scene = Scene { quads: &quads, textures: &[tex, prop_tex], camera: cam, shadow: Some(Shadow::default()), alpha_cut: 128 };
//! let frame: Frame = render(&scene, 360, 480, 2);
//! // frame.rgba: düz alfa RGBA (arka plan saydam), frame.ids: seçim tamponu, frame.depth: 1/w
//! // 6) Slint: slint::Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&frame.rgba, w, h))
//! // 7) Seçim: `unpack_id(frame.ids[y*w + x])` -> Some(Pick { part, face, layer, x, y }) (x,y: doku pikseli)
//! ```
//!
//! Dörtgenler dünya uzayındadır; poz uygulama ve eklem dönüşü çağıranın işidir (`skin3d::player::build` yapar).
//! Arka yüz ayıklama vardır (kutular kapalı); alfa testi `alpha_cut` altındaki dokuyu atar.

pub mod camera;
pub mod mesh;
pub mod raster;

pub use camera::Camera;
#[allow(unused_imports)]
pub use mesh::{Cuboid, Mesh, Quad};
#[allow(unused_imports)]
pub use raster::{pack_id, render, render_ids, unpack_id, Frame, Pick, Scene, Shadow, Texture};
