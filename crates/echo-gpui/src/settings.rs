//! La page Réglages : six rubriques (Apparence, Lecture, Bibliothèque, Système, Données,
//! À propos), comme dans la version Tauri. Styles : § 7 de styles.css.

use crate::app::Echo;
use crate::theme::{alpha, Theme};
use crate::ui::*;
use echo_core::store::Settings;
use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, AnyElement, Context, Div, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, SharedString,
    Stateful,
};

pub const SECTIONS: [(&str, &str); 6] = [("Apparence", "palette"), ("Lecture", "headphones"), ("Bibliothèque", "library"), ("Système", "settings"), ("Données", "history"), ("À propos", "dashboard")];

const FORMAT_NAMES: [(&str, &str); 1] = [("autres", "Autres")];

fn card(th: &Theme, rows: Vec<AnyElement>) -> Div {
    let n = rows.len();
    let mut c = div().flex().flex_col().pad_xy(16.0, 2.0).rounded(px(th.md)).bg(th.panel2).border_1().border_color(th.line);
    for (i, r) in rows.into_iter().enumerate() {
        c = c.child(div().when(i + 1 < n, |d| d.border_b_1().border_color(th.line)).child(r));
    }
    c
}

fn heading(th: &Theme, text: &'static str, first: bool) -> Div {
    div().mt_of(if first { 0.0 } else { 18.0 }).mb_of(8.0).text_size(px(th.rem(0.74))).text_color(th.muted).font_weight(FontWeight::MEDIUM).child(text.to_uppercase())
}

/// `.set-row` : libellé et description à gauche, le contrôle à droite.
fn set_row(th: &Theme, label: &str, desc: &str, control: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap_of(16.0)
        .pad_xy(0.0, 12.0)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().text_size(px(th.rem(0.9))).child(SharedString::from(label.to_string())))
                .child(div().mt_of(2.0).text_size(px(th.rem(0.8))).text_color(th.muted).line_height(gpui::relative(1.45)).child(SharedString::from(desc.to_string()))),
        )
        .child(div().flex().items_center().gap_of(8.0).flex_none().child(control))
}

fn path_row(th: &Theme, children: Vec<AnyElement>) -> Div {
    div().flex().items_center().gap_of(8.0).pad_xy(0.0, 12.0).children(children).text_size(px(th.rem(0.82)))
}

fn path_box(th: &Theme, text: &str) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_size(px(th.rem(0.82)))
        .text_color(th.muted)
        .bg(th.bg)
        .border_1()
        .border_color(th.line)
        .rounded(px(th.soft))
        .pad_xy(11.0, 8.0)
        .child(SharedString::from(text.to_string()))
}

impl Echo {
    fn sw(&self, cx: &mut Context<Self>, id: &'static str, on: bool, apply: fn(&mut Settings, bool)) -> Stateful<Div> {
        switch(&self.th, id, on).on_click(cx.listener(move |this, _e, _w, cx| {
            apply(&mut this.settings, !on);
            this.settings_changed(cx);
        }))
    }

    fn seg_row(&self, cx: &mut Context<Self>, group: &'static str, options: &'static [(&'static str, &'static str)], current: String, apply: fn(&mut Settings, &str)) -> Div {
        let th = self.th;
        seg_frame(&th).children(options.iter().enumerate().map(move |(i, (value, label))| {
            let value = *value;
            seg_item(&th, (group, i), label, value == current).on_click(cx.listener(move |this, _e, _w, cx| {
                apply(&mut this.settings, value);
                this.settings_changed(cx);
            }))
        }))
    }

    fn chips(&self, cx: &mut Context<Self>, group: &'static str, options: &'static [(&'static str, &'static str)], current: String, apply: fn(&mut Settings, &str)) -> Div {
        let th = self.th;
        div().flex().flex_wrap().gap_of(8.0).children(options.iter().enumerate().map(move |(i, (value, label))| {
            let value = *value;
            chip(&th, (group, i), label, value == current).on_click(cx.listener(move |this, _e, _w, cx| {
                apply(&mut this.settings, value);
                this.settings_changed(cx);
            }))
        }))
    }

