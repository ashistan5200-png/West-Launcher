//! macOS: `westclient://` bağlantıları AppleEvent (`kAEGetURL`) ile gelir. Bu ortamda derlenip denenmedi.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{declare_class, msg_send, msg_send_id, mutability, sel, ClassType, DeclaredClass};
use objc2_foundation::{NSAppleEventDescriptor, NSString};
use std::sync::Mutex;

type Cb = Box<dyn Fn(String) + Send>;

struct Queue {
    cb: Option<Cb>,
    pending: Vec<String>,
}

static QUEUE: Mutex<Queue> = Mutex::new(Queue { cb: None, pending: Vec::new() });

/// `'GURL'`
const GURL: u32 = 0x4755_524C;
/// `'----'` (olayın doğrudan nesnesi)
const DIRECT: u32 = 0x2D2D_2D2D;

declare_class!(
    struct UrlHandler;

    unsafe impl ClassType for UrlHandler {
        type Super = NSObject;
        type Mutability = mutability::InteriorMutable;
        const NAME: &'static str = "WestUrlHandler";
    }

    impl DeclaredClass for UrlHandler {
        type Ivars = ();
    }

    unsafe impl UrlHandler {
        #[method(handleGetURL:withReplyEvent:)]
        fn handle_get_url(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
            let d: Option<Retained<NSAppleEventDescriptor>> = unsafe { msg_send_id![event, paramDescriptorForKeyword: DIRECT] };
            let s = d.and_then(|d| unsafe { d.stringValue() }).map(|s| s.to_string());
            if let Some(url) = s {
                deliver(url);
            }
        }
    }
);

fn deliver(url: String) {
    let mut q = QUEUE.lock().unwrap();
    match &q.cb {
        Some(cb) => cb(url),
        None => q.pending.push(url),
    }
}

/// Olay döngüsü başlamadan önce, ana iş parçacığında çağrılır; uygulama hazır olana kadar bağlantılar kuyrukta bekler
pub fn install_url_handler() {
    unsafe {
        let this = UrlHandler::alloc().set_ivars(());
        let handler: Retained<UrlHandler> = msg_send_id![super(this), init];
        let mgr: Retained<AnyObject> = msg_send_id![objc2::class!(NSAppleEventManager), sharedAppleEventManager];
        let _: () = msg_send![&*mgr, setEventHandler: &*handler, andSelector: sel!(handleGetURL:withReplyEvent:), forEventClass: GURL, andEventID: GURL];
        // işleyici uygulama boyunca yaşamalı
        std::mem::forget(handler);
    }
}

/// Uygulama hazır: bekleyen bağlantıları ve sonrakileri `cb`'ye ver
pub fn set_ready(cb: impl Fn(String) + Send + 'static) {
    let mut q = QUEUE.lock().unwrap();
    for u in std::mem::take(&mut q.pending) {
        cb(u);
    }
    q.cb = Some(Box::new(cb));
}

#[allow(dead_code)]
fn _unused(_: &NSString) {}
