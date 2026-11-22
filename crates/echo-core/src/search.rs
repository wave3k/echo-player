//! La recherche : mots libres, mots exclus (`-live`) et filtres par champ (`artiste:ninho`,
//! `année>2018`, `durée<3:00`, `est:favori`…). Porté de `logic.js` (parseQuery, matchQuery).
//! Un filtre qu'on ne comprend pas reste un mot libre.

use crate::library::Track;
use crate::lyrics::fold;
use crate::store::Stats;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Field {
    Title,
    Artist,
    Album,
    Genre,
    Format,
    Year,
    Duration,
    Plays,
    Added,
    Is,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Gt,
    Ge,
    Lt,
    Le,
    Colon,
    Eq,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Flag {
    Fav,
    Clip,
    Mute,
    Never,
    Played,
}

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Text(String),
    Num(f64),
    Range(f64, f64),
    Flag(Flag),
}

#[derive(Clone, Debug, PartialEq)]
struct Term {
    field: Field,
    op: Op,
    neg: bool,
    value: Value,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    words: Vec<String>,
    exclude: Vec<String>,
    terms: Vec<Term>,
    /// Y a-t-il autre chose que des mots libres (filtres, mots exclus) ?
    pub advanced: bool,
}

impl Query {
    /// Rien à chercher : tout correspond.
    pub fn is_empty(&self) -> bool {
        self.words.is_empty() && !self.advanced
    }
}

fn field_of(name: &str) -> Option<Field> {
    Some(match name {
        "titre" | "title" | "t" => Field::Title,
        "artiste" | "artist" | "a" | "par" => Field::Artist,
        "album" | "al" => Field::Album,
        "annee" | "an" | "year" => Field::Year,
        "genre" | "g" => Field::Genre,
        "duree" | "duration" | "d" => Field::Duration,
        "format" | "ext" => Field::Format,
        "ecoutes" | "ecoute" | "plays" => Field::Plays,
        "ajoute" | "added" => Field::Added,
        "est" | "is" => Field::Is,
        _ => return None,
    })
}

fn flag_of(value: &str) -> Option<Flag> {
    Some(match value {
        "favori" | "favoris" | "favorite" | "favorites" | "fav" | "aime" => Flag::Fav,
        "clip" | "clips" | "video" => Flag::Clip,
        "muet" | "mute" | "muted" => Flag::Mute,
        "jamais" | "nouveau" | "never" | "new" => Flag::Never,
        "ecoute" | "joue" | "played" | "listened" => Flag::Played,
        _ => return None,
    })
}

