//! Les pages Favorites, Recently played et Local folders : mêmes briques que la
//! bibliothèque (en-tête éditorial, cartes, tableaux), avec leurs propres données.

use crate::app::{Echo, Item};
use crate::browse::count_label;
use crate::ui::*;
use echo_core::store::Plays;
use gpui::{div, prelude::*, px, uniform_list, AnyElement, Context, MouseButton, FontWeight, SharedString};

/// « 2,486 » : séparateur de milliers à la française, sans dépendance.
pub fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

/// « 68.4 GB » : une taille de fichier lisible.
pub fn size_label(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut u = 0;
    while v >= 1024.0 && u + 1 < UNITS.len() {
        v /= 1024.0;
        u += 1;
    }
    if u == 0 {
        format!("{bytes} {}", UNITS[0])
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

/// Une carte de statistique : une valeur, un libellé, une icône.
pub fn stat_card(th: &crate::theme::Theme, icon_name: &str, value: &str, label: &str) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap_of(14.0)
        .flex_1()
        .min_w(px(180.0))
        .p(px(18.0))
        .rounded(px(th.md))
        .bg(th.surface)
        .child(icon(icon_name, 20.0, th.accent))
        .child(
            div()
                .min_w_0()
                .child(div().truncate().text_size(px(th.rem(1.1))).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(value.to_string())))
                .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(SharedString::from(label.to_string()))),
        )
}

/// L'en-tête éditorial d'une page : grand titre et sous-titre.
pub fn page_head(th: &crate::theme::Theme, title: &str, subtitle: &str, extra: Option<AnyElement>) -> gpui::Div {
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap_of(20.0)
        .mb_of(22.0)
        .child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(div().text_size(px(th.display())).font_weight(FontWeight::SEMIBOLD).child(SharedString::from(title.to_string())))
                .child(div().mt_of(4.0).text_size(px(th.meta())).text_color(th.muted).child(SharedString::from(subtitle.to_string()))),
        )
        .children(extra)
}

/// L'heure locale d'un horodatage epoch, sans dépendance de calendrier.
fn local_tm(seconds: u64) -> Option<(i32, u32, u32, u32, u32)> {
    let t: libc::time_t = seconds as libc::time_t;
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() {
        return None;
    }
    Some((tm.tm_year + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32, tm.tm_hour as u32, tm.tm_min as u32))
}

/// Le moment d'une écoute, en clair : « Today, 10:42 », « Yesterday », puis une date.
/// (Avant : l'âge de l'écoute était transformé en heure de la journée, ce qui donnait
/// n'importe quoi — à 10:42, une écoute du jour s'affichait « 13:18 ».)
pub fn when_label(seconds: u64) -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    if seconds == 0 {
        return "—".into();
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let age = now.saturating_sub(seconds);
    let day = 86_400;
    let days = age / day;
    let Some((year, month, mday, hour, minute)) = local_tm(seconds) else {
        return format!("{} days ago", days);
    };
    if days == 0 {
        format!("Today, {hour:02}:{minute:02}")
    } else if days == 1 {
        "Yesterday".into()
    } else if days < 7 {
        format!("{} days ago", days)
    } else {
        const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
        let mon = MONTHS.get(month.saturating_sub(1) as usize).copied().unwrap_or("—");
        let (cy, _cm) = match local_tm(now) {
            Some((y, m, _, _, _)) => (y, m),
            None => (year, month),
        };
        if cy == year {
            format!("{mon} {mday}")
        } else {
            format!("{mon} {mday}, {year}")
        }
    }
}

/// Les largeurs d'une liste de morceaux. L'en-tête et les lignes les partagent :
/// c'est ce qui empêche les colonnes de se décaler.
pub const ROW_NUM_W: f32 = 34.0;
pub const ROW_THUMB_W: f32 = 38.0;
pub const ROW_TIME_W: f32 = 64.0;
pub const ROW_ACTION_W: f32 = 30.0;
pub const ROW_GAP: f32 = 12.0;

