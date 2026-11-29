//! La page Réglages : six rubriques (Apparence, Lecture, Bibliothèque, Système, Données,
//! À propos).

use crate::app::Echo;
use crate::theme::{alpha, Theme};
use crate::ui::*;
use echo_core::store::Settings;
use gpui::{
    div, prelude::*, px, AnyElement, Context, Div, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, SharedString,
    Stateful,
};

pub const SECTIONS: [(&str, &str); 6] = [("Appearance", "palette"), ("Playback", "headphones"), ("Library", "library"), ("System", "settings"), ("Data", "history"), ("About", "dashboard")];

const FORMAT_NAMES: [(&str, &str); 1] = [("autres", "Other")];

fn card(th: &Theme, rows: Vec<AnyElement>) -> Div {
    let n = rows.len();
    let mut c = div().flex().flex_col().pad_xy(16.0, 2.0).rounded(px(th.md)).bg(th.surface2).border_1().border_color(th.line);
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
    row_with_icon(th, None, label, desc, control)
}

/// Une ligne de réglage, avec l'icône de sa famille à gauche.
fn row_with_icon(th: &Theme, ic: Option<&'static str>, label: &str, desc: &str, control: impl IntoElement) -> Div {
    div()
        .flex()
        // Si la place manque, le contrôle passe sous le libellé au lieu de l'écraser
        // en colonne d'une lettre.
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap_of(16.0)
        .pad_xy(0.0, 12.0)
        .child(
            div()
                .flex()
                .items_center()
                .gap_of(12.0)
                .flex_1()
                .min_w_0()
                .children(ic.map(|ic| div().size(px(30.0)).flex_none().flex().items_center().justify_center().rounded(px(th.soft)).bg(th.surface2).child(icon(ic, 15.0, th.muted))))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_size(px(th.rem(0.9))).child(SharedString::from(label.to_string())))
                        .child(div().mt_of(2.0).text_size(px(th.rem(0.8))).text_color(th.muted).line_height(gpui::relative(1.45)).child(SharedString::from(desc.to_string()))),
                ),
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
        let theme = self.seg_row(cx, "theme", &[("system", "System"), ("light", "Light"), ("dark", "Dark")], s.theme.clone(), |s, v| s.theme = v.into());
        let n = (((width + 10.0) / 138.0).floor() as usize).clamp(1, 4);
        let cw = (width - 10.0 * (n as f32 - 1.0)) / n as f32;

        // Palettes : trois pastilles de couleur et le nom.
        let mut swatches = div().flex().flex_wrap().gap_of(10.0);
        for (i, &(id, name, colors)) in crate::theme::PALETTES.iter().enumerate() {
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
                    .bg(th.surface2)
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

        let radius = div()
            .flex()
            .items_center()
            .gap_of(10.0)
            .w(px(190.0))
            .child(
                self.draggable(
                    cx,
                    slider_track(&th, "radius", s.radius as f32 / 20.0, &self.radius_spot),
                    &self.radius_spot,
                    |this, r, cx| this.set_radius(r, cx),
                    |this, cx| this.settings_changed(cx),
                ),
            )
            .child(div().text_size(px(th.rem(0.78))).text_color(th.muted2).child(format!("{} px", s.radius)));
        let size = self.seg_row(cx, "tsize", &[("petit", "Small"), ("normal", "Normal"), ("grand", "Large")], s.text_size.clone(), |s, v| s.text_size = v.into());
        let zoom = self.seg_row(cx, "zoom", &[("90", "90%"), ("100", "100%"), ("110", "110%"), ("125", "125%")], s.zoom.to_string(), |s, v| s.zoom = v.parse().unwrap_or(100));
        let font = self.seg_row(
            cx,
            "fontsel",
            &[("geist", "Geist"), ("system", "System")],
            s.font.clone(),
            |s, v| s.font = v.into(),
        );

        div()
            .flex()
            .flex_col()
            .child(heading(&th, "Appearance", true))
            .child(card(&th, vec![row_with_icon(&th, Some("palette"), "Theme", "Follow the system, or force light / dark", theme).into_any_element()]))
            .child(heading(&th, "Palette", false))
            .child(swatches)
            .child(heading(&th, "Display", false))
            .child(card(
                &th,
                vec![
                    row_with_icon(&th, Some("sparkles"), "Animations", "Soft transitions when a page opens", self.sw(cx, "animations", s.animations, |s, v| s.animations = v)).into_any_element(),
                    row_with_icon(&th, Some("album"), "Show covers", "Otherwise a note stands in for the artwork", self.sw(cx, "show_covers", s.show_covers, |s, v| s.show_covers = v)).into_any_element(),
                    row_with_icon(&th, Some("grid"), "Rounded corners", "Shape of cards and artwork", radius).into_any_element(),
                    row_with_icon(&th, Some("note"), "Text size", "Applies to the whole app", size).into_any_element(),
                    row_with_icon(&th, Some("expand"), "Zoom", "Scale of the whole interface", zoom).into_any_element(),
                    row_with_icon(&th, Some("palette"), "Typeface", "Geist, or the font of your system", font).into_any_element(),
                ],
            ))
    }

    fn set_radius(&mut self, ratio: f32, cx: &mut Context<Self>) {
        let r = (ratio * 20.0).round() as u32;
        if r != self.settings.radius {
            // Aperçu en direct ; le disque n'est écrit qu'au relâchement (settings_changed).
            self.settings.radius = r;
            self.restyle();
            cx.notify();
        }
    }

    fn sec_lecture(&self, cx: &mut Context<Self>) -> Div {
        let th = self.th;
        let s = &self.settings;
        let repeat = self.seg_row(cx, "repeat", &[("off", "None"), ("all", "Queue"), ("one", "One song")], s.repeat_default.clone(), |s, v| s.repeat_default = v.into());
        let skip = self.chips(cx, "skip", &[("5", "5 s"), ("10", "10 s"), ("30", "30 s")], s.skip_seconds.to_string(), |s, v| s.skip_seconds = v.parse().unwrap_or(10));
        let xfade = self.seg_row(cx, "xfade", &[("0", "None"), ("3", "3 s"), ("6", "6 s"), ("10", "10 s")], s.crossfade.to_string(), |s, v| s.crossfade = v.parse().unwrap_or(0));
        let visual = self.seg_row(cx, "visual", &[("bars", "Bars"), ("wave", "Wave"), ("off", "None")], s.visualizer.clone(), |s, v| s.visualizer = v.into());
        let eq = self.chips(cx, "eq", &[("flat", "Flat"), ("bass", "Bass"), ("rap", "Rap"), ("vocal", "Vocal"), ("treble", "Treble"), ("acoustic", "Acoustic")], s.eq.clone(), |s, v| s.eq = v.into());
        let prefer = self.seg_row(cx, "prefer", &[("auto", "Auto"), ("album", "Album"), ("single", "Single")], s.covers_prefer.clone(), |s, v| s.covers_prefer = v.into());
        div()
            .flex()
            .flex_col()
            .child(heading(&th, "Playback", true))
            .child(card(
                &th,
                vec![
                    row_with_icon(&th, Some("history"), "Resume the last song", "On open, playback resumes where you left it", self.sw(cx, "resume", s.resume_last, |s, v| s.resume_last = v)).into_any_element(),
                    row_with_icon(&th, Some("clock"), "Remember the position", "Even in the middle of a song", self.sw(cx, "rempos", s.remember_position, |s, v| s.remember_position = v)).into_any_element(),
                    row_with_icon(&th, Some("shuffle"), "Shuffle on startup", "Start in shuffle mode", self.sw(cx, "shufdef", s.shuffle_default, |s, v| s.shuffle_default = v)).into_any_element(),
                    row_with_icon(&th, Some("next"), "Skip to the next one on error", "If a file cannot be read, carry on", self.sw(cx, "onerror", s.next_on_error, |s, v| s.next_on_error = v)).into_any_element(),
                    row_with_icon(&th, Some("repeat"), "Default repeat", "What Groove does at the end of a song", repeat).into_any_element(),
                    row_with_icon(&th, Some("prev"), "Seek step", "Length of the buttons and arrow keys", skip).into_any_element(),
                    row_with_icon(&th, Some("waveform"), "Crossfade", "The next song starts softly as the other fades out", xfade).into_any_element(),
                ],
            ))
            .child(heading(&th, "Sound", false))
            .child(card(
                &th,
                vec![
                    row_with_icon(&th, Some("volume_high"), "Volume normalisation", "Evens out level differences between songs, without ever clipping", self.sw(cx, "loudness", s.loudness, |s, v| s.loudness = v)).into_any_element(),
                    row_with_icon(&th, Some("gauge"), "Speed & effects", "Speed, pitch, « slowed + reverb », and the per-song volume. Also on the button next to the lyrics.", ghost_btn(&th, "set-sound", Some("gauge"), "Adjust", false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.sound_open = true;
                        cx.notify();
                    }))).into_any_element(),
                    row_with_icon(&th, Some("waveform"), "Visualizer", "The sound made visible under the current song and behind the lyrics", visual).into_any_element(),
                    row_with_icon(&th, Some("sliders"), "Equalizer", "Sound colour, applied to every song", eq).into_any_element(),
                ],
            ))
            .child(heading(&th, "Lyrics, artwork and photos", false))
            .child(card(
                &th,
                vec![
                    row_with_icon(&th, Some("mic"), "Look up lyrics online", "On LRCLIB, an open database, when the file has none. Only artist, title and duration are sent.", self.sw(cx, "lyr-online", s.lyrics_online, |s, v| s.lyrics_online = v)).into_any_element(),
                    row_with_icon(&th, Some("album"), "Look up artwork online", "For songs without artwork or with a clip still: MusicBrainz and Cover Art Archive (open databases), Deezer as a fallback. Only artist, title and album are sent.", self.sw(cx, "cov-online", s.covers_online, |s, v| s.covers_online = v)).into_any_element(),
                    row_with_icon(&th, Some("user"), "Artist photos online", "For the Artists view: the artist photo from Deezer, only when the name matches exactly. Only the artist name is sent.", self.sw(cx, "art-photos", s.artist_photos, |s, v| s.artist_photos = v)).into_any_element(),
                    row_with_icon(&th, Some("album"), "Preferred artwork", "Auto: the album artwork when it is in the file tags, otherwise the single's", prefer).into_any_element(),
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
            folders.push(path_row(&th, vec![div().text_size(px(th.rem(0.78))).text_color(th.muted2).child("No folders yet. Add the one where you keep your music.").into_any_element()]).into_any_element());
        }
        folders.push(
            path_row(
                &th,
                vec![
                    primary_btn(&th, "set-add-folder", Some("plus"), "Add folder").on_click(cx.listener(|this, _e, _w, cx| this.add_folders(cx))).into_any_element(),
                    div().text_size(px(th.rem(0.78))).text_color(th.muted2).child("Files are read in place, nothing is copied.").into_any_element(),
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
                    // Un seul format doit rester : sans lui, le scan ne retient rien et
                    // réécrit une bibliothèque vide.
                    if this.settings.formats.len() > 1 {
                        this.settings.formats.remove(p);
                    } else {
                        this.toast("Keep at least one format.");
                    }
                } else {
                    this.settings.formats.push(f.clone());
                }
                echo_core::store::save_settings(&this.dirs.config, &this.settings);
                this.rescan(cx);
                cx.notify();
            }))
        }));
        let mo = format!("{} MB on disk", format!("{:.1}", self.cache_bytes() as f64 / 1_048_576.0).replace('.', ","));
        div()
            .flex()
            .flex_col()
            .child(heading(&th, "Library", true))
            .child(card(&th, folders))
            .child(heading(&th, "Accepted formats", false))
            .child(card(
                &th,
                vec![
                    row_with_icon(&th, Some("list"), "Extensions the library reads", "Uncheck what you would rather not see", formats).into_any_element(),
                    row_with_icon(&th, Some("refresh"), "Refresh on startup", "Checks the library on every open", self.sw(cx, "refresh", s.refresh_on_start, |s, v| s.refresh_on_start = v)).into_any_element(),
                    row_with_icon(&th, Some("folder"), "Add new songs automatically", "A file added, moved or removed in your folders is picked up on its own", self.sw(cx, "watch", s.watch, |s, v| s.watch = v)).into_any_element(),
                ],
            ))
            .child(heading(&th, "Duplicates", false))
            .child(card(&th, vec![row_with_icon(&th, Some("search"), "Find duplicates", "The same song in several files (MP3 and FLAC, a clip downloaded twice…): choose which ones to hide", ghost_btn(&th, "dups", Some("search"), "Find", false).on_click(cx.listener(|this, _e, _w, cx| {
                this.open_dups();
                cx.notify();
            }))).into_any_element()]))
            .child(heading(&th, "Cached artwork", false))
            .child(card(&th, vec![row_with_icon(&th, Some("trash"), "Cache (thumbnails and online artwork)", &mo, ghost_btn(&th, "clear-cache", None, "Clear", false).on_click(cx.listener(|this, _e, _w, cx| {
                this.clear_cache(cx);
                cx.notify();
            }))).into_any_element()]))
            .child(div().mt_of(10.0).child(card(&th, vec![row_with_icon(&th, Some("refresh"), "Rescan folders", "Useful after adding files", ghost_btn(&th, "set-rescan", Some("refresh"), "Rescan", false).on_click(cx.listener(|this, _e, _w, cx| {
                this.rescan(cx);
                cx.notify();
            }))).into_any_element()])))
    }

    fn sec_systeme(&self, cx: &mut Context<Self>) -> Div {
        let th = self.th;
        let s = &self.settings;
        let close_val = if s.ask_before_quit { "ask" } else { "quit" };
        let close_opts: &'static [(&'static str, &'static str)] = &[("quit", "Quit"), ("ask", "Ask")];
        let close = self.seg_row(cx, "close", close_opts, close_val.to_string(), |s, v| s.ask_before_quit = v == "ask");
        let keep = self.sw(cx, "keep-on-close", s.keep_on_close, |s, v| s.keep_on_close = v);
        let updates = self.seg_row(cx, "updates", &[("auto", "Automatic"), ("notify", "Notify me"), ("off", "Never")], s.updates.clone(), |s, v| s.updates = v.into());
        let (status, check_label) = match &self.update_note {
            Some(t) => (t.clone(), "Check now"),
            None => (format!("Version {}", env!("CARGO_PKG_VERSION")), "Check now"),
        };
        div()
            .flex()
            .flex_col()
            .child(heading(&th, "System", true))
            .child(card(
                &th,
                vec![
                    row_with_icon(&th, Some("headphones"), "Media keys", "The play / next keys on your keyboard", self.sw(cx, "mediakeys", s.media_keys, |s, v| s.media_keys = v)).into_any_element(),
                    row_with_icon(&th, Some("dashboard"), "Start with the session", "Groove opens when the computer starts", self.sw(cx, "autostart", s.autostart, |s, v| s.autostart = v)).into_any_element(),
                    set_row(&th, "Tray icon", "Play, next, previous and back to the window, from the tray", self.sw(cx, "tray", s.tray, |s, v| s.tray = v)).into_any_element(),
                    set_row(&th, "Notification on every song", "A small banner when the song changes and Groove is in the background", self.sw(cx, "notify", s.notify, |s, v| s.notify = v)).into_any_element(),
                    set_row(&th, "Discord status", "Shows « Listening to… » with the title, artist and artwork on your Discord profile. The artwork is looked up on Deezer (only artist and title are sent); without a match, the Groove logo.", self.sw(cx, "discord", s.discord, |s, v| s.discord = v)).into_any_element(),
                    set_row(&th, "When I close the window", "What the close button does", close).into_any_element(),
                    set_row(&th, "Keep playing when closed", "While music plays, closing minimizes the window instead of quitting. “Quit” in the tray stops it.", keep).into_any_element(),
                ],
            ))
            .child(heading(&th, "Updates", false))
            .child(card(
                &th,
                vec![
                    row_with_icon(&th, Some("download"), "Updates", "Signed releases: a file that does not come from Groove is refused", updates).into_any_element(),
                    set_row(&th, "Installed version", &status, ghost_btn(&th, "check-update", Some("refresh"), check_label, false).on_click(cx.listener(|this, _e, _w, cx| this.check_update(cx)))).into_any_element(),
                ],
            ))
    }

    fn sec_donnees(&self, cx: &mut Context<Self>) -> Div {
        let th = self.th;
        let dir = self.dirs.config.to_string_lossy().replace(&std::env::var("HOME").unwrap_or_default(), "~");
        div()
            .flex()
            .flex_col()
            .child(heading(&th, "Data", true))
            .child(card(
                &th,
                vec![
                    path_row(&th, vec![path_box(&th, &dir).into_any_element(), ghost_btn(&th, "open-config", Some("folder"), "Open folder", false).on_click(cx.listener(|this, _e, _w, _cx| this.open_path(this.dirs.config.clone()))).into_any_element()]).into_any_element(),
                    set_row(
                        &th,
                        "Settings backup",
                        "A file you can keep aside",
                        div()
                            .flex()
                            .gap_of(8.0)
                            .child(ghost_btn(&th, "export-settings", Some("share"), "Export…", false).on_click(cx.listener(|this, _e, _w, cx| this.export_settings(cx))))
                            .child(ghost_btn(&th, "import-settings", Some("download"), "Import…", false).on_click(cx.listener(|this, _e, _w, cx| this.import_settings(cx)))),
                    )
                    .into_any_element(),
                    set_row(&th, "Reset settings", "Puts everything back to default", ghost_btn(&th, "reset-settings", None, "Reset", false).text_color(th.danger).border_color(alpha(th.danger, 0.35)).on_click(cx.listener(|this, _e, _w, cx| {
                        this.ask_reset();
                        cx.notify();
                    }))).into_any_element(),
                ],
            ))
    }

    fn sec_about(&self) -> Div {
        let th = self.th;
        let fact = |ic: &'static str, t: &'static str| div().flex().items_center().gap_of(7.0).text_size(px(th.rem(0.78))).text_color(th.muted).child(icon(ic, 13.0, th.muted)).child(t);
        div().flex().flex_col().child(heading(&th, "About", true)).child(card(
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
                        .bg(th.accent)
                        .child(icon("waveform", 24.0, th.accent_ink)),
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
                                .child("Groove")
                                .child(div().pad_xy(8.0, 2.0).rounded_full().border_1().border_color(th.line2).text_size(px(th.rem(0.68))).font_weight(FontWeight::NORMAL).text_color(th.muted2).child(env!("CARGO_PKG_VERSION"))),
                        )
                        .child(div().mt_of(6.0).text_size(px(th.rem(0.84))).text_color(th.muted).child("A music player for your own files, on your own computer."))
                        .child(div().flex().flex_wrap().gap_of(12.0).mt_of(14.0).child(fact("dashboard", "Light on memory")).child(fact("check", "Free and open source")).child(fact("sparkles", "Hugeicons")).child(fact("magic", "Geist typeface")))
                        .child(div().mt_of(15.0).pad_xy(13.0, 11.0).rounded(px(th.soft)).bg(alpha(th.accent, 0.09)).text_size(px(th.rem(0.82))).child("No account, no ads, no tracking: everything stays with you.")),
                )
                .into_any_element()],
        ))
    }

    pub fn settings_view(&self, cx: &mut Context<Self>, vw: f32, _in_sheet: bool) -> AnyElement {
        let th = self.th;
        // Le tiroir de droite prend sa place : on ne compte pas que la fenêtre.
        // La colonne des rubriques (196 px) et l'écart de 24 px sont retirés aussi.
        let width = (self.content_width(vw) - 196.0 - 24.0).clamp(280.0, 900.0);
        // La rubrique allumée suit le défilement : celle dont le titre est passé en haut.
        // (Avant, elle restait sur « Appearance » jusqu'au prochain clic.)
        let top = self.settings_scroll.top_item();
        let active = top.saturating_sub(2).min(SECTIONS.len().saturating_sub(1));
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
            .flex_1()
            .min_w_0()
            .h_full()
            .w_full()
            .pb(px(40.0))
            .child(div().text_size(px(th.display())).font_weight(FontWeight::SEMIBOLD).child("Make it sound like you."))
            .child(div().mt_of(6.0).text_size(px(th.meta())).text_color(th.muted).child("Your music stays local. Your listening stays personal."));
        for (_i, s) in sections.into_iter().enumerate() {
            // Toutes les rubriques ont la même largeur : une animation sur la seule
            // rubrique active créait un conteneur plus étroit, d'où deux largeurs
            // visibles en même temps et le chevauchement au scroll.
            body = body.child(div().mt_of(30.0).w_full().child(div().w_full().child(s)));
        }
        div()
            .flex()
            .size_full()
            .gap_of(24.0)
            .child(div().w(px(196.0)).flex_none().child(self.settings_nav(cx, active)))
            // Le contenu garde une largeur de lecture confortable, centré dans la place.
            .child(div().flex().flex_1().min_w_0().justify_center().child(div().w_full().max_w(px(width)).child(body.into_any_element())))
            .into_any_element()
    }

    /// Les rubriques des réglages, sous le menu (barre latérale, disposition normale).
    pub fn settings_nav(&self, cx: &mut Context<Self>, active: usize) -> Div {
        let th = self.th;
        let mut nav = div().flex().flex_col().gap_of(2.0).flex_1().pt(px(6.0)).pad4(0.0, 10.0, 0.0, 0.0);
        for (i, (name, ic)) in SECTIONS.iter().enumerate() {
            let on = active == i;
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