/// Découpe la saisie : les guillemets gardent les espaces (`artiste:"Ninho Niska"`).
fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for ch in text.chars() {
        if ch == '"' {
            quoted = !quoted;
            cur.push(ch);
        } else if ch.is_whitespace() && !quoted {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn unquote(v: &str) -> String {
    v.replace('"', "").trim().to_string()
}

/// `12` ou `3.5` au début de `s` : le nombre et le reste.
fn leading_number(s: &str) -> Option<(f64, &str)> {
    let digits = s.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let mut end = digits;
    let rest = &s[digits..];
    if let Some(frac) = rest.strip_prefix('.') {
        let f = frac.chars().take_while(|c| c.is_ascii_digit()).count();
        if f > 0 {
            end += 1 + f;
        }
    }
    s[..end].parse().ok().map(|n| (n, &s[end..]))
}

/// Durée en secondes : `3:30`, `3m`, `210s`, `3,5` (minutes).
fn seconds(v: &str) -> Option<f64> {
    let t = v.trim().replace(',', ".");
    if let Some((m, s)) = t.split_once(':') {
        if !m.is_empty() && m.chars().all(|c| c.is_ascii_digit()) && (1..=2).contains(&s.len()) && s.chars().all(|c| c.is_ascii_digit()) {
            return Some(m.parse::<f64>().ok()? * 60.0 + s.parse::<f64>().ok()?);
        }
        return None;
    }
    let (n, rest) = leading_number(&t)?;
    match rest.trim() {
        "" | "m" | "min" | "mn" => Some(n * 60.0),
        "s" | "sec" => Some(n),
        "h" => Some(n * 3600.0),
        _ => None,
    }
}

/// Ancienneté en jours : `30j`, `2sem`, `3mois`, `1an`, `10` (jours).
fn days(v: &str) -> Option<f64> {
    let t = fold(v).trim().replace(',', ".");
    let (n, rest) = leading_number(&t)?;
    Some(match rest.trim() {
        "" | "j" | "jour" | "jours" | "d" => n,
        "sem" | "semaine" | "semaines" | "w" => n * 7.0,
        "mois" | "m" => n * 30.0,
        "an" | "ans" | "y" => n * 365.0,
        _ => return None,
    })
}

fn year(v: &str) -> Option<f64> {
    let t = v.trim();
    (t.len() == 4 && t.chars().all(|c| c.is_ascii_digit())).then(|| t.parse().ok()).flatten()
}

fn count(v: &str) -> Option<f64> {
    let t = v.trim();
    (!t.is_empty() && t.chars().all(|c| c.is_ascii_digit())).then(|| t.parse().ok()).flatten()
}

/// Une valeur, ou un intervalle (`2010-2015`, `3:00-4:30`).
fn numbers(v: &str, parse: fn(&str) -> Option<f64>) -> Option<Value> {
    let range = if v.matches('-').count() == 1 { v.split_once('-') } else if !v.contains('-') { v.split_once("..") } else { None };
    if let Some((a, b)) = range {
        let (a, b) = (a.trim_end(), b.trim_start());
        if !a.is_empty() && !b.is_empty() {
            let (lo, hi) = (parse(a), parse(b));
            return match (lo, hi) {
                (Some(lo), Some(hi)) => Some(Value::Range(lo.min(hi), lo.max(hi))),
                _ => None,
            };
        }
    }
    parse(v).map(Value::Num)
}

pub fn parse(text: &str) -> Query {
    let mut q = Query::default();
    for raw in tokens(text) {
        let mut tok = raw.as_str();
        let mut neg = false;
        if tok.chars().count() > 1 && tok.starts_with('-') {
            neg = true;
            tok = &tok[1..];
        }
        let mut term = None;
        // « nom » + opérateur + valeur, le nom sans espace, deux-points, signe ni guillemet.
        if let Some(i) = tok.find(|c: char| matches!(c, ':' | '<' | '>' | '=' | '"') || c.is_whitespace()) {
            let rest = &tok[i..];
            let (op, len) = if rest.starts_with(">=") {
                (Some(Op::Ge), 2)
            } else if rest.starts_with("<=") {
                (Some(Op::Le), 2)
            } else {
                match rest.chars().next() {
                    Some(':') => (Some(Op::Colon), 1),
                    Some('>') => (Some(Op::Gt), 1),
                    Some('<') => (Some(Op::Lt), 1),
                    Some('=') => (Some(Op::Eq), 1),
                    _ => (None, 0),
                }
            };
            let value_raw = &rest[len..];
            if let (true, Some(op), false) = (i > 0, op, value_raw.is_empty()) {
                if let Some(field) = field_of(&fold(&tok[..i])) {
                    let value = unquote(value_raw);
                    let v = match field {
                        Field::Is => flag_of(&fold(&value)).map(Value::Flag),
                        Field::Year => numbers(&value, year),
                        Field::Duration => numbers(&value, seconds),
                        Field::Plays => numbers(&value, count),
                        Field::Added => days(&value).map(Value::Num),
                        _ => (!value.is_empty()).then(|| Value::Text(fold(&value))),
                    };
                    term = v.map(|value| Term { field, op, neg, value });
                }
            }
        }
        match term {
            Some(t) => {
                q.terms.push(t);
                q.advanced = true;
            }
            None => {
                let word = fold(&unquote(tok));
                if word.is_empty() {
                    continue;
                }
                if neg {
                    q.exclude.push(word);
                    q.advanced = true;
                } else {
                    q.words.push(word);
                }
            }
        }
    }
    q
}

/// Un morceau tel qu'on le cherche : ses tags, avec le titre, l'artiste et l'album corrigés.
pub struct Subject<'a> {
    pub track: &'a Track,
    pub title: &'a str,
    pub artist: &'a str,
    pub album: &'a str,
}

/// Ce qu'une recherche avancée sait des morceaux en plus de leurs tags.
pub struct Context<'a> {
    pub stats: &'a Stats,
    /// Maintenant, en secondes depuis 1970.
    pub now: u64,
}

fn compare(t: &Term, v: f64) -> bool {
    match t.value {
        Value::Range(lo, hi) => v >= lo && v <= hi,
        Value::Num(n) => match t.op {
            Op::Gt => v > n,
            Op::Ge => v >= n,
            Op::Lt => v < n,
            Op::Le => v <= n,
            // « durée:3:30 » : à 5 s près ; les autres champs, la valeur exacte.
            _ => {
                if t.field == Field::Duration {
                    (v - n).abs() <= 5.0
                } else {
                    v == n
                }
            }
        },
        _ => true,
    }
}

fn text_match(t: &Term, value: &str) -> bool {
    let Value::Text(want) = &t.value else { return true };
    let v = fold(value);
    if t.op == Op::Eq {
        &v == want
    } else {
        v.contains(want.as_str())
    }
}

