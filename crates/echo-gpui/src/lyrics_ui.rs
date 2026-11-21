//! L'écran des paroles, comme dans la version Tauri : la pochette du morceau en fond,
//! floutée et assombrie, les lignes en grand au centre, la ligne chantée en surbrillance,
//! et le calage à la main pour les clips plus longs que le son.

use crate::app::{Echo, Now};
use crate::browse_ui::cover_fill;
use crate::theme::alpha;
use crate::ui::*;
use echo_core::lyrics::{self, Anchor, Line};
use gpui::{div, prelude::*, px, rgba, AnyElement, Context, FontWeight, Rgba, SharedString};

/// Un blanc translucide (l'écran des paroles est toujours sur fond sombre).
fn white(a: f32) -> Rgba {
    Rgba { a, ..rgba(0xffffffff) }
}

/// Un noir translucide.
fn black(a: f32) -> Rgba {
    Rgba { a, ..rgba(0x000000ff) }
}

/// Le fond : la pochette du morceau, très agrandie, floutée et assombrie.
/// GPUI 0.2.2 n'a pas de flou d'image : on l'obtient avec des copies décalées et très
/// transparentes, ce qui donne le même « halo de couleurs » que la version Tauri.
fn blurred_backdrop(th: &crate::theme::Theme, cover: Option<&std::path::PathBuf>) -> AnyElement {
    let layer = div()
        .absolute()
        .inset_0()
        .overflow_hidden()
        .bg(th.bg)
        // Assombrissement général, puis dégradé vertical comme la maquette Tauri.
        .child(div().absolute().inset_0().bg(black( 0.42)));
    match cover {
        Some(path) => {
            let mut stack = div().absolute().inset_0().overflow_hidden();
            // Neuf copies de la pochette, décalées et tronquées : un flou bon marché.
            for (i, (dx, dy)) in [(-3.0, -3.0), (0.0, -4.0), (3.0, -3.0), (-4.0, 0.0), (0.0, 0.0), (4.0, 0.0), (-3.0, 3.0), (0.0, 4.0), (3.0, 3.0)]
                .into_iter()
                .enumerate()
            {
                stack = stack.child(
                    div()
                        .absolute()
                        .top(px(dy * 9.0))
                        .left(px(dx * 9.0))
                        .right(px(-dx * 9.0))
                        .bottom(px(-dy * 9.0))
                        .opacity(if i == 4 { 0.30 } else { 0.10 })
                        .child(cover_fill(th, Some(path), 0.0)),
                );
            }
            layer.child(stack)
        }
        None => layer
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(gpui::linear_gradient(
                        160.0,
                        gpui::linear_color_stop(th.accent, 0.0),
                        gpui::linear_color_stop(th.accent2, 1.0),
                    ))
                    .opacity(0.30),
            )
            // Deux taches larges et très transparentes : le « halo » du flou, même sans photo.
            .child(div().absolute().left(px(-160.0)).top(px(-120.0)).size(px(620.0)).rounded_full().bg(th.accent).opacity(0.10))
            .child(div().absolute().right(px(-200.0)).bottom(px(-140.0)).size(px(700.0)).rounded_full().bg(th.accent2).opacity(0.09)),
    }
    .into_any_element()
}

