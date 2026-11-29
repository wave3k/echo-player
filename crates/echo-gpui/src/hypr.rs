//! Ranger la fenêtre sous Hyprland. GPUI 0.2.2 ne sait ni cacher une fenêtre Wayland ni la
//! réduire (le compositeur ignore la demande), et quitte dès que la dernière fenêtre se ferme.
//! « Garder la musique » range donc la fenêtre dans un espace de travail spécial, invisible,
//! et la ramène sur l'espace actif quand on la rappelle (icône du tray, second lancement).

use std::process::Command;

fn hyprctl(args: &[&str]) -> Option<String> {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let out = Command::new("hyprctl").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn own_address() -> Option<String> {
    let json: serde_json::Value = serde_json::from_str(&hyprctl(&["clients", "-j"])?).ok()?;
    let pid = std::process::id() as u64;
    json.as_array()?.iter().find(|c| c["pid"].as_u64() == Some(pid)).and_then(|c| c["address"].as_str().map(str::to_string))
}

/// Range la fenêtre hors de vue. `false` : pas sous Hyprland, ou la commande a échoué.
pub fn hide() -> bool {
    let Some(addr) = own_address() else { return false };
    let cmd = format!("hl.dsp.window.move({{workspace='special:groove', window='address:{addr}', follow=false}})");
    hyprctl(&["dispatch", &cmd]).is_some_and(|o| o.trim() == "ok")
}

/// Ramène la fenêtre sur l'espace de travail actif, au premier plan.
pub fn show() {
    let Some(addr) = own_address() else { return };
    let ws = hyprctl(&["activeworkspace", "-j"]).and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok()).and_then(|j| j["id"].as_i64());
    let Some(ws) = ws else { return };
    let mv = format!("hl.dsp.window.move({{workspace={ws}, window='address:{addr}', follow=false}})");
    let _ = hyprctl(&["dispatch", &mv]);
    let focus = format!("hl.dsp.focus({{window='address:{addr}'}})");
    let _ = hyprctl(&["dispatch", &focus]);
}
