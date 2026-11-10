//! La page Réglages (version de départ : l'essentiel, au style d'Écho).

use crate::app::Echo;
use crate::theme::Theme;
use crate::ui::*;
use echo_core::store::Settings;
use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, SharedString};

fn row(th: &Theme, label: &str, hint: &str, control: impl IntoElement) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_of(16.0)
        .pad_xy(0.0, 14.0)
        .border_b_1()
        .border_color(th.line)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_size(px(th.rem(0.95))).child(SharedString::from(label.to_string())))
                .child(div().mt_of(2.0).text_size(px(th.rem(0.8))).text_color(th.muted).child(SharedString::from(hint.to_string()))),
        )
        .child(control)
}

fn segments(th: &Theme, cx: &mut Context<Echo>, group: &'static str, options: &'static [(&'static str, &'static str)], current: String, apply: fn(&mut Settings, &str)) -> impl IntoElement {
    seg_frame(th).children(options.iter().enumerate().map(move |(i, (value, label))| {
        let value = *value;
        seg_item(th, (group, i), label, value == current).on_click(cx.listener(move |this, _e, _w, cx| {
            apply(&mut this.settings, value);
            this.settings_changed(cx);
        }))
    }))
}

fn toggle(th: &Theme, cx: &mut Context<Echo>, id: &'static str, on: bool, apply: fn(&mut Settings, bool)) -> impl IntoElement {
    switch(th, id, on).on_click(cx.listener(move |this, _e, _w, cx| {
        apply(&mut this.settings, !on);
        this.settings_changed(cx);
    }))
}

pub fn view(me: &Echo, cx: &mut Context<Echo>) -> AnyElement {
    let th = me.th;
    let s = me.settings.clone();
    let card = |rows: Vec<AnyElement>| div().flex().flex_col().pad_xy(20.0, 4.0).rounded(px(th.lg)).bg(th.panel).border_1().border_color(th.line).children(rows);
    let heading = |t: &'static str| div().mt_of(22.0).mb_of(8.0).text_size(px(th.rem(1.0))).font_weight(FontWeight::SEMIBOLD).child(t);

    let theme = segments(&th, cx, "theme", &[("dark", "Sombre"), ("light", "Clair")], if s.theme == "light" { "light".into() } else { "dark".into() }, |s, v| s.theme = v.into());
    let palette = segments(&th, cx, "palette", &[("nuit", "Nuit bleue"), ("aurore", "Aurore"), ("menthe", "Menthe"), ("prune", "Prune")], s.palette.clone(), |s, v| s.palette = v.into());
    let font = segments(&th, cx, "font", &[("space", "Space Grotesk"), ("sora", "Sora"), ("outfit", "Outfit")], s.font.clone(), |s, v| s.font = v.into());
    let size = segments(&th, cx, "size", &[("petit", "Petit"), ("normal", "Normal"), ("grand", "Grand")], s.text_size.clone(), |s, v| s.text_size = v.into());
    let eq = segments(&th, cx, "eq", &[("flat", "Neutre"), ("bass", "Basses"), ("rap", "Rap"), ("vocal", "Voix"), ("treble", "Aigus"), ("acoustic", "Acoustique")], s.eq.clone(), |s, v| s.eq = v.into());
    let crossfade = segments(&th, cx, "xfade", &[("0", "Aucun"), ("3", "3 s"), ("6", "6 s"), ("10", "10 s")], s.crossfade.to_string(), |s, v| s.crossfade = v.parse().unwrap_or(0));
    let speed = segments(&th, cx, "speed", &[("0.5", "0,5×"), ("0.75", "0,75×"), ("1", "1×"), ("1.25", "1,25×"), ("1.5", "1,5×"), ("2", "2×")], format!("{}", s.speed), |s, v| s.speed = v.parse().unwrap_or(1.0));
    let reverb = segments(&th, cx, "reverb", &[("0", "Aucune"), ("20", "20 %"), ("40", "40 %"), ("60", "60 %"), ("80", "80 %")], s.reverb.to_string(), |s, v| s.reverb = v.parse().unwrap_or(0));
    let skip = segments(&th, cx, "skip", &[("5", "5 s"), ("10", "10 s"), ("15", "15 s"), ("30", "30 s")], s.skip_seconds.to_string(), |s, v| s.skip_seconds = v.parse().unwrap_or(10));
    let visual = segments(&th, cx, "visual", &[("bars", "Barres"), ("wave", "Onde"), ("off", "Aucun")], s.visualizer.clone(), |s, v| s.visualizer = v.into());
    let loudness = toggle(&th, cx, "loudness", s.loudness, |s, v| s.loudness = v);
    let linked = toggle(&th, cx, "linked", s.pitch_linked, |s, v| s.pitch_linked = v);
    let on_error = toggle(&th, cx, "onerror", s.next_on_error, |s, v| s.next_on_error = v);

    div()
        .id("settings")
        .overflow_y_scroll()
        .size_full()
        .pb_6()
        .child(view_title(&th, "Réglages"))
        .child(heading("Apparence"))
        .child(card(vec![
            row(&th, "Thème", "Sombre ou clair", theme).into_any_element(),
            row(&th, "Palette", "Les couleurs de l'interface", palette).into_any_element(),
            row(&th, "Police", "Space Grotesk, Sora ou Outfit", font).into_any_element(),
            row(&th, "Taille du texte", "Petit, normal ou grand", size).into_any_element(),
            row(&th, "Visualiseur", "Le son mis en image sous le morceau en cours", visual).into_any_element(),
        ]))
        .child(heading("Son"))
        .child(card(vec![
            row(&th, "Égaliseur", "Cinq bandes, de 60 Hz à 12 kHz", eq).into_any_element(),
            row(&th, "Volume égal", "Mêmes niveaux d'un morceau à l'autre, sans saturer", loudness).into_any_element(),
            row(&th, "Fondu enchaîné", "Durée du fondu entre deux morceaux", crossfade).into_any_element(),
            row(&th, "Vitesse", "De 0,5× à 2×", speed).into_any_element(),
            row(&th, "Tonalité liée", "La voix suit la vitesse, comme un disque", linked).into_any_element(),
            row(&th, "Réverbération", "Mélange plafonné pour ne pas noyer la voix", reverb).into_any_element(),
        ]))
        .child(heading("Lecture"))
        .child(card(vec![
            row(&th, "Saut des flèches", "Avancer ou reculer de quelques secondes", skip).into_any_element(),
            row(&th, "Suivant en cas d'erreur", "Un fichier illisible est passé", on_error).into_any_element(),
        ]))
        .into_any_element()
}