/// Un en-tête de tableau : les colonnes d'une liste de morceaux, au gabarit de `pl_row`.
/// `mid` vide retire la colonne, comme la ligne qui n'a rien à y mettre.
pub fn table_head(th: &crate::theme::Theme, first: &str, mid: Option<&str>, last: &str) -> gpui::Div {
    let head = |label: &str| div().flex_1().min_w_0().child(SharedString::from(label.to_string()));
    div()
        .flex()
        .items_center()
        .gap_of(ROW_GAP)
        .pad4(8.0, 0.0, 8.0, 8.0)
        .border_b_1()
        .border_color(th.line)
        .text_size(px(th.label()))
        .font_weight(FontWeight::MEDIUM)
        .text_color(th.muted2)
        .child(div().w(px(ROW_NUM_W)).flex_none())
        .child(div().w(px(ROW_THUMB_W)).flex_none())
        .child(head(first))
        .children(mid.map(head))
        .child(div().w(px(ROW_TIME_W)).flex_none().text_right().child(SharedString::from(last.to_string())))
        .child(div().w(px(ROW_ACTION_W)).flex_none())
}

/// Un badge de format (« FLAC ») sur fond `chip`.
pub fn chip_label(th: &crate::theme::Theme, text: &str) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .pad_xy(8.0, 3.0)
        .rounded(px(th.soft * 0.6))
        .bg(th.chip)
        .text_size(px(th.rem(0.7)))
        .font_weight(FontWeight::MEDIUM)
        .text_color(th.muted)
        .child(SharedString::from(text.to_string()))
}

/// « FLAC · 24-bit » quand le fichier l'annonce, sinon son extension.
pub fn quality_badge(track: &echo_core::library::Track) -> Option<String> {
    let ext = track.path.rsplit('.').next().unwrap_or("").to_uppercase();
    let mut parts: Vec<String> = vec![ext];
    if track.bit_depth > 0 {
        parts.push(format!("{}-bit", track.bit_depth));
    }
    if track.sample_rate > 0 {
        parts.push(format!("{:.1} kHz", track.sample_rate as f32 / 1000.0));
    }
    if parts.len() == 1 && !track.lossless {
        return None;
    }
    Some(parts.join(" · "))
}

impl Echo {
    // ------------------------------------------------------------- Favorites

    // ------------------------------------------------------- Recently played

