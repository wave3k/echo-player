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

/// Une liste virtuelle ne doit pas rejouer son animation quand on la fait défiler :
/// dans un `uniform_list`, seuls les éléments visibles existent, donc un rang visible
/// change à chaque cran de molette. On indexe l'animation sur l'identité du contenu
/// (`key`), pas sur le rang.
pub fn stagger_keyed(el: impl Styled + IntoElement + 'static, key: impl Into<ElementId>, on: bool) -> AnyElement {
    if !on {
        return el.into_any_element();
    }
    el.with_animation(key, animation(POP_MS, on), |el, delta| el.opacity(delta).ml(px(10.0 * (1.0 - delta)))).into_any_element()
}

/// Une ligne de liste qui entre en glissant sur la droite, décalée selon son rang :
/// les premières arrivent d'abord, ce qui donne un « train » plutôt qu'un bloc.
/// À réserver aux listes non virtuelles : dans un `uniform_list`, préférer
/// `stagger_keyed`, sinon le défilement rejoue l'animation.
pub fn stagger(el: impl Styled + IntoElement + 'static, id: impl Into<ElementId>, rank: usize, on: bool) -> AnyElement {
    if !on {
        return el.into_any_element();
    }
    // 14 ms d'écart : visible comme un léger décalage, jamais comme une attente.
    let delay = (rank.min(12) * 14) as u64;
    el.with_animation(
        id,
        Animation::new(std::time::Duration::from_millis(POP_MS + delay)).with_easing(|t| ease_out_quint()(t)),
        |el, delta| el.opacity(delta).ml(px(10.0 * (1.0 - delta))),
    )
    .into_any_element()
}

/// Un avion qui glisse latéralement : la liste s'ouvre vers la gauche.
pub fn slide_x(el: impl Styled + IntoElement + 'static, id: impl Into<ElementId>, from: f32, on: bool) -> AnyElement {
    if !on {
        return el.into_any_element();
    }
    let from = from;
    el.with_animation(id, animation(PAGE_MS, on), move |el, delta| el.ml(px(from * (1.0 - delta))).opacity(delta)).into_any_element()
}

/// Un petit « pop » : pour une carte, une pastille. (GPUI 0.2.2 n'a pas d'échelle
/// dans les transformations ; on joue sur l'opacité et une marge rentrante.)
pub fn scale(el: impl Styled + IntoElement + 'static, id: impl Into<ElementId>, on: bool) -> AnyElement {
    if !on {
        return el.into_any_element();
    }
    el.with_animation(id, animation(POP_MS, on), |el, delta| {
        let k = 2.0 * (1.0 - delta);
        el.opacity(0.6 + 0.4 * delta).m(px(k))
    })
    .into_any_element()
}