impl Echo {
    pub fn lyrics_view(&mut self, cx: &mut Context<Self>, now: &Now) -> AnyElement {
        let th = self.th;
        let anim = self.anim();
        let current = self.current_row();
        let (title, artist, cover) = match current.map(|i| &self.items[i]) {
            Some(it) => (it.title.clone(), it.artist.clone(), it.cover.clone()),
            None => (SharedString::from("Nothing playing"), SharedString::from("—"), None),
        };

        // ---------------------------------------------------------------- en-tête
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
        let head = div()
            .relative()
            .flex()
            .items_center()
            .gap_of(14.0)
            .pad_xy(24.0, 16.0)
            .child(div().size(px(54.0)).flex_none().rounded(px(th.soft)).overflow_hidden().shadow_lg().child(cover_fill(&th, cover.as_ref(), th.soft)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().text_size(px(th.rem(1.1))).font_weight(FontWeight::SEMIBOLD).text_color(rgba(0xffffffff)).child(title.clone()))
                    .child(div().truncate().text_size(px(th.rem(0.9))).text_color(white( 0.7)).child(if artist.is_empty() { SharedString::from("—") } else { artist.clone() })),
            )
            .child({
                let mut tools = div().flex().items_center().gap_of(8.0);
                if synced {
                    let on = self.lyrics_calibrating;
                    tools = tools.child(
                        div()
                            .id("lyr-calibrate")
                            .flex()
                            .items_center()
                            .gap_of(6.0)
                            .pad_xy(12.0, 6.0)
                            .rounded_full()
                            .border_1()
                            .border_color(white( 0.25))
                            .bg(if on { rgba(0xffffffff) } else { white( 0.09) })
                            .text_color(if on { rgba(0x000000ff) } else { rgba(0xffffffff) })
                            .text_size(px(th.meta()))
                            .cursor_pointer()
                            .child(icon("clock", 14.0, if on { rgba(0x000000ff) } else { rgba(0xffffffff) }))
                            .child(if on { "Done" } else { "Sync" })
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.lyrics_calibrating = !this.lyrics_calibrating;
                                cx.notify();
                            })),
                    );
                }
                if !source.is_empty() {
                    tools = tools.child(div().text_size(px(th.meta())).text_color(white( 0.55)).child(source));
                }
                tools
                    .child(
                        div()
                            .id("lyr-close")
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(34.0))
                            .rounded(px(th.soft))
                            .text_color(rgba(0xffffffff))
                            .cursor_pointer()
                            .hover(|s| s.bg(white( 0.12)))
                            .child(icon("close", 18.0, rgba(0xffffffff)))
                            .on_click(cx.listener(|this, _e, _w, cx| {
                                this.lyrics_open = false;
                                cx.notify();
                            })),
                    )
            });

        // ------------------------------------------------------- barre de calage
        let bar: Option<AnyElement> = if synced && self.lyrics_calibrating {
            let anchored = !self.lyrics_anchors.is_empty();
            Some(
                div()
                    .relative()
                    .mx(px(24.0))
                    .mb(px(6.0))
                    .p(px(10.0))
                    .rounded(px(th.md))
                    .bg(black( 0.30))
                    .border_1()
                    .border_color(white( 0.12))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_of(12.0)
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(th.rem(0.86)))
                            .text_color(white( 0.85))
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
        let lyrics_anchor = &self.lyrics_anchors;
        let body: AnyElement = match &self.lyrics {
            Some(l) if l.synced.as_ref().is_some_and(|s| !s.is_empty()) => {
                let lines: &Vec<Line> = l.synced.as_ref().unwrap();
                // Le temps des paroles, calages compris.
                let t = lyrics::lyric_time(lyrics_anchor, now.position_ms).max(0) as u64;
                let cur = lines.iter().rposition(|line| line.ms <= t);
                if self.lyrics_active != cur {
                    // La ligne chantée vient au tiers haut de l'écran (+1 : l'espace du haut).
                    self.lyrics_active = cur;
                    if let Some(c) = cur {
                        self.lyrics_scroll.scroll_to_item(c + 1);
                    }
                }
                let mut list = div().id("lyrics-body").track_scroll(&self.lyrics_scroll).flex_1().min_h_0().overflow_y_scroll().flex().flex_col();
                // De l'air en haut et en bas : la ligne chantée peut venir au centre.
                list = list.child(div().h(px(260.0)).flex_none());
                for (i, Line { ms, text }) in lines.iter().enumerate() {
                    let dist = cur.map(|c| i.abs_diff(c));
                    let is_now = dist == Some(0);
                    let color = if is_now {
                        rgba(0xffffffff)
                    } else if dist == Some(1) {
                        white( 0.78)
                    } else {
                        white( if dist.is_some_and(|d| d < 4) { 0.45 } else { 0.32 })
                    };
                    let line_ms = *ms;
                    let calib = self.lyrics_calibrating;
                    let row = div()
                        .id(("lyr", i))
                        .w_full()
                        .max_w(px(980.0))
                        .mx_auto()
                        .px(px(28.0))
                        .mb(px(14.0))
                        .cursor_pointer()
                        .text_color(color)
                        .text_size(px(if is_now { th.rem(2.05) } else { th.rem(1.55) }))
                        .font_weight(if is_now { FontWeight::BOLD } else { FontWeight::SEMIBOLD })
                        .line_height(gpui::relative(1.28))
                        .hover(|s| s.text_color(white( 0.85)))
                        .on_click(cx.listener(move |this, _e, _w, cx| {
                            if this.lyrics_calibrating {
                                this.anchor_lyric(line_ms);
                                this.toast("Lyrics synced. Adjust again later if the clip cuts the song.");
                            } else {
                                let now = this.now.lock().unwrap().position_ms;
                                let target = echo_core::lyrics::file_time(&this.lyrics_anchors, line_ms, now);
                                if let Some(p) = &this.player {
                                    p.seek(target);
                                }
                                this.lyrics_active = None;
                            }
                            cx.notify();
                        }))
                        .child(if text.trim().is_empty() { SharedString::from("♪") } else { SharedString::from(text.clone()) });
                    list = list.child(if anim && is_now {
                        crate::motion::rise(row, SharedString::from(format!("lyr-now-{i}")), true)
                    } else if anim {
                        crate::motion::fade(row, SharedString::from(format!("lyr-{i}")), true)
                    } else {
                        row.into_any_element()
                    });
                }
                list.child(div().h(px(320.0)).flex_none()).into_any_element()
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
                            .max_w(px(820.0))
                            .py(px(40.0))
                            .px(px(28.0))
                            .text_size(px(th.rem(1.25)))
                            .font_weight(FontWeight::SEMIBOLD)
                            .line_height(gpui::relative(1.45))
                            .text_color(white( 0.88))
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
                    primary_btn(&th, "lyr-online", Some("search"), "Search online").on_click(cx.listener(|this, _e, _w, cx| {
                        this.settings.lyrics_online = true;
                        this.settings_changed(cx);
                        this.lyrics_for = None;
                        this.refresh_lyrics(cx);
                        cx.notify();
                    })).into_any_element()
                });
                empty_state(&th, "mic", "Lyrics not found", detail, action)
            }
        };

        let page = div()
            .id("lyrics-page")
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .text_color(rgba(0xffffffff))
            .child(blurred_backdrop(&th, cover.as_ref()))
            .child(head)
            .children(bar)
            .child(body);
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
        .pad_xy(12.0, 6.0)
        .rounded_full()
        .border_1()
        .border_color(white( 0.25))
        .bg(white( 0.10))
        .text_size(px(th.rem(0.82)))
        .text_color(rgba(0xffffffff))
        .cursor_pointer()
        .hover(|s| s.bg(white( 0.20)))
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
                .bg(white( 0.10))
                .child(icon(icon_name, 26.0, rgba(0xffffffff))),
        )
        .child(div().text_size(px(th.rem(1.4))).font_weight(FontWeight::BOLD).child(SharedString::from(title.to_string())))
        .child(div().max_w(px(460.0)).text_center().text_size(px(th.rem(0.92))).text_color(white( 0.7)).child(SharedString::from(detail.to_string())))
        .children(action)
        .into_any_element()
}
