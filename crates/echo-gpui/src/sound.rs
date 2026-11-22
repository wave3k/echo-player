//! La fenêtre « Vitesse et effets » : vitesse, tonalité liée, réverbération et volume propre
//! au morceau. Porté de renderSoundPop (app.js) et de la section 23 de styles.css.

use crate::app::Echo;
use crate::theme::alpha;
use crate::ui::*;
use gpui::{deferred, div, prelude::*, px, AnyElement, BoxShadow, Context, Div, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, SharedString};

/// Nombre à la française : « 0,85 ».
fn fr(n: f64, digits: usize) -> String {
    format!("{:.*}", digits, n).replace('.', ",")
}

fn semitones(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r == 0.0 {
        return "original".into();
    }
    let n = r.abs();
    format!("{}{} semitone{}", if r > 0.0 { "+" } else { "−" }, fr(n, if n.fract() == 0.0 { 0 } else { 1 }), if n >= 2.0 { "s" } else { "" })
}

fn db_label(v: f32) -> String {
    if v == 0.0 {
        return "0 dB".into();
    }
    let n = v.abs() as f64;
    format!("{}{} dB", if v > 0.0 { "+" } else { "−" }, fr(n, if n.fract() == 0.0 { 0 } else { 1 }))
}

const PRESETS: [(&str, &str, f64, bool, u32); 3] = [("normal", "Normal", 1.0, false, 0), ("slowed", "Slowed + reverb", 0.85, true, 35), ("spedup", "Sped up", 1.2, true, 0)];

impl Echo {
    fn linked_now(&self) -> bool {
        let caps = self.player.as_ref().map(|p| p.caps()).unwrap_or_default();
        self.settings.pitch_linked && caps.vinyl
    }

    /// Vitesse à laquelle la musique avance vraiment.
    pub fn sound_rate(&self) -> f64 {
        let caps = self.player.as_ref().map(|p| p.caps()).unwrap_or_default();
        if !caps.tempo && !self.linked_now() {
            return 1.0;
        }
        self.settings.speed
    }

    /// Vitesse changée ou réverbération active : les boutons du son s'allument.
    pub fn sound_effect(&self) -> bool {
        let caps = self.player.as_ref().map(|p| p.caps()).unwrap_or_default();
        self.sound_rate() != 1.0 || (caps.reverb && self.settings.reverb > 0)
    }

    /// Le petit repère sur le bouton : la vitesse, ou un point quand seule la réverbération joue.
    pub fn sound_badge(&self) -> Option<Div> {
        if !self.sound_effect() {
            return None;
        }
        let th = self.th;
        let rate = self.sound_rate();
        Some(if rate != 1.0 {
            div().absolute().right(px(-6.0)).top(px(-4.0)).pad_xy(5.0, 1.0).rounded(px(10.0)).bg(th.accent).text_color(th.accent_ink).text_size(px(th.rem(0.6))).font_weight(FontWeight::SEMIBOLD).child(format!("{}×", fr(rate, 2)))
        } else {
            div().absolute().right(px(2.0)).top(px(2.0)).size(px(7.0)).rounded_full().bg(th.accent)
        })
    }

    pub fn toggle_sound(&mut self) {
        self.sound_open = !self.sound_open;
    }

    fn set_sound(&mut self, cx: &mut Context<Self>, speed: f64, linked: bool, reverb: u32) {
        let s = &mut self.settings;
        if (s.speed - speed).abs() < 1e-9 && s.pitch_linked == linked && s.reverb == reverb {
            return;
        }
        s.speed = speed;
        s.pitch_linked = linked;
        s.reverb = reverb;
        self.settings_changed(cx);
    }

    /// Vitesse au clavier : `[` et `]` (ou `^` et `$` en AZERTY).
    pub fn nudge_speed(&mut self, delta: f64) {
        let caps = self.player.as_ref().map(|p| p.caps()).unwrap_or_default();
        if !caps.tempo && !self.linked_now() {
            return;
        }
        let speed = (((self.settings.speed + delta) * 100.0).round() / 100.0).clamp(0.5, 2.0);
        self.settings.speed = speed;
        echo_core::store::save_settings(&self.dirs.config, &self.settings);
        if let Some(p) = &self.player {
            p.configure(&self.settings);
        }
        self.toast(format!("Speed: {}×", fr(speed, 2)));
    }

    fn track_gain(&self) -> f32 {
        self.current_row().and_then(|r| self.overrides.get(&self.items[r].id)).and_then(|o| o.gain_db).unwrap_or(0.0)
    }

    /// Volume propre au morceau en cours. Appliqué au moteur à chaque pas (c'est ce qu'on
    /// entend), mais enregistré au relâchement : sur un glissement, la version d'avant
    /// clonait toute la bibliothèque et écrivait overrides.json à chaque pixel.
    fn set_gain(&mut self, db: f32) {
        let Some(row) = self.current_row() else { return };
        let id = self.items[row].id.clone();
        if (self.track_gain() - db).abs() < 1e-6 {
            return;
        }
        if let Some(p) = &self.player {
            p.track_gain(id.clone(), db);
        }
        self.gain_dirty = Some((id, db));
    }