    fn sec_apparence(&self, cx: &mut Context<Self>, width: f32) -> Div {
        let th = self.th;
        let s = &self.settings;
        let theme = self.seg_row(cx, "theme", &[("system", "Système"), ("light", "Clair"), ("dark", "Sombre")], s.theme.clone(), |s, v| s.theme = v.into());
        let n = (((width + 10.0) / 138.0).floor() as usize).clamp(1, 4);
        let cw = (width - 10.0 * (n as f32 - 1.0)) / n as f32;

        // Palettes : trois pastilles de couleur et le nom.
        let mut swatches = div().flex().flex_wrap().gap_of(10.0);
        for (i, (id, name, colors)) in [("nuit", "Nuit bleue", [0x0d0d12u32, 0x38bdf8, 0x8b5cf6]), ("aurore", "Aurore", [0x131011, 0xfb7185, 0xfbbf24]), ("menthe", "Menthe", [0x0a1211, 0x34d399, 0x22d3ee]), ("prune", "Prune", [0x0f0b14, 0xa78bfa, 0xf472b6])].into_iter().enumerate() {
            let sel = s.palette == id;
            swatches = swatches.child(
                div()
                    .id(("swatch", i))
                    .relative()
                    .w(px(cw))
                    .p(px(11.0))
                    .rounded(px(th.md))
                    .border_2()
                    .border_color(if sel { th.accent } else { th.line2 })
                    .bg(th.panel2)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        this.settings.palette = id.into();
                        this.settings_changed(cx);
                    }))
                    .when(sel, |d| d.child(div().absolute().top(px(9.0)).right(px(9.0)).child(icon("check", 15.0, th.accent))))
                    .child(div().flex().gap_of(5.0).children(colors.iter().map(|c| div().size(px(19.0)).rounded(px(6.0)).border_1().border_color(th.line2).bg(gpui::rgb(*c)))))
                    .child(div().mt_of(10.0).text_size(px(th.rem(0.82))).child(name)),
            );
        }

        // Polices : un aperçu dans la police elle-même.
        let mut fonts = div().flex().flex_wrap().gap_of(10.0);
        for (i, (id, name, desc, family)) in [("space", "Space Grotesk", "Par défaut · singulière, un peu rétro", "Space Grotesk"), ("sora", "Sora", "Large et nette, très lisible", "Sora"), ("outfit", "Outfit", "Douce et neutre", "Outfit")].into_iter().enumerate() {
            let sel = s.font == id;
            fonts = fonts.child(
                div()
                    .id(("fontcard", i))
                    .relative()
                    .w(px(((width - 20.0) / 3.0).max(170.0)))
                    .pad4(15.0, 13.0, 34.0, 13.0)
                    .rounded(px(th.md))
                    .border_2()
                    .border_color(if sel { th.accent } else { th.line2 })
                    .bg(th.panel2)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        this.settings.font = id.into();
                        this.settings_changed(cx);
                    }))
                    .when(sel, |d| d.child(div().absolute().top(px(11.0)).right(px(11.0)).child(icon("check", 14.0, th.accent))))
                    .child(div().font_family(family).text_size(px(th.rem(1.28))).font_weight(FontWeight::SEMIBOLD).child("Écho"))
                    .child(div().mt_of(9.0).text_size(px(th.rem(0.8))).child(name))
                    .child(div().mt_of(2.0).text_size(px(th.rem(0.76))).text_color(th.muted).child(desc)),
            );
        }

        // Dispositions : une maquette de chaque.
        let line = |w: f32| div().h(px(7.0)).w(gpui::relative(w)).rounded(px(4.0)).bg(th.line2);
        let sq = |side: f32| div().size(px(side)).rounded(px(8.0)).bg(linear_gradient(140.0, linear_color_stop(th.accent, 0.0), linear_color_stop(th.accent2, 1.0)));
        let mut modes = div().flex().flex_wrap().gap_of(12.0);
        for (i, (id, name)) in [("normal", "Normale"), ("compact", "Compacte"), ("minimal", "Minimaliste")].into_iter().enumerate() {
            let sel = s.mode == id;
            let inner = match id {
                "normal" => div()
                    .flex()
                    .gap_of(6.0)
                    .size_full()
                    .child(div().w(px(26.0)).rounded(px(5.0)).bg(th.sidebar).border_1().border_color(th.line))
                    .child(div().flex().flex_col().flex_1().gap_of(6.0).child(line(1.0)).child(line(1.0)).child(line(1.0)).child(div().mt_auto().h(px(10.0)).rounded(px(5.0)).bg(alpha(th.accent, 0.7)))),
                "compact" => div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_of(6.0)
                    .size_full()
                    .child(sq(34.0))
                    .child(line(0.7))
                    .child(line(0.45))
                    .child(div().w(gpui::relative(0.6)).h(px(3.0)).rounded(px(3.0)).bg(th.accent)),
                _ => div().flex().gap_of(6.0).size_full().child(sq(34.0)).child(div().flex().flex_col().flex_1().gap_of(6.0).child(line(1.0)).child(line(0.7)).child(line(0.7)).child(line(0.45))),
            };
            modes = modes.child(
                div()
                    .id(("mode", i))
                    .w(px(((width - 24.0) / 3.0).max(150.0)))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        this.settings.mode = id.into();
                        this.settings_changed(cx);
                    }))
                    .child(div().h(px(86.0)).p(px(8.0)).rounded(px(th.soft)).border_2().border_color(if sel { th.accent } else { th.line2 }).bg(th.panel2).child(inner))
                    .child(div().mt_of(7.0).text_center().text_size(px(th.rem(0.8))).text_color(if sel { th.text } else { th.muted }).child(name)),
            );
        }

        let radius = div()
            .flex()
            .items_center()
            .gap_of(10.0)
            .w(px(190.0))
            .child(
                slider_track(&th, "radius", s.radius as f32 / 20.0, &self.radius_spot)
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, ev: &MouseDownEvent, _w, cx| this.set_radius(this.radius_spot.ratio(ev.position.x), cx)))
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _w, cx| {
                        if ev.pressed_button == Some(MouseButton::Left) {
                            this.set_radius(this.radius_spot.ratio(ev.position.x), cx);
                        }
                    })),
            )
            .child(div().text_size(px(th.rem(0.78))).text_color(th.muted2).child(format!("{} px", s.radius)));
        let size = self.seg_row(cx, "tsize", &[("petit", "Petit"), ("normal", "Normal"), ("grand", "Grand")], s.text_size.clone(), |s, v| s.text_size = v.into());

        div()
            .flex()
            .flex_col()
            .child(heading(&th, "Apparence", true))
            .child(card(&th, vec![set_row(&th, "Couleurs de l'application", "Suivre le système ou forcer clair / sombre", theme).into_any_element()]))
            .child(heading(&th, "Palette", false))
            .child(swatches)
            .child(heading(&th, "Police", false))
            .child(fonts)
            .child(heading(&th, "Disposition", false))
            .child(modes)
            .child(heading(&th, "Détails de l'affichage", false))
            .child(card(
                &th,
                vec![
                    set_row(&th, "Animations", "Transitions douces à l'ouverture des vues", self.sw(cx, "animations", s.animations, |s, v| s.animations = v)).into_any_element(),
                    set_row(&th, "Afficher les pochettes", "Sinon, une note remplace la pochette", self.sw(cx, "show_covers", s.show_covers, |s, v| s.show_covers = v)).into_any_element(),
                    set_row(&th, "Coins arrondis", "Forme des cartes et des pochettes", radius).into_any_element(),
                    set_row(&th, "Taille du texte", "S'applique à toute l'application", size).into_any_element(),
                ],
            ))
    }

    fn set_radius(&mut self, ratio: f32, cx: &mut Context<Self>) {
        let r = (ratio * 20.0).round() as u32;
        if r != self.settings.radius {
            self.settings.radius = r;
            self.settings_changed(cx);
        }
    }

    fn sec_lecture(&self, cx: &mut Context<Self>) -> Div {
        let th = self.th;
        let s = &self.settings;
        let repeat = self.seg_row(cx, "repeat", &[("off", "Aucune"), ("all", "La file"), ("one", "Un titre")], s.repeat_default.clone(), |s, v| s.repeat_default = v.into());
        let skip = self.chips(cx, "skip", &[("5", "5 s"), ("10", "10 s"), ("30", "30 s")], s.skip_seconds.to_string(), |s, v| s.skip_seconds = v.parse().unwrap_or(10));
        let xfade = self.seg_row(cx, "xfade", &[("0", "Aucun"), ("3", "3 s"), ("6", "6 s"), ("10", "10 s")], s.crossfade.to_string(), |s, v| s.crossfade = v.parse().unwrap_or(0));
        let visual = self.seg_row(cx, "visual", &[("bars", "Barres"), ("wave", "Onde"), ("off", "Aucun")], s.visualizer.clone(), |s, v| s.visualizer = v.into());
        let eq = self.chips(cx, "eq", &[("flat", "Neutre"), ("bass", "Basses"), ("rap", "Rap"), ("vocal", "Voix"), ("treble", "Aigus"), ("acoustic", "Acoustique")], s.eq.clone(), |s, v| s.eq = v.into());
        let prefer = self.seg_row(cx, "prefer", &[("auto", "Auto"), ("album", "Album"), ("single", "Single")], s.covers_prefer.clone(), |s, v| s.covers_prefer = v.into());
        div()
            .flex()
            .flex_col()
            .child(heading(&th, "Lecture", true))
            .child(card(
                &th,
                vec![
                    set_row(&th, "Reprendre au dernier morceau", "À l'ouverture, la lecture repart où tu l'as laissée", self.sw(cx, "resume", s.resume_last, |s, v| s.resume_last = v)).into_any_element(),
                    set_row(&th, "Mémoriser la position", "Même au milieu d'un titre", self.sw(cx, "rempos", s.remember_position, |s, v| s.remember_position = v)).into_any_element(),
                    set_row(&th, "Aléatoire au démarrage", "Commence en mode mélangé", self.sw(cx, "shufdef", s.shuffle_default, |s, v| s.shuffle_default = v)).into_any_element(),
                    set_row(&th, "Passer au suivant en cas de problème", "Si un fichier est illisible, on continue", self.sw(cx, "onerror", s.next_on_error, |s, v| s.next_on_error = v)).into_any_element(),
                    set_row(&th, "Répétition par défaut", "Ce que fait Écho à la fin d'un titre", repeat).into_any_element(),
                    set_row(&th, "Saut avant / arrière", "Durée des boutons et des flèches du clavier", skip).into_any_element(),
                    set_row(&th, "Fondu enchaîné", "Le titre suivant démarre en douceur pendant que l'autre s'éteint", xfade).into_any_element(),
                ],
            ))
            .child(heading(&th, "Son", false))
            .child(card(
                &th,
                vec![
                    set_row(&th, "Volume égal", "Rattrape les différences de niveau entre les morceaux, sans jamais saturer", self.sw(cx, "loudness", s.loudness, |s, v| s.loudness = v)).into_any_element(),
                    set_row(&th, "Vitesse et effets", "Vitesse, tonalité, « slowed + reverb », et le volume propre à un morceau. Aussi sur le bouton à côté des paroles.", ghost_btn(&th, "set-sound", Some("gauge"), "Régler", false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.sound_open = true;
                        cx.notify();
                    }))).into_any_element(),
                    set_row(&th, "Visualiseur", "Le son mis en image sous le morceau en cours (dans chaque disposition) et sous les paroles", visual).into_any_element(),
                    set_row(&th, "Égaliseur", "Couleur du son, appliquée à tous les morceaux", eq).into_any_element(),
                ],
            ))
            .child(heading(&th, "Paroles, pochettes et photos", false))
            .child(card(
                &th,
                vec![
                    set_row(&th, "Chercher les paroles en ligne", "Sur LRCLIB, une base libre, quand le fichier n'en a pas. Seuls l'artiste, le titre et la durée sont envoyés.", self.sw(cx, "lyr-online", s.lyrics_online, |s, v| s.lyrics_online = v)).into_any_element(),
                    set_row(&th, "Chercher les pochettes en ligne", "Pour les morceaux sans pochette ou avec une image de clip : MusicBrainz et Cover Art Archive (bases libres), Deezer en secours. Seuls l'artiste, le titre et l'album sont envoyés.", self.sw(cx, "cov-online", s.covers_online, |s, v| s.covers_online = v)).into_any_element(),
                    set_row(&th, "Photos des artistes en ligne", "Pour la vue Artistes : la photo de l'artiste sur Deezer, seulement si son nom correspond exactement. Seul le nom de l'artiste est envoyé.", self.sw(cx, "art-photos", s.artist_photos, |s, v| s.artist_photos = v)).into_any_element(),
                    set_row(&th, "Pochette préférée", "Auto : celle de l'album s'il est dans les tags du fichier, sinon celle du single", prefer).into_any_element(),
                ],
            ))
    }

    fn sec_biblio(&self, cx: &mut Context<Self>) -> Div {
        let th = self.th;
        let s = &self.settings;
        let mut folders: Vec<AnyElement> = Vec::new();
        for (i, f) in s.folders.iter().enumerate() {
            let path = f.clone();
            folders.push(
                path_row(
                    &th,
                    vec![
                        path_box(&th, f).into_any_element(),
                        icon_btn(&th, ("rm-folder", i), "close", 15.0, false)
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                this.settings.folders.retain(|x| *x != path);
                                echo_core::store::save_settings(&this.dirs.config, &this.settings);
                                this.rescan(cx);
                                cx.notify();
                            }))
                            .into_any_element(),
                    ],
                )
                .into_any_element(),
            );
        }
        if s.folders.is_empty() {
            folders.push(path_row(&th, vec![div().text_size(px(th.rem(0.78))).text_color(th.muted2).child("Aucun dossier pour l'instant. Ajoute celui où tu ranges ta musique.").into_any_element()]).into_any_element());
        }
        folders.push(
            path_row(
                &th,
                vec![
                    primary_btn(&th, "set-add-folder", Some("plus"), "Ajouter un dossier").on_click(cx.listener(|this, _e, _w, cx| this.add_folders(cx))).into_any_element(),
                    div().text_size(px(th.rem(0.78))).text_color(th.muted2).child("Les fichiers sont lus sur place, rien n'est copié.").into_any_element(),
                ],
            )
            .into_any_element(),
        );

        let formats = div().flex().flex_wrap().justify_end().gap_of(8.0).max_w(px(380.0)).children(echo_core::store::FORMAT_CATALOG.iter().enumerate().map(|(i, f)| {
            let on = s.formats.iter().any(|x| x == f);
            let name = FORMAT_NAMES.iter().find(|(k, _)| k == f).map(|(_, n)| *n).unwrap_or(f);
            let f = f.to_string();
            chip(&th, ("fmt", i), name, on).on_click(cx.listener(move |this, _e, _w, cx| {
                if let Some(p) = this.settings.formats.iter().position(|x| *x == f) {
                    this.settings.formats.remove(p);
                } else {
                    this.settings.formats.push(f.clone());
                }
                echo_core::store::save_settings(&this.dirs.config, &this.settings);
                this.rescan(cx);
                cx.notify();
            }))
        }));
        let mo = format!("{} Mo sur le disque", format!("{:.1}", self.cache_bytes() as f64 / 1_048_576.0).replace('.', ","));
        div()
            .flex()
            .flex_col()
            .child(heading(&th, "Bibliothèque", true))
            .child(card(&th, folders))
            .child(heading(&th, "Formats acceptés", false))
            .child(card(
                &th,
                vec![
                    set_row(&th, "Extensions lues par la bibliothèque", "Décoche ce que tu veux éviter de voir", formats).into_any_element(),
                    set_row(&th, "Actualiser au démarrage", "Vérifie la bibliothèque à chaque ouverture", self.sw(cx, "refresh", s.refresh_on_start, |s, v| s.refresh_on_start = v)).into_any_element(),
                    set_row(&th, "Ajouter les nouveaux morceaux automatiquement", "Un fichier ajouté, déplacé ou supprimé dans tes dossiers est pris en compte tout seul", self.sw(cx, "watch", s.watch, |s, v| s.watch = v)).into_any_element(),
                ],
            ))
            .child(heading(&th, "Doublons", false))
            .child(card(&th, vec![set_row(&th, "Trouver les doublons", "Le même morceau en plusieurs fichiers (MP3 et FLAC, clip téléchargé deux fois…) : choisis lesquels masquer", ghost_btn(&th, "dups", Some("search"), "Chercher", false).on_click(cx.listener(|this, _e, _w, cx| {
                this.toast("Bientôt : la recherche de doublons arrive.");
                cx.notify();
            }))).into_any_element()]))
            .child(heading(&th, "Pochettes en cache", false))
            .child(card(&th, vec![set_row(&th, "Cache (vignettes et pochettes en ligne)", &mo, ghost_btn(&th, "clear-cache", None, "Vider", false).on_click(cx.listener(|this, _e, _w, cx| {
                this.clear_cache();
                cx.notify();
            }))).into_any_element()]))
            .child(div().mt_of(10.0).child(card(&th, vec![set_row(&th, "Relire les dossiers", "Utile si tu viens d'ajouter des fichiers", ghost_btn(&th, "set-rescan", Some("refresh"), "Actualiser", false).on_click(cx.listener(|this, _e, _w, cx| {
                this.rescan(cx);
                cx.notify();
            }))).into_any_element()])))
    }

    fn sec_systeme(&self, cx: &mut Context<Self>) -> Div {
        let th = self.th;
        let s = &self.settings;
        let close_val = if s.close_to_tray && s.tray { "tray" } else if s.ask_before_quit { "ask" } else { "quit" };
        let close_opts: &'static [(&'static str, &'static str)] = if s.tray { &[("quit", "Quitter"), ("ask", "Demander"), ("tray", "Réduire")] } else { &[("quit", "Quitter"), ("ask", "Demander")] };
        let close = self.seg_row(cx, "close", close_opts, close_val.to_string(), |s, v| {
            s.close_to_tray = v == "tray";
            s.ask_before_quit = v == "ask";
        });
        let updates = self.seg_row(cx, "updates", &[("auto", "Automatiques"), ("notify", "Me prévenir"), ("off", "Jamais")], s.updates.clone(), |s, v| s.updates = v.into());
        let (status, check_label) = match &self.update_note {
            Some(t) => (t.clone(), "Vérifier maintenant"),
            None => (format!("Version {}", env!("CARGO_PKG_VERSION")), "Vérifier maintenant"),
        };
        div()
            .flex()
            .flex_col()
            .child(heading(&th, "Système", true))
            .child(card(
                &th,
                vec![
                    set_row(&th, "Touches média du clavier", "Les boutons lecture / suivant de ton clavier", self.sw(cx, "mediakeys", s.media_keys, |s, v| s.media_keys = v)).into_any_element(),
                    set_row(&th, "Démarrer avec la session", "Écho s'ouvre à l'allumage de l'ordinateur", self.sw(cx, "autostart", s.autostart, |s, v| s.autostart = v)).into_any_element(),
                    set_row(&th, "Icône dans la barre du système", "Lecture, suivant, précédent et retour à la fenêtre, depuis la barre", self.sw(cx, "tray", s.tray, |s, v| s.tray = v)).into_any_element(),
                    set_row(&th, "Notification à chaque morceau", "Un petit bandeau quand le titre change et qu'Écho est en arrière-plan", self.sw(cx, "notify", s.notify, |s, v| s.notify = v)).into_any_element(),
                    set_row(&th, "Statut Discord", "Affiche « Écoute… » avec le titre, l'artiste et la pochette sur ton profil Discord. La pochette est cherchée sur Deezer (seuls l'artiste et le titre sont envoyés) ; sans résultat, le logo d'Écho.", self.sw(cx, "discord", s.discord, |s, v| s.discord = v)).into_any_element(),
                    set_row(&th, "Quand je ferme la fenêtre", if s.tray { "Ce que fait le bouton de fermeture" } else { "« Réduire » range Écho dans la barre du système (à activer ci-dessus)" }, close).into_any_element(),
                ],
            ))
            .child(heading(&th, "Mises à jour", false))
            .child(card(
                &th,
                vec![
                    set_row(&th, "Mises à jour", "Versions signées : un fichier qui ne vient pas d'Écho est refusé", updates).into_any_element(),
                    set_row(&th, "Version installée", &status, ghost_btn(&th, "check-update", Some("refresh"), check_label, false).on_click(cx.listener(|this, _e, _w, cx| this.check_update(cx)))).into_any_element(),
                ],
            ))
    }

    fn sec_donnees(&self, cx: &mut Context<Self>) -> Div {
        let th = self.th;
        let dir = self.dirs.config.to_string_lossy().replace(&std::env::var("HOME").unwrap_or_default(), "~");
        div()
            .flex()
            .flex_col()
            .child(heading(&th, "Données", true))
            .child(card(
                &th,
                vec![
                    path_row(&th, vec![path_box(&th, &dir).into_any_element(), ghost_btn(&th, "open-config", Some("folder"), "Ouvrir le dossier", false).on_click(cx.listener(|this, _e, _w, _cx| this.open_path(this.dirs.config.clone()))).into_any_element()]).into_any_element(),
                    set_row(
                        &th,
                        "Sauvegarde des réglages",
                        "Un fichier que tu peux garder de côté",
                        div()
                            .flex()
                            .gap_of(8.0)
                            .child(ghost_btn(&th, "export-settings", Some("share"), "Exporter…", false).on_click(cx.listener(|this, _e, _w, cx| this.export_settings(cx))))
                            .child(ghost_btn(&th, "import-settings", Some("download"), "Importer…", false).on_click(cx.listener(|this, _e, _w, cx| this.import_settings(cx)))),
                    )
                    .into_any_element(),
                    set_row(&th, "Réinitialiser les réglages", "Remet tout à l'état d'origine", ghost_btn(&th, "reset-settings", None, "Réinitialiser", false).text_color(th.danger).border_color(alpha(th.danger, 0.35)).on_click(cx.listener(|this, _e, _w, cx| {
                        this.ask_reset();
                        cx.notify();
                    }))).into_any_element(),
                ],
            ))
    }

    fn sec_about(&self) -> Div {
        let th = self.th;
        let fact = |ic: &'static str, t: &'static str| div().flex().items_center().gap_of(7.0).text_size(px(th.rem(0.78))).text_color(th.muted).child(icon(ic, 13.0, th.muted)).child(t);
        div().flex().flex_col().child(heading(&th, "À propos", true)).child(card(
            &th,
            vec![div()
                .flex()
                .gap_of(15.0)
                .pad_xy(2.0, 18.0)
                .child(
                    div()
                        .size(px(48.0))
                        .flex_none()
                        .rounded(px(th.md))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(linear_gradient(140.0, linear_color_stop(th.accent, 0.0), linear_color_stop(th.accent2, 1.0)))
                        .child(icon("waveform", 24.0, gpui::white())),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_of(9.0)
                                .text_size(px(th.rem(1.1)))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child("Écho")
                                .child(div().pad_xy(8.0, 2.0).rounded_full().border_1().border_color(th.line2).text_size(px(th.rem(0.68))).font_weight(FontWeight::NORMAL).text_color(th.muted2).child(env!("CARGO_PKG_VERSION"))),
                        )
                        .child(div().mt_of(6.0).text_size(px(th.rem(0.84))).text_color(th.muted).child("Lecteur de musique, pour tes fichiers, sur ton ordinateur."))
                        .child(div().flex().flex_wrap().gap_of(12.0).mt_of(14.0).child(fact("dashboard", "Léger sur la mémoire")).child(fact("check", "Gratuit et libre")).child(fact("sparkles", "Icônes Hugeicons")).child(fact("magic", "Police Space Grotesk")))
                        .child(div().mt_of(15.0).pad_xy(13.0, 11.0).rounded(px(th.soft)).bg(alpha(th.accent, 0.09)).text_size(px(th.rem(0.82))).child("Aucun compte, aucune publicité, aucune connexion : tout reste chez toi.")),
                )
                .into_any_element()],
        ))
    }

    pub fn settings_view(&self, cx: &mut Context<Self>, vw: f32, in_sheet: bool) -> AnyElement {
        let th = self.th;
        let width = (vw - 232.0 - 24.0 - 22.0 - 28.0).max(300.0);
        let sections: Vec<AnyElement> = vec![
            self.sec_apparence(cx, width).into_any_element(),
            self.sec_lecture(cx).into_any_element(),
            self.sec_biblio(cx).into_any_element(),
            self.sec_systeme(cx).into_any_element(),
            self.sec_donnees(cx).into_any_element(),
            self.sec_about().into_any_element(),
        ];
        let mut body = div()
            .id("settings")
            .track_scroll(&self.settings_scroll)
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .size_full()
            .pad4(18.0, 2.0, 4.0, 40.0)
            .child(if in_sheet { div().h(px(0.0)) } else { div().text_size(px(th.rem(1.3))).font_weight(FontWeight::SEMIBOLD).child("Réglages") })
            .child(if in_sheet { div().h(px(0.0)) } else { div().mt_of(4.0).text_size(px(th.rem(0.78))).text_color(th.muted2).child("Tout se règle ici, et tout reste sur ton ordinateur.") });
        for s in sections {
            body = body.child(div().mt_of(26.0).child(s));
        }
        body.into_any_element()
    }

    /// Les rubriques des réglages, sous le menu (barre latérale, disposition normale).
    pub fn settings_nav(&self, cx: &mut Context<Self>) -> Div {
        let th = self.th;
        let mut nav = div().flex().flex_col().gap_of(2.0).flex_1().mt_of(4.0).pad4(0.0, 10.0, 0.0, 0.0).border_t_1().border_color(th.line);
        for (i, (name, ic)) in SECTIONS.iter().enumerate() {
            let on = self.settings_section == i;
            let (text, line) = (th.text, th.line);
            let b = div()
                .id(("set-nav", i))
                .group("snav")
                .flex()
                .items_center()
                .gap_of(10.0)
                .pad4(11.0, 7.0, 11.0, 7.0)
                .rounded(px(th.soft))
                .cursor_pointer()
                .text_size(px(th.rem(0.86)))
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    this.settings_section = i;
                    // Chaque rubrique est un enfant du défilement, après l'en-tête (deux blocs).
                    this.settings_scroll.scroll_to_item(i + 2);
                    cx.notify();
                }))
                .child(if on { icon(ic, 15.0, th.accent).into_any_element() } else { icon_hover(ic, 15.0, th.muted, th.text, "snav").into_any_element() })
                .child(*name);
            nav = nav.child(if on { b.bg(alpha(th.accent, 0.13)).text_color(th.accent) } else { b.text_color(th.muted).hover(move |s| s.bg(line).text_color(text)) });
        }
        nav
    }
}
