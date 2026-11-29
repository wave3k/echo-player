//! L'écran des paroles : la pochette du morceau en fond,
//! floutée et assombrie, les lignes en grand, la ligne chantée au centre, et le calage
//! à la main pour les clips plus longs que le son.

use crate::app::{Echo, Now};
use crate::browse_ui::cover_fill;
use crate::ui::*;
use echo_core::lyrics::{self, Line};
use gpui::{deferred, div, prelude::*, px, rgba, AnyElement, Context, FontWeight, Rgba, SharedString, Styled};

/// Un blanc translucide (l'écran des paroles est toujours sur fond sombre).
fn white(a: f32) -> Rgba {
    Rgba { a, ..rgba(0xffffffff) }
}

/// Un noir translucide.
fn black(a: f32) -> Rgba {
    Rgba { a, ..rgba(0x000000ff) }
}

/// Hauteur fixe d'une ligne (deux rangées au plus) : c'est ce qui empêche les lignes
/// de se chevaucher quand le texte passe sur deux lignes.
const LINE_H: f32 = 108.0;
/// Marge haute et basse du bloc des paroles : le texte qui sort de l'écran s'efface
/// dans le fondu au lieu d'être coupé par le bord.
const TOP_PAD: f32 = 120.0;

impl Echo {
    pub fn lyrics_view(&mut self, cx: &mut Context<Self>, now: &Now, vh: f32) -> AnyElement {
        let th = self.th;
        let anim = self.anim();
        let current = self.current_row();
        let (title, artist, cover) = match current.map(|i| &self.items[i]) {
            Some(it) => (it.title.clone(), it.artist.clone(), it.cover.clone()),
            None => (SharedString::from("Nothing playing"), SharedString::from("—"), None),
        };

        let source = match &self.lyrics {
            Some(l) => match l.source.as_str() {
                "lrc" => "From the .lrc file",
                "file" => "From the file tags",
                "lrclib" => "LRCLIB",
                _ => "",
            },
            None => "",
        };
        let synced = matches!(&self.lyrics, Some(l) if l.synced.as_ref().is_some_and(|s| !s.is_empty()));

        // ---------------------------------------------------------------- en-tête
        // La croix flotte seule : le titre, l'artiste et la pochette défilent avec les
        // paroles (comme dans la première version), ils ne mangent plus le haut de l'écran.
        // La croix et « Sync » flottent au-dessus des paroles : ils sont posés en
        // `deferred` pour que le texte qui défile ne passe pas devant et n'intercepte
        // pas leurs clics. La rangée est horizontale, sinon les deux se empilaient.
        let close = deferred(
            div()
                .absolute()
                .top_0()
                .right_0()
                .flex()
                .items_center()
                .gap_of(10.0)
                .p(px(18.0))
                .child(
                    div()
                        .id("lyr-close")
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(36.0))
                        .rounded(px(th.soft))
                        .text_color(rgba(0xffffffff))
                        .cursor_pointer()
                        .hover(|s| s.bg(white(0.12)))
                        .child(icon("close", 19.0, rgba(0xffffffff)))
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            this.lyrics_open = false;
                            cx.notify();
                        })),
                )
                .children(synced.then(|| {
                    let on = self.lyrics_calibrating;
                    div()
                        .id("lyr-calibrate")
                        .flex()
                        .items_center()
                        .gap_of(6.0)
                        .pad_xy(13.0, 7.0)
                        .rounded_full()
                        .border_1()
                        .border_color(white(0.25))
                        .bg(if on { rgba(0xffffffff) } else { white(0.09) })
                        .text_color(if on { rgba(0x000000ff) } else { rgba(0xffffffff) })
                        .text_size(px(th.rem(0.86)))
                        .cursor_pointer()
                        .child(icon("clock", 14.0, if on { rgba(0x000000ff) } else { rgba(0xffffffff) }))
                        .child(if on { "Done" } else { "Sync" })
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            this.lyrics_calibrating = !this.lyrics_calibrating;
                            cx.notify();
                        }))
                }))
                .children((!source.is_empty()).then(|| div().text_size(px(th.rem(0.8))).text_color(white(0.55)).child(source))),
        )
        .with_priority(2);

        // ------------------------------------------------------- barre de calage
        let bar: Option<AnyElement> = if synced && self.lyrics_calibrating {
            let anchored = !self.lyrics_anchors.is_empty();
            Some(
                div()
                    .relative()
                    .mx(px(26.0))
                    .mt(px(64.0))
                    .mb(px(4.0))
                    .p(px(11.0))
                    .rounded(px(th.md))
                    .bg(black(0.34))
                    .border_1()
                    .border_color(white(0.13))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_of(14.0)
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(th.rem(0.9)))
                            .text_color(white(0.88))
                            .child("Click the line at the moment it is sung: everything is aligned from there."),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_of(8.0)
                            .child(chip_white(&th, "nudge-back", "−0.5 s").on_click(cx.listener(|this, _e, _w, cx| {
                                this.nudge_lyrics(500);
                                this.toast("Lyrics moved 0.5 s earlier.");
                                cx.notify();
                            })))
                            .child(chip_white(&th, "nudge-fwd", "+0.5 s").on_click(cx.listener(|this, _e, _w, cx| {
                                this.nudge_lyrics(-500);
                                this.toast("Lyrics moved 0.5 s later.");
                                cx.notify();
                            })))
                            .children(anchored.then(|| {
                                chip_white(&th, "anchors-clear", "Clear").on_click(cx.listener(|this, _e, _w, cx| {
                                    this.lyrics_anchors.clear();
                                    this.save_lyrics_anchors();
                                    this.lyrics_active = None;
                                    this.toast("Sync points cleared.");
                                    cx.notify();
                                }))
                            })),
                    )
                    .into_any_element(),
            )
        } else {
            None
        };

        // ------------------------------------------------------------------ corps
        let body: AnyElement = match &self.lyrics {
            Some(l) if l.synced.as_ref().is_some_and(|s| !s.is_empty()) => {
                let lines: &Vec<Line> = l.synced.as_ref().unwrap();
                // Le temps des paroles, calages compris.
                let t = lyrics::lyric_time(&self.lyrics_anchors, now.pos());
                // `t` négatif = avant la première ligne chantée (intro d'un clip) :
                // aucune ligne n'est active.
                let cur = if t < 0 { None } else { lines.iter().rposition(|line| (line.ms as i64) <= t) };
                // La ligne chantée vient au centre : on décale le bloc de TOP_PAD + n × LINE_H,
                // la moitié de la hauteur d'écran étant compensée par le centrage vertical.
                // La ligne chantée vient au milieu : on remonte le bloc de tout ce qui la
                // précède, moins la moitié de la hauteur visible.
                let shift = match cur {
                    // La ligne chantée vient au milieu ; la marge haute laisse respirer
                    // celles du dessus.
                    Some(c) => (c as f32) * LINE_H + LINE_H / 2.0 - vh * 0.45,
                    // Rien encore chanté : le bloc démarre après la marge, sous la croix.
                    None => -TOP_PAD,
                };
                self.lyrics_active = cur;
                if anim {
                    // Interpolation à chaque image : régulière, sans à-coup.
                    let diff = shift - self.lyrics_scroll_y;
                    if diff.abs() < 0.6 {
                        self.lyrics_scroll_y = shift;
                    } else {
                        self.lyrics_scroll_y += diff * 0.22;
                    }
                } else {
                    self.lyrics_scroll_y = shift;
                }
                let list = div().id("lyrics-body").flex_1().min_h_0().overflow_hidden().flex().flex_col().items_center();
                // Un bloc intérieur décalé : c'est lui qui « défile », en douceur.
                let mut inner = div().flex().flex_col().w_full().items_center().pt(px(TOP_PAD));
                inner = inner.child(
                    div()
                        .w_full()
                        .max_w(px(980.0))
                        .flex()
                        .items_center()
                        .gap_of(16.0)
                        .px(px(28.0))
                        .mb(px(38.0))
                        .child(
                            div()
                                .size(px(64.0))
                                .flex_none()
                                .rounded(px(th.soft))
                                .overflow_hidden()
                                .shadow_lg()
                                .child(cover_fill(&th, cover.as_ref(), th.soft)),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .child(div().truncate().text_size(px(th.rem(1.15))).font_weight(FontWeight::SEMIBOLD).child(title.clone()))
                                .child(div().truncate().text_size(px(th.rem(0.95))).text_color(white(0.65)).child(if artist.is_empty() { SharedString::from("—") } else { artist.clone() })),
                        ),
                );
                for (i, Line { ms, text }) in lines.iter().enumerate() {
                    let dist = cur.map(|c| i.abs_diff(c));
                    let is_now = dist == Some(0);
                    let color = if is_now {
                        rgba(0xffffffff)
                    } else if dist == Some(1) {
                        white(0.62)
                    } else {
                        white(if dist.is_some_and(|d| d < 4) { 0.34 } else { 0.22 })
                    };
                    let line_ms = *ms;
                    let row = div()
                        .id(("lyr", i))
                        .w_full()
                        .max_w(px(980.0))
                        .h(px(LINE_H))
                        .flex()
                        .items_center()
                        .px(px(24.0))
                        .cursor_pointer()
                        .text_color(color)
                        .text_size(px(if is_now { th.rem(2.6) } else { th.rem(1.95) }))
                        .font_weight(if is_now { FontWeight::BOLD } else { FontWeight::SEMIBOLD })
                        .line_height(gpui::relative(1.22))
                        .hover(|s| s.text_color(white(0.8)))
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            if this.lyrics_calibrating {
                                this.anchor_lyric(line_ms);
                                this.toast("Lyrics synced. Adjust again later if the clip cuts the song.");
                            } else {
                                let now = this.now.lock().unwrap().pos();
                                let target = echo_core::lyrics::file_time(&this.lyrics_anchors, line_ms, now);
                                if let Some(p) = &this.player {
                                    p.seek(target);
                                }
                                this.lyrics_active = None;
                            }
                            cx.notify();
                        }))
                        .child(
                            div()
                                .w_full()
                                .child(if text.trim().is_empty() { SharedString::from("♪") } else { SharedString::from(text.clone()) }),
                        );
                    inner = inner.child(row);
                }

                // Le défilement est interpolé par `tick_lyrics` à chaque image : le bloc glisse
                // sans à-coup vers la ligne chantée. Sans animations, il saute d'un coup.
                let block = inner.mt(px(-self.lyrics_scroll_y)).into_any_element();
                let _ = shift;
                // `overflow_hidden` sur le parent + translation du bloc : la ligne chantée
                // arrive au milieu, et le texte au-dessus sort par le haut.
                list.child(block).into_any_element()
            }
            Some(l) if l.plain.as_ref().is_some_and(|p| !p.trim().is_empty()) => {
                let text = l.plain.clone().unwrap_or_default();
                div()
                    .id("lyrics-plain")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .max_w(px(860.0))
                            .py(px(40.0))
                            .px(px(30.0))
                            .text_size(px(th.rem(1.45)))
                            .font_weight(FontWeight::MEDIUM)
                            .line_height(gpui::relative(1.5))
                            .text_color(white(0.85))
                            .child(text),
                    )
                    .into_any_element()
            }
            Some(l) if l.instrumental => empty_state(&th, "mic", "Instrumental track", "Nothing to sing on this one. Enjoy it.", None),
            _ if self.lyrics_busy.is_some() => empty_state(&th, "clock", "Looking for lyrics…", "Searching LRCLIB, an open lyrics database.", None),
            _ => {
                let online = self.settings.lyrics_online;
                let detail = if online {
                    "Neither the file nor LRCLIB has this one. A .lrc file next to the song works too."
                } else {
                    "The file does not contain any. Turn on the online lookup to search LRCLIB."
                };
                let action = (!online).then(|| {
                    primary_btn(&th, "lyr-online", Some("search"), "Search online")
                        .on_click(cx.listener(|this, _e, _w, cx| {
                            this.settings.lyrics_online = true;
                            this.settings_changed(cx);
                            this.lyrics_for = None;
                            this.refresh_lyrics(cx);
                            cx.notify();
                        }))
                        .into_any_element()
                });
                empty_state(&th, "mic", "Lyrics not found", detail, action)
            }
        };

        // Le fond flouté : une image réduite à 48 px puis agrandie par le moteur, lissée.
        // Sous elle, un voile sombre et un dégradé vertical, pour que le texte reste lisible.
        let mut page = div()
            .id("lyrics-page")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|_this, _e, _w, cx| cx.stop_propagation()))
            .on_mouse_down(gpui::MouseButton::Right, cx.listener(|_this, _e, _w, cx| cx.stop_propagation()))
            .flex()
            .flex_col()
            .text_color(rgba(0xffffffff))
            .overflow_hidden();
        // Les couches de fond : position absolue, taille de la page, comme la fenêtre de
        // prompt de GPUI. Elles passent avant le contenu et ne bougent pas au défilement.
        let mut back = div().absolute().top_0().left_0().size_full().bg(th.bg);
        match &self.lyrics_bg {
            Some(bg) => {
                back = back.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .child(gpui::img(bg.clone()).size_full().object_fit(gpui::ObjectFit::Cover)),
                );
            }
            None => {
                back = back.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .bg(gpui::linear_gradient(160.0, gpui::linear_color_stop(th.accent, 0.0), gpui::linear_color_stop(th.accent2, 1.0)))
                        .opacity(0.18),
                );
            }
        }
        // L'assombrissement de l'écran : un dégradé léger, plus dense en haut et en bas,
        // pour que le texte reste lisible sans éteindre les couleurs de la pochette.
        // Le dégradé, en trois bandes contiguës (GPUI ne prend que deux
        // arrêts par dégradé) : .45 → .15 → .25 → .6, sans couture visible.
        let band = |top: f32, h: f32, a: f32, b: f32| {
            div()
                .absolute()
                .top(gpui::relative(top))
                .left_0()
                .right_0()
                .h(gpui::relative(h))
                .bg(gpui::linear_gradient(180.0, gpui::linear_color_stop(black(a), 0.0), gpui::linear_color_stop(black(b), 1.0)))
        };
        back = back.child(band(0.0, 0.30, 0.45, 0.15)).child(band(0.30, 0.40, 0.15, 0.25)).child(band(0.70, 0.30, 0.25, 0.60));
        page = page
            .child(back)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .size_full()
                    .child(close)
                    .children(bar)
                    .child(
                        // Le corps, avec un fondu en haut et en bas : les lignes qui sortent
                        // de l'écran s'effacent au lieu d'être coupées net.
                        div()
                            .relative()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .child(body)
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .right_0()
                                    .h(px(90.0))
                                    .bg(gpui::linear_gradient(180.0, gpui::linear_color_stop(black(0.55), 0.0), gpui::linear_color_stop(black(0.0), 1.0))),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .bottom_0()
                                    .left_0()
                                    .right_0()
                                    .h(px(110.0))
                                    .bg(gpui::linear_gradient(180.0, gpui::linear_color_stop(black(0.0), 0.0), gpui::linear_color_stop(black(0.55), 1.0))),
                            ),
                    ),
            );

        if anim {
            crate::motion::fade(page, "lyrics-screen", true)
        } else {
            page.into_any_element()
        }
    }
}