    /// Fin d'un glissement de gain : la valeur retenue devient la correction du morceau.
    fn commit_gain(&mut self) {
        let Some((id, db)) = self.gain_dirty.take() else { return };
        let o = self.overrides.entry(id.clone()).or_default();
        o.gain_db = (db != 0.0).then_some(db);
        if o.is_empty() {
            self.overrides.remove(&id);
        }
        echo_core::store::save_overrides(&self.dirs.config, &self.overrides);
        let mut map = (*self.core).clone();
        if let Some(t) = map.get_mut(&id) {
            t.gain_db = db;
        }
        self.core = std::sync::Arc::new(map);
        *self.shared.write().unwrap() = self.core.clone();
    }

    /// Un curseur de la fenêtre : rempli de `from` à `to`, et qui suit la souris.
    fn sound_slider(&self, cx: &mut Context<Self>, id: &'static str, spot: &Spot, from: f32, to: f32, disabled: bool, apply: fn(&mut Echo, f32, &mut Context<Echo>)) -> AnyElement {
        let th = self.th;
        let s = slider_between(&th, id, from, to, spot);
        if disabled {
            return div().flex().opacity(0.45).child(s).into_any_element();
        }
        let (a, b) = (spot.clone(), spot.clone());
        div()
            .flex()
            .child(
                s.on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, _w, cx| apply(this, a.ratio(ev.position.x), cx)))
                    .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _w, cx| {
                        if ev.pressed_button == Some(MouseButton::Left) {
                            apply(this, b.ratio(ev.position.x), cx);
                        }
                    }))
                    .on_mouse_up(MouseButton::Left, cx.listener(|this, _ev: &MouseUpEvent, _w, cx| {
                        this.commit_gain();
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    pub fn sound_layer(&self, cx: &mut Context<Self>, vw: f32, vh: f32) -> Option<AnyElement> {
        if !self.sound_open {
            return None;
        }
        let th = self.th;
        let caps = self.player.as_ref().map(|p| p.caps()).unwrap_or_default();
        let s = &self.settings;
        let linked = self.linked_now();
        let speed_ok = caps.tempo || linked;
        let preset = PRESETS.iter().position(|&(_, _, sp, l, rv)| (sp - s.speed).abs() < 0.001 && rv == s.reverb && l == linked);
        let row = self.current_row();
        let gain = self.track_gain();

        let label_row = |name: &str, value: String| {
            div().flex().items_baseline().justify_between().gap_of(10.0).mar4(0.0, 12.0, 0.0, 6.0).text_size(px(th.rem(0.84))).child(SharedString::from(name.to_string())).child(div().text_size(px(th.rem(0.8))).text_color(th.muted).child(value))
        };

        let mut presets = div().flex().flex_wrap().gap_of(6.0).mb_of(6.0);
        for (i, &(id, label, sp, l, rv)) in PRESETS.iter().enumerate() {
            if id != "normal" && !caps.vinyl {
                continue;
            }
            presets = presets.child(chip(&th, ("snd-preset", i), label, preset == Some(i)).on_click(cx.listener(move |this, _e, _w, cx| {
                let linked = l && this.player.as_ref().map(|p| p.caps()).unwrap_or_default().vinyl;
                this.set_sound(cx, sp, linked, rv);
                cx.notify();
            })));
        }

        let sp_ratio = ((s.speed - 0.5) / 1.5) as f32;
        let mut body = div()
            .flex()
            .flex_col()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .mb_of(8.0)
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_size(px(th.rem(0.95))).child("Speed & effects"))
                    .child(icon_btn(&th, "snd-close", "close", 16.0, false).on_click(cx.listener(|this, _e, _w, cx| {
                        this.sound_open = false;
                        cx.notify();
                    }))),
            )
            .child(presets)
            .child(label_row("Speed", format!("{}×", fr(s.speed, 2))))
            .child(self.sound_slider(
                cx,
                "snd-speed",
                &self.spd_spot,
                1.0 / 3.0,
                sp_ratio,
                !speed_ok,
                |this, r, cx| {
                    let v = (((0.5 + r as f64 * 1.5) * 20.0).round() / 20.0).clamp(0.5, 2.0);
                    let linked = this.settings.pitch_linked;
                    let rev = this.settings.reverb;
                    this.set_sound(cx, v, linked, rev);
                },
            ));
        if !speed_ok {
            body = body.child(div().mt_of(6.0).text_size(px(th.rem(0.74))).text_color(th.muted).line_height(gpui::relative(1.4)).child("Changing speed without changing pitch needs the GStreamer « scaletempo » plugin (gstreamer1.0-plugins-good). Turn on « Linked pitch » to slow down like a record."));
        }
        if caps.vinyl {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_of(12.0)
                    .mt_of(12.0)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_size(px(th.rem(0.84))).child("Pitch linked to speed"))
                            .child(div().mt_of(2.0).text_size(px(th.rem(0.74))).text_color(th.muted).child(format!("Like a record: slower is lower. Pitch: {}.", semitones(if linked { 12.0 * s.speed.log2() } else { 0.0 })))),
                    )
                    .child(switch(&th, "snd-linked", s.pitch_linked).on_click(cx.listener(|this, _e, _w, cx| {
                        let (sp, l, rv) = (this.settings.speed, !this.settings.pitch_linked, this.settings.reverb);
                        this.set_sound(cx, sp, l, rv);
                        cx.notify();
                    }))),
            );
        }
        if caps.reverb {
            body = body
                .child(label_row("Reverb", if s.reverb > 0 { format!("{} %", s.reverb) } else { "none".into() }))
                .child(self.sound_slider(
                    cx,
                    "snd-reverb",
                    &self.rev_spot,
                    0.0,
                    s.reverb as f32 / 100.0,
                    false,
                    |this, r, cx| {
                        let v = ((r * 20.0).round() * 5.0) as u32;
                        let (sp, l) = (this.settings.speed, this.settings.pitch_linked);
                        this.set_sound(cx, sp, l, v);
                    },
                ));
        }
        let track = row.map(|r| {
            let it = &self.items[r];
            format!("{}{} · on top of normalisation, kept for this song", it.title, if it.artist.is_empty() { String::new() } else { format!(" — {}", it.artist) })
        });
        body = body
            .child(div().h(px(1.0)).bg(th.line).mar4(0.0, 14.0, 0.0, 2.0))
            .child(label_row("Volume for this song", db_label(gain)))
            .child(self.sound_slider(
                cx,
                "snd-gain",
                &self.gain_spot,
                0.5,
                (gain + 12.0) / 24.0,
                row.is_none(),
                |this, r, cx| {
                    let v = ((r * 24.0 - 12.0) * 2.0).round() / 2.0;
                    this.set_gain(v);
                    cx.notify();
                },
            ))
            .child(div().mt_of(6.0).max_h(px(32.0)).overflow_hidden().text_size(px(th.rem(0.72))).text_color(th.muted2).line_height(gpui::relative(1.4)).child(track.unwrap_or_else(|| "Nothing playing".into())));

        let kbd = |k: &str| div().pad_xy(5.0, 0.0).rounded(px(4.0)).border_1().border_color(th.line2).bg(th.surface2).text_size(px(th.rem(0.7))).child(SharedString::from(k.to_string()));
        body = body.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_of(10.0)
                .mt_of(14.0)
                .child(div().flex().flex_1().min_w_0().overflow_hidden().items_center().gap_of(4.0).text_size(px(th.rem(0.7))).text_color(th.muted2).child("Keys").child(kbd("^")).child("and").child(kbd("$")).child(": speed"))
                .child({
                    let b = ghost_btn(&th, "snd-reset", None, "Back to normal", true).flex_none();
                    if preset == Some(0) {
                        b.opacity(0.4)
                    } else {
                        b.on_click(cx.listener(|this, _e, _w, cx| {
                            this.set_sound(cx, 1.0, false, 0);
                            cx.notify();
                        }))
                    }
                }),
        );

        // Au-dessus du bouton (les barres de lecture sont en bas), sinon en dessous.
        let b = self.sound_spot.0.get();
        let (bx, by, bw, bh): (f32, f32, f32, f32) = (b.origin.x.into(), b.origin.y.into(), b.size.width.into(), b.size.height.into());
        let width = 340.0f32.min(vw - 16.0);
        let anchored = bw > 0.0;
        let right = if anchored { (vw - (bx + bw)).clamp(8.0, (vw - width - 8.0).max(8.0)) } else { 16.0 };
        let panel = div().occlude()
            .absolute()
            .right(px(right))
            .w(px(width))
            .max_h(px(vh - 16.0))
            .pad4(16.0, 12.0, 16.0, 14.0)
            .rounded(px(th.md))
            .bg(th.surface)
            .border_1()
            .border_color(th.line)
            .shadow(vec![BoxShadow { color: gpui::hsla(0.0, 0.0, 0.0, 0.35), offset: gpui::point(px(0.0), px(18.0)), blur_radius: px(44.0), spread_radius: px(0.0) }])
            .on_mouse_down(MouseButton::Left, |_e: &MouseDownEvent, _w, cx| cx.stop_propagation())
            .child(body);
        let panel = if anchored && by > vh / 2.0 { panel.bottom(px((vh - by + 8.0).max(8.0))) } else if anchored { panel.top(px(by + bh + 8.0)) } else { panel.bottom(px(100.0)) };
        let _ = alpha;
        Some(
            deferred(
                div()
                    .id("snd-scrim")
                    .absolute()
                    .inset_0()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _e: &MouseDownEvent, _w, cx| {
                        this.sound_open = false;
                        cx.notify();
                    }))
                    .child(panel),
            )
            .with_priority(4)
            .into_any_element(),
        )
    }
}