    pub fn recent_view(&self, cx: &mut Context<Self>, _vw: f32) -> AnyElement {        let th = self.th;
        let mut played: Vec<(usize, &Plays)> = self
            .stats
            .plays
            .iter()
            .filter(|(_, p)| p.last > 0)
            .filter_map(|(id, p)| self.index_of.get(id).map(|&row| (row, p)))
            .collect();
        played.sort_by(|a, b| b.1.last.cmp(&a.1.last));
        played.truncate(200);
        if played.is_empty() {
            return div()
                .flex()
                .flex_col()
                .size_full()
                .child(page_head(&th, "Recently played", "What you have been listening to.", None))
                .child(div().mt_of(30.0).text_size(px(th.meta())).text_color(th.muted2).child("Nothing played yet."))
                .into_any_element();
        }
        let rows: Vec<usize> = played.iter().map(|&(r, _)| r).collect();
        let all = std::rc::Rc::new(rows.clone());
        let list = uniform_list(
            "recent-list",
            rows.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _w, cx| {
                let th = this.th;
                let cur = this.current_row();
                range
                    .map(|k| {
                        let row = rows[k];
                        let it: &Item = &this.items[row];
                        let is_cur = cur == Some(row);
                        let hover = th.hover;
                        let list = all.clone();
                        let when = this.stats.plays.get(&it.id).map(|p| when_label(p.last)).unwrap_or_default();
                        let rowd = div()
                            .id(("recent-row", k))
                            .flex()
                            .items_center()
                            .gap_of(14.0)
                            .w_full()
                            .h(px(56.0))
                            .pad_xy(10.0, 0.0)
                            .rounded(px(th.soft))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                this.play_rows(&list, Some(row), false);
                                cx.notify();
                            }))
                            .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                                this.open_menu(row, ev.position, None, None);
                                cx.notify();
                            }))
                            .child(div().w(px(92.0)).flex_none().text_size(px(th.mono())).text_color(th.muted2).child(SharedString::from(when)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .items_center()
                                    .gap_of(12.0)
                                    .child(div().size(px(38.0)).flex_none().rounded(px(th.soft)).overflow_hidden().bg(th.line).children(it.thumb.as_ref().map(|p| div().size_full().child(fit_img(p, th.soft)))))
                                    .child(
                                        div()
                                            .min_w_0()
                                            .child(div().truncate().text_size(px(th.body())).text_color(if is_cur { th.accent } else { th.text }).child(it.title.clone()))
                                            .child(div().truncate().text_size(px(th.meta())).text_color(th.muted).child(it.artist.clone())),
                                    ),
                            )
                            .child(div().flex_1().min_w_0().truncate().text_size(px(th.meta())).text_color(th.muted2).child(it.album.clone()))
                            .child(div().w(px(90.0)).flex_none().text_right().text_size(px(th.mono())).text_color(th.muted2).child(it.duration.clone()));
                        if is_cur { rowd.bg(th.highlight) } else { rowd.hover(move |s| s.bg(hover)) }
                    })
                    .collect()
            }),
        )
        .flex_1()
        .min_h_0();

        // L'en-tête reprend les largeurs exactes des lignes ci-dessous (quand, titre+album, durée).
        let when_w = 92.0;
        let head = div()
            .flex()
            .items_center()
            .gap_of(14.0)
            .pad4(10.0, 0.0, 10.0, 10.0)
            .border_b_1()
            .border_color(th.line)
            .text_size(px(th.label()))
            .font_weight(FontWeight::MEDIUM)
            .text_color(th.muted2)
            .child(div().w(px(when_w)).flex_none().child("WHEN"))
            .child(div().flex_1().min_w_0().child("TITLE"))
            .child(div().flex_1().min_w_0().child("ALBUM"))
            .child(div().w(px(90.0)).flex_none().text_right().child("TIME"));

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(page_head(&th, "Recently played", "What you have been listening to.", None))
            .child(head)
            .child(list)
            .into_any_element()
    }

    // --------------------------------------------------------- Local folders

    pub fn folders_view(&self, cx: &mut Context<Self>, _vw: f32) -> AnyElement {
        let th = self.th;
        let folders = self.settings.folders.clone();
        let files = self.items.len();
        let bytes: u64 = self.core.values().map(|t| t.size).sum();
        // Trois cartes qui passent à la ligne quand la place manque (tiroir ouvert,
        // fenêtre étroite) au lieu de déborder sur la droite.
        let stats = div()
            .flex()
            .flex_wrap()
            .gap_of(12.0)
            .mb_of(24.0)
            .child(stat_card(&th, "folder", &format!("{}", folders.len()), "watched folders"))
            .child(stat_card(&th, "note", &thousands(files as u64), "audio files"))
            .child(stat_card(&th, "library", &size_label(bytes), "on this device"));

        let mut left = div().flex().flex_col().gap_of(4.0).w(px(280.0)).flex_none().child(
            div().mb_of(8.0).text_size(px(th.label())).font_weight(FontWeight::MEDIUM).text_color(th.muted2).child("WATCHED LOCATIONS"),
        );
        let active = self.folder_open.clone().or_else(|| folders.first().cloned());
        for (i, f) in folders.iter().enumerate() {
            let on = active.as_deref() == Some(f.as_str());
            let path = f.clone();
            left = left.child(
                div()
                    .id(("folder-row", i))
                    .flex()
                    .items_center()
                    .gap_of(10.0)
                    .p(px(10.0))
                    .rounded(px(th.soft))
                    .cursor_pointer()
                    .bg(if on { th.highlight } else { th.surface })
                    .hover(|s| s.bg(th.surface2))
                    .on_click(cx.listener(move |this, _e, _w, cx| {
                        this.folder_open = Some(path.clone());
                        cx.notify();
                    }))
                    .child(icon("folder", 16.0, if on { th.accent } else { th.muted }))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(th.body())).child(SharedString::from(f.clone()))),
            );
        }
        left = left.child(
            div().mt_of(10.0).child(
                ghost_btn(&th, "folders-add", Some("plus"), "Add folder", false).on_click(cx.listener(|this, _e, _w, cx| this.add_folders(cx))),
            ),
        );

        let head = div()
            .flex()
            .items_center()
            .gap_of(14.0)
            .pad4(0.0, 0.0, 0.0, 10.0)
            .child(div().flex_1().min_w_0().child(div().text_size(px(th.section())).font_weight(FontWeight::SEMIBOLD).child(count_label(files))))
            .child(ghost_btn(&th, "folders-rescan", Some("refresh"), "Rescan", false).on_click(cx.listener(|this, _e, _w, cx| {
                this.rescan(cx);
                cx.notify();
            })));

        // Le dossier ouvert d'abord : ses fichiers, dans l'ordre de la bibliothèque.
        let active = active.unwrap_or_default();
        let names: Vec<(usize, String, String)> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, it)| self.core.get(&it.id).is_some_and(|t| t.path.starts_with(&active)))
            .map(|(i, it)| {
                // L'extension vient du chemin du fichier, pas de son identifiant.
                let ext = self.core.get(&it.id).map(|t| t.path.rsplit('.').next().unwrap_or("").to_uppercase()).unwrap_or_default();
                (i, it.title.to_string(), ext)
            })
            .collect();
        let table = uniform_list(
            "folder-files",
            names.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _w, cx| {
                let th = this.th;
                range
                    .map(|k| {
                        let (row, title, ext) = &names[k];
                        let row = *row;
                        let it = &this.items[row];
                        div()
                            .id(("file-row", k))
                            .flex()
                            .items_center()
                            .gap_of(14.0)
                            .w_full()
                            .h(px(46.0))
                            .pad_xy(10.0, 0.0)
                            .border_b_1()
                            .border_color(th.line)
                            .cursor_pointer()
                            .hover(move |s| s.bg(th.hover))
                            .on_click(cx.listener(move |this, _e, _w, cx| {
                                this.play_from_list(row);
                                cx.notify();
                            }))
                            .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &gpui::MouseDownEvent, _w, cx| {
                                this.open_menu(row, ev.position, None, None);
                                cx.notify();
                            }))
                            .child(icon("note", 15.0, th.muted2))
                            .child(div().flex_1().min_w_0().truncate().text_size(px(th.body())).child(SharedString::from(title.clone())))
                            .child(div().w(px(70.0)).flex_none().text_size(px(th.mono())).text_color(th.muted2).child(SharedString::from(ext.clone())))
                            .child(div().w(px(90.0)).flex_none().text_right().text_size(px(th.mono())).text_color(th.muted2).child(it.duration.clone()))
                    })
                    .collect()
            }),
        )
        .flex_1()
        .min_h_0();

        div()
            .flex()
            .flex_col()
            .size_full()
            .child(page_head(
                &th,
                "Local folders",
                "Your collection, exactly where you left it.",
                // « Add folder » est déjà dans la barre du haut, et dans la liste juste dessous.
                None,
            ))
            .child(stats)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .gap_of(24.0)
                    .child(left)
                    .child(div().flex().flex_col().flex_1().min_w_0().child(head).child(table)),
            )
            .into_any_element()
    }
}