/// Une puce blanche des commandes de calage (sur le fond sombre).
fn chip_white(th: &crate::theme::Theme, id: &'static str, label: &str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .pad_xy(13.0, 7.0)
        .rounded_full()
        .border_1()
        .border_color(white(0.25))
        .bg(white(0.10))
        .text_size(px(th.rem(0.86)))
        .text_color(rgba(0xffffffff))
        .cursor_pointer()
        .hover(|s| s.bg(white(0.20)))
        .child(SharedString::from(label.to_string()))
}

/// Un message au centre de l'écran (rien en cours, introuvable, instrumental…).
fn empty_state(th: &crate::theme::Theme, icon_name: &str, title: &str, detail: &str, action: Option<AnyElement>) -> AnyElement {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_of(12.0)
        .px(px(24.0))
        .child(
            div()
                .size(px(64.0))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(white(0.10))
                .child(icon(icon_name, 26.0, rgba(0xffffffff))),
        )
        .child(div().text_size(px(th.rem(1.5))).font_weight(FontWeight::BOLD).child(SharedString::from(title.to_string())))
        .child(div().max_w(px(460.0)).text_center().text_size(px(th.rem(0.95))).text_color(white(0.7)).child(SharedString::from(detail.to_string())))
        .children(action)
        .into_any_element()
}
