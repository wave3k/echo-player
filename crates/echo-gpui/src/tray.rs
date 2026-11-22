//! L'icône dans la barre du système (StatusNotifierItem) : lecture, suivant, précédent,
//! retour à la fenêtre et sortie. (Fermer la fenêtre dans la barre n'est pas possible : GPUI 0.2.2
//! arrête tout dès que la dernière fenêtre se ferme, et ne sait pas la cacher.)

use echo_core::player::Player;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::StandardItem;
use ksni::{MenuItem, Tray};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct EchoTray {
    player: Option<Arc<Player>>,
    raise: Arc<AtomicBool>,
    quit: Arc<AtomicBool>,
}

impl Tray for EchoTray {
    fn id(&self) -> String {
        "groove".into()
    }

    fn title(&self) -> String {
        "Groove".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        // L'icône de l'app, générée depuis le SVG (packaging/make-icons.sh).
        let bytes = include_bytes!("../../../packaging/icons/groove-32.png");
        let Ok(img) = image::load_from_memory(bytes) else { return Vec::new() };
        let rgba = img.to_rgba8();
        // Le protocole veut de l'ARGB, octets dans l'ordre réseau.
        let data: Vec<u8> = rgba.pixels().flat_map(|p| [p[3], p[0], p[1], p[2]]).collect();
        vec![ksni::Icon { width: rgba.width() as i32, height: rgba.height() as i32, data }]
    }

    /// Clic sur l'icône : la fenêtre revient.
    fn activate(&mut self, _x: i32, _y: i32) {
        self.raise.store(true, Ordering::SeqCst);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let control = |label: &str, action: &'static str| {
            StandardItem {
                label: label.into(),
                activate: Box::new(move |t: &mut EchoTray| {
                    if let Some(p) = &t.player {
                        p.media_control(action);
                    }
                }),
                ..Default::default()
            }
            .into()
        };
        vec![
            StandardItem { label: "Show Groove".into(), activate: Box::new(|t: &mut EchoTray| t.raise.store(true, Ordering::SeqCst)), ..Default::default() }.into(),
            MenuItem::Separator,
            control("Play / pause", "toggle"),
            control("Next", "next"),
            control("Previous", "previous"),
            MenuItem::Separator,
            StandardItem { label: "Quit (Ctrl+Shift+Q)".into(), activate: Box::new(|t: &mut EchoTray| t.quit.store(true, Ordering::SeqCst)), ..Default::default() }.into(),
        ]
    }
}

/// Montre ou retire l'icône. `None` quand il n'y a pas de barre pour l'accueillir.
pub fn start(player: Option<Arc<Player>>, raise: Arc<AtomicBool>, quit: Arc<AtomicBool>) -> Option<Handle<EchoTray>> {
    EchoTray { player, raise, quit }.spawn().ok()
}
