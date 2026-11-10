//! Un champ de texte d'une ligne : saisie, curseur, effacement. GPUI n'en fournit pas
//! de prêt à l'emploi ; celui-ci sert à la recherche, aux fenêtres et aux dialogues.

use crate::theme::Theme;
use gpui::{div, prelude::*, px, Div, KeyDownEvent, SharedString};

#[derive(Clone, Default)]
pub struct Field {
    pub text: String,
    /// Position du curseur, en caractères.
    pub cur: usize,
}

#[derive(PartialEq)]
pub enum Edit {
    /// Touche sans effet sur le champ.
    Ignored,
    Changed,
    Moved,
    Enter,
    Escape,
}

impl Field {
    pub fn new(text: &str) -> Self {
        Field { text: text.to_string(), cur: text.chars().count() }
    }

    fn byte(&self, chars: usize) -> usize {
        self.text.char_indices().nth(chars).map(|(i, _)| i).unwrap_or(self.text.len())
    }

    pub fn insert(&mut self, s: &str) {
        let at = self.byte(self.cur);
        self.text.insert_str(at, s);
        self.cur += s.chars().count();
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cur = 0;
    }

    pub fn before(&self) -> String {
        self.text.chars().take(self.cur).collect()
    }

    pub fn after(&self) -> String {
        self.text.chars().skip(self.cur).collect()
    }

    /// Applique une touche. Les raccourcis avec Ctrl (coller…) sont gérés par l'appelant.
    pub fn key(&mut self, ev: &KeyDownEvent) -> Edit {
        let k = &ev.keystroke;
        if k.modifiers.control || k.modifiers.platform || k.modifiers.alt {
            return Edit::Ignored;
        }
        let len = self.text.chars().count();
        match k.key.as_str() {
            "enter" => Edit::Enter,
            "escape" => Edit::Escape,
            "backspace" => {
                if self.cur > 0 {
                    let (a, b) = (self.byte(self.cur - 1), self.byte(self.cur));
                    self.text.replace_range(a..b, "");
                    self.cur -= 1;
                    Edit::Changed
                } else {
                    Edit::Ignored
                }
            }
            "delete" => {
                if self.cur < len {
                    let (a, b) = (self.byte(self.cur), self.byte(self.cur + 1));
                    self.text.replace_range(a..b, "");
                    Edit::Changed
                } else {
                    Edit::Ignored
                }
            }
            "left" => {
                self.cur = self.cur.saturating_sub(1);
                Edit::Moved
            }
            "right" => {
                self.cur = (self.cur + 1).min(len);
                Edit::Moved
            }
            "home" => {
                self.cur = 0;
                Edit::Moved
            }
            "end" => {
                self.cur = len;
                Edit::Moved
            }
            _ => match k.key_char.as_ref().filter(|c| !c.chars().any(char::is_control)) {
                Some(c) => {
                    self.insert(c);
                    Edit::Changed
                }
                None => Edit::Ignored,
            },
        }
    }
}

/// Le texte du champ avec son curseur (une fine barre de la couleur d'accent).
pub fn render(th: &Theme, f: &Field, focused: bool, placeholder: &str) -> Div {
    let row = div().flex().items_center().min_w_0().overflow_hidden().whitespace_nowrap();
    if f.text.is_empty() && !focused {
        return row.text_color(th.muted2).child(SharedString::from(placeholder.to_string()));
    }
    let caret = div().w(px(1.5)).h(px(th.rem(1.0))).flex_none().bg(if focused { th.accent } else { gpui::transparent_black().into() });
    row.child(SharedString::from(f.before())).child(caret).child(SharedString::from(f.after()))
}
