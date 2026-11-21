//! Les animations de Groove : fondu et glissement à l'ouverture d'une page, d'un menu ou
//! d'une fenêtre, petit saut du titre au changement de morceau. Tout est fait avec
//! `with_animation` de GPUI, donc interrompu proprement et sans dépendance.
//!
//! Le réglage « Animations » les coupe toutes : `durée(…)` renvoie alors zéro.

use gpui::{px, ease_out_quint, Animation, AnimationExt, AnyElement, ElementId, IntoElement, Styled};

/// Durées, en millisecondes. Assez courtes pour ne jamais retarder un geste.
pub const PAGE_MS: u64 = 190;
pub const MENU_MS: u64 = 120;
pub const POP_MS: u64 = 150;

/// Une animation de `ms`, neutralisée quand les animations sont coupées.
pub fn animation(ms: u64, on: bool) -> Animation {
    let ms = if on { ms } else { 0 };
    Animation::new(std::time::Duration::from_millis(ms)).with_easing(ease_out_quint())
}

/// Fait apparaître un élément : fondu et léger glissement vers le haut.
pub fn rise(el: impl Styled + IntoElement + 'static, id: impl Into<ElementId>, on: bool) -> AnyElement {
    if !on {
        return el.into_any_element();
    }
    el.with_animation(id, animation(PAGE_MS, on), |el, delta| el.opacity(delta).mt(gpui::px(10.0 * (1.0 - delta)))).into_any_element()
}

/// Un menu ou une boîte : fondu et petite mise à l'échelle depuis le haut.
pub fn pop(el: impl Styled + IntoElement + 'static, id: impl Into<ElementId>, on: bool) -> AnyElement {
    if !on {
        return el.into_any_element();
    }
    el.with_animation(id, animation(MENU_MS, on), |el, delta| el.opacity(delta).mt(gpui::px(6.0 * (1.0 - delta)))).into_any_element()
}

/// Un simple fondu (toasts, pastilles).
pub fn fade(el: impl Styled + IntoElement + 'static, id: impl Into<ElementId>, on: bool) -> AnyElement {
    if !on {
        return el.into_any_element();
    }
    el.with_animation(id, animation(POP_MS, on), |el, delta| el.opacity(delta)).into_any_element()
}


/// Un panneau qui glisse depuis la droite et s'installe : le tiroir de droite.
pub fn slide_in(el: impl Styled + IntoElement + 'static, id: impl Into<ElementId>, _vh: f32) -> gpui::AnimationElement<impl Styled + IntoElement + 'static> {
    el.with_animation(id, animation(220, true), |el, delta| el.mr(px(-28.0 * (1.0 - delta))).opacity(0.4 + 0.6 * delta))
}