fn test(t: &Term, s: &Subject, ctx: &Context) -> bool {
    let tr = s.track;
    let plays = ctx.stats.plays.get(&tr.id).map(|p| p.count).unwrap_or(0);
    match t.field {
        Field::Title => text_match(t, s.title),
        Field::Album => text_match(t, s.album),
        Field::Genre => text_match(t, &tr.genre),
        Field::Artist => [s.artist, tr.artist.as_str(), tr.album_artist.as_str()].into_iter().chain(tr.artists.iter().map(String::as_str)).chain(tr.featured.iter().map(String::as_str)).any(|a| !a.is_empty() && text_match(t, a)),
        Field::Format => {
            let ext = tr.path.rsplit_once('.').map(|(_, e)| fold(e)).unwrap_or_default();
            matches!(&t.value, Value::Text(w) if &ext == w.trim_start_matches('.'))
        }
        Field::Year => tr.year > 0 && compare(t, tr.year as f64),
        Field::Duration => tr.duration_ms > 0 && compare(t, tr.duration_ms as f64 / 1000.0),
        Field::Plays => compare(t, plays as f64),
        Field::Added => {
            if tr.mtime == 0 {
                return false;
            }
            let age = (ctx.now as f64 - tr.mtime as f64) / 86400.0;
            let Value::Num(n) = t.value else { return true };
            // « ajouté<30j » ou « ajouté:30j » : ces 30 derniers jours ; « ajouté>1an » : plus vieux.
            if matches!(t.op, Op::Gt | Op::Ge) {
                age > n
            } else {
                age <= n
            }
        }
        Field::Is => match t.value {
            Value::Flag(Flag::Fav) => ctx.stats.favorites.contains(&tr.id),
            Value::Flag(Flag::Clip) => tr.video,
            Value::Flag(Flag::Mute) => !tr.has_audio,
            Value::Flag(Flag::Never) => plays == 0,
            Value::Flag(Flag::Played) => plays > 0,
            _ => true,
        },
    }
}

/// Vrai si le morceau répond à la recherche.
pub fn matches(q: &Query, s: &Subject, ctx: &Context) -> bool {
    if !q.words.is_empty() || !q.exclude.is_empty() {
        let key = fold(&format!("{}\u{1}{}\u{1}{}", s.title, s.artist, s.album));
        if q.words.iter().any(|w| !key.contains(w.as_str())) || q.exclude.iter().any(|w| key.contains(w.as_str())) {
            return false;
        }
    }
    q.terms.iter().all(|t| test(t, s, ctx) != t.neg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn des_mots_libres_ne_sont_pas_une_recherche_avancee() {
        let q = parse("ninho  Niska");
        assert!(!q.advanced);
        assert_eq!(q.words, vec!["ninho", "niska"]);
    }

    #[test]
    fn les_filtres_et_les_exclusions_sont_compris() {
        let q = parse(r#"artiste:"Ninho Niska" année>2018 durée<3:00 -live est:favori"#);
        assert!(q.advanced);
        assert_eq!(q.terms.len(), 4);
        assert_eq!(q.exclude, vec!["live"]);
        assert!(q.words.is_empty());
    }

    #[test]
    fn un_filtre_incompris_reste_un_mot() {
        let q = parse("foo:bar année:abc");
        assert!(!q.advanced);
        assert_eq!(q.words.len(), 2);
    }

    #[test]
    fn les_durees_les_intervalles_et_les_anciennetes() {
        assert_eq!(seconds("3:30"), Some(210.0));
        assert_eq!(seconds("3m"), Some(180.0));
        assert_eq!(seconds("210s"), Some(210.0));
        assert_eq!(seconds("3,5"), Some(210.0));
        assert_eq!(numbers("2010-2015", year), Some(Value::Range(2010.0, 2015.0)));
        assert_eq!(numbers("3:00-4:30", seconds), Some(Value::Range(180.0, 270.0)));
        assert_eq!(days("2sem"), Some(14.0));
        assert_eq!(days("1an"), Some(365.0));
        assert_eq!(days("zz"), None);
    }

    #[test]
    fn un_morceau_est_filtre() {
        let mut t = crate::library::Track::default();
        t.id = "a".into();
        t.title = "Chasse à l'homme".into();
        t.artist = "Niska".into();
        t.year = 2019;
        t.duration_ms = 200_000;
        t.has_audio = true;
        let stats = Stats::default();
        let ctx = Context { stats: &stats, now: 1_700_000_000 };
        let s = Subject { track: &t, title: &t.title, artist: &t.artist, album: "" };
        assert!(matches(&parse("niska année>2018"), &s, &ctx));
        assert!(!matches(&parse("niska année>2019"), &s, &ctx));
        assert!(matches(&parse("durée:3:20"), &s, &ctx));
        assert!(!matches(&parse("-niska"), &s, &ctx));
        assert!(matches(&parse("est:jamais"), &s, &ctx));
    }
}
