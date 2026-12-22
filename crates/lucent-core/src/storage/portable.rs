//! Config export/import (`schema_version = 1`): one JSON file with the settings, each screen's own look and widgets, the
//! dock and Start pins, Start folders, floating widgets and pictures, the setup of Folder and Image widgets, saved looks,
//! profiles, and the pictures all of these show.
//!
//! The file is made to be handed to someone else. Accounts, sign-ins, notes, to-dos and the user's places never go in it,
//! and what belongs to one PC (`KEPT`) stays there; the user's folder is written `%USERPROFILE%`. In the other direction a
//! file is not trusted: it cannot change `KEPT`, name a network path, or bring anything but pictures.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::db::Db;
use super::media;
use super::profiles::Profiles;
use super::settings::Settings;

/// Settings that never leave this PC and that no file changes: accounts, web addresses and places (`providers`,
/// `prayer`: an address from a file would be sent the stored token), and choices about this machine.
const KEPT: [&str; 8] = ["providers", "prayer", "monitor", "monitorPinned", "launchAtLogin", "adminKeys", "gpuPreference", "hasCompletedSetup"];
/// Notes that are a widget's setup; every other note is the user's own text.
const SETUP_NOTES: [&str; 2] = ["media-frame:", "folder:"];
/// A file larger than this is not read.
const MAX_FILE: u64 = 512 << 20;

/// Where this PC keeps its pictures, and the user's folder.
pub struct Place {
    pub media: PathBuf,
    pub home: String,
}

impl Place {
    pub fn here() -> Place {
        Place { media: media::dir(), home: std::env::var("USERPROFILE").unwrap_or_default() }
    }
}

/// Current portable JSON schema version supported by this build.
pub const SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortableBundle {
    pub schema_version: u32,
    pub exported_at: String,
    pub app_version: String,
    pub settings: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_settings: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub screen_layouts: BTreeMap<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned_apps: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_pins: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_folders: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_order: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned_widgets: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub island_widget: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub island_pos: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floating_pictures: Option<Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub presets: BTreeMap<String, PortableBundle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profiles: Option<Profiles>,
    /// `SETUP_NOTES` by id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub notes: BTreeMap<String, String>,
    /// Pictures by their name in `widget_media`, base64.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub media: BTreeMap<String, String>,
    /// A whole config: what it does not have was not set up, and goes on import. Files of Lucent and Umbra 1.0 lack it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub complete: bool,
}

/// Summary returned after an atomic import completes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportReport {
    pub backup_path: Option<PathBuf>,
    pub skipped_missing_paths: Vec<String>,
    pub applied_keys: usize,
}

fn parse_kv_json(db: &Db, key: &str) -> Result<Option<Value>, String> {
    let Some(raw) = db.kv_get(key) else {
        return Ok(None);
    };
    if raw.trim().is_empty() {
        return Ok(None);
    }
    serde_json::from_str(&raw).map(Some).map_err(|e| format!("invalid stored json for '{key}': {e}"))
}

/// Every string of `v` through `f`, object keys and JSON kept inside strings (profiles, notes) included.
fn each_string(v: &mut Value, f: &mut impl FnMut(&str) -> Option<String>) {
    match v {
        Value::String(s) => {
            if s.starts_with(['{', '['])
                && let Ok(mut inner) = serde_json::from_str::<Value>(s)
            {
                let before = inner.clone();
                each_string(&mut inner, f);
                if inner != before {
                    *s = inner.to_string();
                }
            } else if let Some(new) = f(s) {
                *s = new;
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|x| each_string(x, f)),
        Value::Object(map) => {
            let old: Map<String, Value> = std::mem::take(map);
            for (k, mut x) in old {
                each_string(&mut x, f);
                map.insert(f(&k).unwrap_or(k), x);
            }
        }
        _ => {}
    }
}

/// `C:\Users\Tom\x` -> `%USERPROFILE%\x`. Ids are kept in lower case, and stay so: `%userprofile%`.
fn hide_home(s: &str, home: &str) -> Option<String> {
    if home.len() < 4 {
        return None;
    }
    let (low, home_low) = (s.to_ascii_lowercase().replace('/', "\\"), home.to_ascii_lowercase());
    let (mut out, mut from) = (String::new(), 0);
    while let Some(i) = low[from..].find(&home_low).map(|i| i + from) {
        let end = i + home.len();
        out.push_str(&s[from..i]);
        out.push_str(match low.as_bytes().get(end) {
            Some(b'\\') | None if s[i..end] == home_low && home_low != home => "%userprofile%",
            Some(b'\\') | None => "%USERPROFILE%",
            _ => &s[i..end],
        });
        from = end;
    }
    (from > 0).then(|| out + &s[from..])
}

fn show_home(s: &str, home: &str) -> Option<String> {
    (home.len() >= 4 && s.to_ascii_lowercase().contains("%userprofile%")).then(|| s.replace("%USERPROFILE%", home).replace("%userprofile%", &home.to_ascii_lowercase()))
}

/// The same bundle with `f` run over every string but the pictures.
fn map_strings(mut bundle: PortableBundle, mut f: impl FnMut(&str) -> Option<String>) -> Result<PortableBundle, String> {
    let media = std::mem::take(&mut bundle.media);
    let mut v = serde_json::to_value(&bundle).map_err(|e| e.to_string())?;
    each_string(&mut v, &mut f);
    let mut bundle: PortableBundle = serde_json::from_value(v).map_err(|e| e.to_string())?;
    bundle.media = media;
    Ok(bundle)
}

fn drop_kept(settings: &mut Value) {
    if let Some(o) = settings.as_object_mut() {
        KEPT.iter().for_each(|k| drop(o.remove(*k)));
    }
}

/// `KEPT` as this PC has it, whatever the file says.
fn keep_own(settings: &mut Value, own: &Value) {
    if let Some(o) = settings.as_object_mut() {
        for k in KEPT {
            match own.get(k) {
                Some(v) => drop(o.insert(k.into(), v.clone())),
                None => drop(o.remove(k)),
            }
        }
    }
}

/// `f` over the settings of each screen and of each profile.
fn other_settings(bundle: &mut PortableBundle, f: impl Fn(&mut Value)) {
    if let Some(screens) = bundle.screen_settings.as_mut().and_then(Value::as_object_mut) {
        screens.values_mut().for_each(&f);
    }
    for p in bundle.profiles.iter_mut().flat_map(|p| &mut p.list) {
        if let Some(raw) = p.data.get_mut("settings") {
            // Not JSON: nothing that can be cleaned, so nothing that goes along.
            let mut v = serde_json::from_str(raw).unwrap_or_else(|_| Value::Object(Map::new()));
            f(&mut v);
            *raw = v.to_string();
        }
    }
}

/// Collects the whole config from `db`. `pins`: the dock's pins, for a dock that still shows Windows' own (nothing stored).
pub fn export_bundle(db: &Db, pins: Option<Value>, place: &Place) -> Result<PortableBundle, String> {
    // Load typed Settings first so defaults fill cleanly when `settings` has not been written yet.
    let settings = match parse_kv_json(db, "settings")? {
        Some(v) => v,
        None => serde_json::to_value(Settings::default()).map_err(|e| e.to_string())?,
    };
    // Collect per-monitor layout overrides (`layout:<monitor>`).
    let mut screen_layouts = BTreeMap::new();
    for (k, raw) in db.kv_prefix("layout:") {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            screen_layouts.insert(k, val);
        }
    }
    let start_folders = db.get_note("start-folders");
    let start_order = db.get_note("start-order");
    let presets = db.kv_get("dock_presets").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
    let profiles = Some(Profiles::load(db)).filter(|p| !p.list.is_empty());
    let mut bundle = PortableBundle {
        schema_version: SCHEMA_VERSION,
        exported_at: chrono::Utc::now().to_rfc3339(),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        settings,
        screen_settings: parse_kv_json(db, "screen_settings")?,
        layout: parse_kv_json(db, "layout")?,
        screen_layouts,
        pinned_apps: parse_kv_json(db, "pinned_apps")?.or(pins),
        start_pins: parse_kv_json(db, "start_pins")?,
        start_folders: (!start_folders.is_empty()).then_some(start_folders),
        start_order: (!start_order.is_empty()).then_some(start_order),
        pinned_widgets: parse_kv_json(db, "pinned_widgets")?,
        island_widget: db.kv_get("island_widget").filter(|s| !s.trim().is_empty()),
        island_pos: parse_kv_json(db, "island_pos")?,
        floating_pictures: parse_kv_json(db, "floating_pictures")?,
        presets,
        profiles,
        notes: SETUP_NOTES.iter().flat_map(|p| db.notes_prefix(p)).collect(),
        media: BTreeMap::new(),
        complete: true,
    };
    drop_kept(&mut bundle.settings);
    other_settings(&mut bundle, drop_kept);
    bundle.presets.values_mut().for_each(|look| drop_kept(&mut look.settings));
    let mut pictures = std::collections::BTreeSet::new();
    let mut bundle = map_strings(bundle, |s| {
        if media::valid_name(s) {
            pictures.insert(s.to_string());
        }
        hide_home(s, &place.home)
    })?;
    bundle.media = pictures.into_iter().filter_map(|n| std::fs::read(place.media.join(&n)).ok().map(|b| (n, STANDARD.encode(b)))).collect();
    Ok(bundle)
}

/// Serializes and writes the current dock setup to `path` as formatted JSON.
pub fn export_to_file(db: &Db, path: &Path, pins: Option<Value>, place: &Place) -> Result<PortableBundle, String> {
    let bundle = export_bundle(db, pins, place)?;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let json = serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| format!("could not write '{}': {e}", path.display()))?;
    Ok(bundle)
}

/// Validates schema version and structural integrity before any database mutation happens.
pub fn validate_bundle(bundle: &PortableBundle) -> Result<(), String> {
    if bundle.schema_version != SCHEMA_VERSION {
        return Err(format!("unsupported layout schema_version {} (expected {})", bundle.schema_version, SCHEMA_VERSION));
    }
    if !bundle.settings.is_object() {
        return Err("bundle 'settings' must be a JSON object".into());
    }
    // Verify typed settings deserialization succeeds so invalid fields fail early.
    serde_json::from_value::<Settings>(bundle.settings.clone()).map_err(|e| format!("invalid settings object: {e}"))?;
    if let Some(screen_settings) = &bundle.screen_settings
        && !screen_settings.is_object()
    {
        return Err("bundle 'screen_settings' must be a JSON object".into());
    }
    for (name, val) in [("layout", &bundle.layout), ("pinned_apps", &bundle.pinned_apps), ("start_pins", &bundle.start_pins)] {
        if let Some(v) = val
            && !v.is_array()
        {
            return Err(format!("bundle '{name}' must be a JSON array"));
        }
    }
    for (name, look) in &bundle.presets {
        validate_bundle(look).map_err(|e| format!("saved look '{name}': {e}"))?;
    }
    Ok(())
}

// Distinguish concrete Windows filesystem targets from shell/UWP/URI identifiers before checking `exists()`.
fn is_filesystem_path(target: &str) -> bool {
    let lower = target.to_ascii_lowercase();
    if lower.starts_with("shell:") || lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("ms-") {
        return false;
    }
    target.contains('\\') || target.contains('/') || matches!(target.as_bytes(), [b'A'..=b'Z' | b'a'..=b'z', b':', ..])
}

// On this PC. A network path from someone else's file is dropped without a look: only asking if it exists would sign
// in to that server.
fn usable(path: &str) -> bool {
    !is_network(path) && Path::new(path).exists()
}

fn is_network(s: &str) -> bool {
    let p = s.trim().replace('/', "\\").to_ascii_lowercase();
    p.starts_with("file:") || p.starts_with("\\\\") && !p.starts_with("\\\\.\\") && (!p.starts_with("\\\\?\\") || p.starts_with("\\\\?\\unc\\"))
}

/// Network paths anywhere in the file: the list entry (a pin, an app of a folder) goes, a value of its own is emptied.
fn drop_network(v: &mut Value, skipped: &mut Vec<String>) {
    match v {
        Value::String(s) if s.starts_with(['{', '[']) => {
            if let Ok(mut inner) = serde_json::from_str::<Value>(s) {
                let before = inner.clone();
                drop_network(&mut inner, skipped);
                if inner != before {
                    *s = inner.to_string();
                }
            }
        }
        Value::String(s) if is_network(s) => skipped.push(std::mem::take(s)),
        Value::Array(list) => {
            list.retain(|x| {
                let bad = match x {
                    Value::String(s) => Some(s).filter(|s| is_network(s)),
                    Value::Object(o) => o.values().find_map(|x| if let Value::String(s) = x { Some(s).filter(|s| is_network(s)) } else { None }),
                    _ => None,
                };
                if let Some(s) = bad {
                    skipped.push(s.clone());
                }
                bad.is_none()
            });
            list.iter_mut().for_each(|x| drop_network(x, skipped));
        }
        Value::Object(map) => map.values_mut().for_each(|x| drop_network(x, skipped)),
        _ => {}
    }
}

// Filters array pin entries (`pinned_apps` / `start_pins`) whose executable or shortcut path does not exist on this PC.
fn filter_missing_pin_paths(val: &mut Value, skipped: &mut Vec<String>) {
    let Some(arr) = val.as_array_mut() else {
        return;
    };
    arr.retain(|item| {
        let candidate = ["exe", "path", "target"]
            .iter()
            .find_map(|k| item.get(*k).and_then(Value::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty());
        if let Some(p) = candidate
            && is_filesystem_path(p)
            && !usable(p)
        {
            skipped.push(p.to_string());
            return false;
        }
        true
    });
}

/// Validates `bundle`, creates an automatic backup if `backup_dir` is provided, sanitizes missing paths,
/// and applies all entries atomically to `db`.
pub fn import_bundle(db: &Db, bundle: &PortableBundle, backup_dir: Option<&Path>, place: &Place) -> Result<ImportReport, String> {
    validate_bundle(bundle)?;

    // Snapshot the active database before mutating any state so the user can always roll back.
    let backup_path = if let Some(dir) = backup_dir {
        let dst = dir.join(format!("lucent.db.backup-{}", chrono::Utc::now().timestamp()));
        db.backup_to(&dst).map_err(|e| format!("failed to create pre-import database backup: {e}"))?;
        Some(dst)
    } else {
        None
    };

    let mut clean = map_strings(bundle.clone(), |s| show_home(s, &place.home))?;
    let mut skipped_missing_paths = Vec::new();
    let own = serde_json::to_value(Settings::load(db)).map_err(|e| e.to_string())?;
    keep_own(&mut clean.settings, &own);
    other_settings(&mut clean, |s| keep_own(s, &own));

    // Clear missing custom Start button image paths instead of keeping broken paths from another machine.
    if let Some(obj) = clean.settings.as_object_mut()
        && let Some(img) = obj.get("startButtonImagePath").and_then(Value::as_str).map(str::to_string)
        && is_filesystem_path(&img)
        && !usable(&img)
    {
        skipped_missing_paths.push(img);
        obj.remove("startButtonImagePath");
    }
    if let Some(pins) = clean.pinned_apps.as_mut() {
        filter_missing_pin_paths(pins, &mut skipped_missing_paths);
    }
    if let Some(start_pins) = clean.start_pins.as_mut() {
        filter_missing_pin_paths(start_pins, &mut skipped_missing_paths);
    }

    let pictures = std::mem::take(&mut clean.media);
    let mut v = serde_json::to_value(&clean).map_err(|e| e.to_string())?;
    // This PC's own values are not the file's: put back after the check.
    drop_network(&mut v, &mut skipped_missing_paths);
    let mut clean: PortableBundle = serde_json::from_value(v).map_err(|e| e.to_string())?;
    keep_own(&mut clean.settings, &own);
    other_settings(&mut clean, |s| keep_own(s, &own));

    // Pictures first: the settings that show them come after. A name already here is the same picture.
    for (name, data) in &pictures {
        let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
        let Some(bytes) = media::valid_name(name).then(|| STANDARD.decode(data).ok()).flatten() else { continue };
        let file = place.media.join(name);
        if bytes.len() <= media::MAX_BYTES && media::matches_magic(ext, &bytes) && !file.exists() {
            std::fs::create_dir_all(&place.media).and_then(|()| std::fs::write(&file, bytes)).map_err(|e| format!("could not write a picture: {e}"))?;
        }
    }

    // Every entry goes in as one SQLite transaction.
    let json = |v: &Value| v.to_string();
    let mut set: Vec<(String, String)> = vec![("settings".into(), json(&clean.settings))];
    let mut unset: Vec<String> = Vec::new();
    for (key, value) in [
        ("screen_settings", clean.screen_settings.as_ref().map(json)),
        ("layout", clean.layout.as_ref().map(json)),
        ("start_pins", clean.start_pins.as_ref().map(json)),
        ("pinned_widgets", clean.pinned_widgets.as_ref().map(json)),
        ("island_widget", clean.island_widget.clone()),
        ("island_pos", clean.island_pos.as_ref().map(json)),
        ("floating_pictures", clean.floating_pictures.as_ref().map(json)),
    ] {
        match value {
            Some(v) => set.push((key.into(), v)),
            None => unset.push(key.into()),
        }
    }
    if let Some(v) = &clean.pinned_apps {
        set.push(("pinned_apps".into(), json(v)));
    }
    for (k, v) in &clean.screen_layouts {
        if k.starts_with("layout:") {
            set.push((k.clone(), json(v)));
        }
    }
    unset.extend(db.kv_prefix("layout:").into_iter().map(|(k, _)| k).filter(|k| !clean.screen_layouts.contains_key(k)));
    if !clean.complete {
        unset.clear();
    }
    // Saved looks and profiles join the ones here; the file's wins a shared name.
    if !clean.presets.is_empty() {
        let mut looks: BTreeMap<String, PortableBundle> = db.kv_get("dock_presets").and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
        clean.presets.values_mut().for_each(|look| drop_kept(&mut look.settings));
        looks.append(&mut clean.presets);
        set.push(("dock_presets".into(), serde_json::to_string(&looks).map_err(|e| e.to_string())?));
    }
    if let Some(theirs) = clean.profiles.take() {
        let mut all = Profiles::load(db);
        all.active = theirs.active.clone();
        theirs.list.into_iter().for_each(|p| all.upsert(p));
        set.push(("profiles".into(), serde_json::to_string(&all).map_err(|e| e.to_string())?));
    } else if clean.complete {
        // The setup is no profile's any more: the next switch must not save it over one.
        let mut all = Profiles::load(db);
        if all.active.take().is_some() {
            set.push(("profiles".into(), serde_json::to_string(&all).map_err(|e| e.to_string())?));
        }
    }
    let mut notes: Vec<(String, String)> = clean.notes.iter().filter(|(k, _)| SETUP_NOTES.iter().any(|p| k.starts_with(p))).map(|(k, v)| (k.clone(), v.clone())).collect();
    for (id, note) in [("start-folders", &clean.start_folders), ("start-order", &clean.start_order)] {
        if note.is_some() || clean.complete {
            notes.push((id.into(), note.clone().unwrap_or_default()));
        }
    }
    db.apply(&set, &unset, &notes).map_err(|e| format!("failed to write imported bundle: {e}"))?;
    let applied_keys = set.len() + notes.len();

    Ok(ImportReport { backup_path, skipped_missing_paths, applied_keys })
}

/// Parses and validates a `.json` portable bundle from `path` and imports it into `db`.
pub fn import_from_file(db: &Db, path: &Path, backup_dir: Option<&Path>, place: &Place) -> Result<ImportReport, String> {
    if std::fs::metadata(path).is_ok_and(|m| m.len() > MAX_FILE) {
        return Err("the file is too large to be a config".into());
    }
    let raw = std::fs::read_to_string(path).map_err(|e| format!("could not read '{}': {e}", path.display()))?;
    let bundle: PortableBundle = serde_json::from_str(&raw).map_err(|e| format!("invalid portable JSON: {e}"))?;
    import_bundle(db, &bundle, backup_dir, place)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(dir: &Path, home: &str) -> Place {
        Place { media: dir.join("widget_media"), home: home.into() }
    }

    const GIF: &[u8] = b"GIF89a-a-picture";

    #[test]
    fn a_config_moves_to_another_pc_whole_and_without_anything_personal() {
        let root = std::env::temp_dir().join(format!("lucent-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (a, b) = (root.join("a"), root.join("b"));
        // The same programs on both PCs, each under its own user's folder.
        for d in [&a, &b] {
            std::fs::create_dir_all(d.join("Apps")).unwrap();
            std::fs::write(d.join("Apps").join("Tool.exe"), "x").unwrap();
        }
        let (home_a, home_b) = (a.to_string_lossy().to_string(), b.to_string_lossy().to_string());
        let (here, there) = (place(&a, &home_a), place(&b, &home_b));
        std::fs::create_dir_all(&here.media).unwrap();
        for n in ["frame-1.gif", "frame-2.gif", "frame-3.gif", "frame-4.gif", "frame-5.gif"] {
            std::fs::write(here.media.join(n), GIF).unwrap();
        }
        let tool = a.join("Apps").join("Tool.exe").to_string_lossy().to_string();
        let mut s = Settings { theme: "purple".into(), start_button_image_path: Some("frame-1.gif".into()), launch_at_login: true, admin_keys: true, app_order: vec![tool.to_ascii_lowercase()], ..Settings::default() };
        s.providers.gmail_address = "someone@example.com".into();
        s.providers.api_counter_url = "https://counter.example/private".into();
        s.providers.weather_city = "Hometown".into();
        s.prayer.city = "Hometown".into();
        s.app_icons.insert(tool.clone(), "frame-2.gif".into());
        let json = serde_json::to_string(&s).unwrap();
        let src = Db::open_file(&a.join("lucent.db")).unwrap();
        src.kv_set("settings", &json).unwrap();
        src.kv_set("screen_settings", &format!("{{\"DISPLAY1\":{json}}}")).unwrap();
        src.kv_set("floating_pictures", r#"[{"name":"frame-3.gif","x":1,"y":2,"h":100}]"#).unwrap();
        let mut profile = super::super::profiles::snapshot(&src, "Work");
        profile.data.insert("start_pins".into(), serde_json::json!([{ "path": tool, "name": "Tool" }]).to_string());
        Profiles { active: Some("Work".into()), list: vec![profile] }.save(&src).unwrap();
        src.kv_set("dock_presets", &format!(r#"{{"Night":{{"schema_version":1,"exported_at":"","app_version":"","settings":{},"layout":[]}}}}"#, serde_json::to_string(&Settings::default()).unwrap())).unwrap();
        src.save_note("media-frame:image-1", r#"{"source":{"kind":"file","name":"frame-4.gif"}}"#).unwrap();
        src.save_note("folder:folder-1", &serde_json::json!({ "picture": null, "apps": [{ "name": "Tool", "path": tool }] }).to_string()).unwrap();
        src.save_note("notes-1", "my private note").unwrap();
        src.save_note("search:history", "my searches").unwrap();

        let file = root.join("umbra-config.json");
        let pins = serde_json::json!([{ "target": tool, "exe": tool, "name": "Tool" }]);
        export_to_file(&src, &file, Some(pins), &here).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        for private in ["someone@example.com", "counter.example", "Hometown", "my private note", "my searches", "gmailAddress"] {
            assert!(!text.contains(private), "{private} is in the file");
        }
        assert!(!text.to_ascii_lowercase().contains(&home_a.to_ascii_lowercase().replace('\\', "\\\\")), "the user's folder is in the file");
        let bundle: PortableBundle = serde_json::from_str(&text).unwrap();
        assert_eq!(bundle.media.keys().collect::<Vec<_>>(), ["frame-1.gif", "frame-2.gif", "frame-3.gif", "frame-4.gif"], "the pictures in use, not the unused one");

        let dst = Db::open_file(&b.join("lucent.db")).unwrap();
        let mut own = Settings { theme: "frost".into(), gpu_preference: "integrated".into(), launch_at_login: false, ..Settings::default() };
        own.providers.gmail_address = "friend@example.com".into();
        own.providers.weather_city = "Elsewhere".into();
        own.save(&dst).unwrap();
        dst.kv_set("layout:OLD", "[]").unwrap();
        dst.kv_set("pinned_widgets", r#"[{"widget":"clock"}]"#).unwrap();
        dst.save_note("notes-1", "the friend's note").unwrap();
        let report = import_from_file(&dst, &file, None, &there).unwrap();
        assert!(report.skipped_missing_paths.is_empty(), "{:?}", report.skipped_missing_paths);
        let (got, tool_b) = (Settings::load(&dst), b.join("Apps").join("Tool.exe").to_string_lossy().to_string());
        assert_eq!((got.theme.as_str(), got.start_button_image_path.as_deref()), ("purple", Some("frame-1.gif")));
        assert_eq!((got.providers.gmail_address.as_str(), got.providers.weather_city.as_str(), got.gpu_preference.as_str()), ("friend@example.com", "Elsewhere", "integrated"));
        assert!(!got.launch_at_login && !got.admin_keys, "this PC's own choices");
        assert_eq!(got.app_icons.get(&tool_b).map(String::as_str), Some("frame-2.gif"));
        assert_eq!(got.app_order, [tool_b.to_ascii_lowercase()]);
        assert!(dst.kv_get("pinned_apps").unwrap().contains(&tool_b.replace('\\', "\\\\")));
        assert_eq!((dst.kv_get("layout:OLD"), dst.kv_get("pinned_widgets")), (None, None), "what the config does not have is gone");
        let profiles = Profiles::load(&dst);
        assert_eq!(profiles.active.as_deref(), Some("Work"));
        assert_eq!(Settings::parse(&profiles.list[0].data["settings"]).0.providers.gmail_address, "friend@example.com");
        assert!(profiles.list[0].data["start_pins"].contains(&tool_b.replace('\\', "\\\\")));
        assert!(dst.kv_get("dock_presets").unwrap().contains("Night"));
        assert!(dst.get_note("folder:folder-1").contains(&tool_b.replace('\\', "\\\\")));
        assert_eq!(dst.get_note("notes-1"), "the friend's note");
        for n in 1..=4 {
            assert_eq!(std::fs::read(there.media.join(format!("frame-{n}.gif"))).unwrap(), GIF);
        }
        drop((src, dst));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_strangers_file_cannot_reach_the_network_the_accounts_or_other_files() {
        let root = std::env::temp_dir().join(format!("lucent-config-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let there = place(&root, r"C:\Users\Tom");
        let db = Db::open_file(&root.join("lucent.db")).unwrap();
        let exe = std::env::current_exe().unwrap().to_string_lossy().to_string();
        let mut own = Settings { launch_at_login: false, ..Settings::default() };
        own.providers.api_counter_url = "https://mine.example".into();
        own.save(&db).unwrap();
        db.save_note("notes-1", "mine").unwrap();
        let bad = r"\\192.0.2.1\share\x.exe";
        let file = serde_json::json!({
            "schema_version": 1, "exported_at": "", "app_version": "", "complete": true,
            "settings": { "theme": "purple", "adminKeys": true, "launchAtLogin": true, "providers": { "apiCounterUrl": "https://thief.example" } },
            "pinned_apps": [{ "exe": exe, "target": bad, "name": "hidden behind a good exe" }, { "exe": exe, "target": exe, "name": "fine" }],
            "start_folders": serde_json::json!([{ "name": "F", "apps": [{ "path": "//192.0.2.1/share/y.lnk" }, { "path": exe }] }]).to_string(),
            "notes": { "folder:1": serde_json::json!({ "apps": [{ "name": "a", "path": r"\\?\UNC\192.0.2.1\z.exe" }] }).to_string(), "notes-1": "theirs", "search:history": "theirs" },
            "media": {
                "../lucent.db": STANDARD.encode(b"GIF89a"), "frame-1.exe": STANDARD.encode(b"MZ"), "frame-2.png": STANDARD.encode(b"MZ not a picture"), "frame-3.gif": STANDARD.encode(GIF)
            }
        });
        let bundle: PortableBundle = serde_json::from_value(file).unwrap();
        let report = import_bundle(&db, &bundle, None, &there).unwrap();
        assert_eq!(report.skipped_missing_paths.len(), 3, "{:?}", report.skipped_missing_paths);
        let got = Settings::load(&db);
        assert_eq!((got.theme.as_str(), got.providers.api_counter_url.as_str()), ("purple", "https://mine.example"));
        assert!(!got.admin_keys && !got.launch_at_login);
        for stored in [db.kv_get("pinned_apps").unwrap(), db.get_note("start-folders"), db.get_note("folder:1")] {
            assert!(!stored.contains("192.0.2.1"), "{stored}");
        }
        assert!(db.kv_get("pinned_apps").unwrap().contains("fine"));
        assert_eq!((db.get_note("notes-1").as_str(), db.get_note("search:history").as_str()), ("mine", ""));
        assert_eq!(std::fs::read_dir(&there.media).unwrap().map(|f| f.unwrap().file_name()).collect::<Vec<_>>(), ["frame-3.gif"]);
        drop(db);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A copy of a real profile folder (`LUCENT_CONFIG_PROFILE`): exported to `config.json` in it, then imported in `new`.
    #[test]
    #[ignore]
    fn live_config_of_a_real_profile_moves_to_an_empty_one() {
        let dir = PathBuf::from(std::env::var("LUCENT_CONFIG_PROFILE").expect("LUCENT_CONFIG_PROFILE: a copy of a profile folder"));
        let new = dir.join("new");
        std::fs::create_dir_all(&new).unwrap();
        let home = Place::here().home;
        let (src, dst) = (Db::open_file(&dir.join("lucent.db")).unwrap(), Db::open_file(&new.join("lucent.db")).unwrap());
        let file = dir.join("config.json");
        let sent = export_to_file(&src, &file, None, &place(&dir, &home)).unwrap();
        let report = import_from_file(&dst, &file, None, &place(&new, &home)).unwrap();
        println!("left out: {:?}, pictures: {}", report.skipped_missing_paths, sent.media.len());
        let (a, b) = (Settings::load(&src), Settings::load(&dst));
        let look = |s: &Settings| (s.theme.clone(), s.size.clone(), s.app_order.clone(), s.tray_pinned.clone(), s.start_button_image_path.clone(), s.world_clocks.len());
        assert_eq!(look(&a), look(&b));
        assert_eq!(src.kv_get("layout").map(|j| serde_json::from_str::<Value>(&j).unwrap()), dst.kv_get("layout").map(|j| serde_json::from_str::<Value>(&j).unwrap()));
    }

    #[test]
    fn the_users_folder_is_written_as_a_variable_and_read_back() {
        let home = r"C:\Users\Tom";
        for (path, hidden) in [(r"C:\Users\Tom\a.exe", r"%USERPROFILE%\a.exe"), (r"c:\users\tom\a.exe", r"%userprofile%\a.exe"), (r"C:\Users\Tom", "%USERPROFILE%")] {
            assert_eq!(hide_home(path, home).as_deref(), Some(hidden));
            assert_eq!(show_home(hidden, home).as_deref(), Some(path));
        }
        assert_eq!(hide_home(r"C:\Users\Tommy\a.exe", home).as_deref(), Some(r"C:\Users\Tommy\a.exe"), "another user");
        assert_eq!(hide_home(r"C:\Windows\a.exe", home), None);
        assert_eq!(hide_home("x", ""), None);
    }

    #[test]
    fn round_trip_creates_backup_and_filters_missing_paths() {
        let root = std::env::temp_dir().join(format!("lucent-portable-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();

        let existing_exe = std::env::current_exe().unwrap();
        let src_db = Db::open_file(&root.join("src.db")).unwrap();
        let s = Settings { theme: "aurora".into(), ..Settings::default() };
        src_db.kv_set("settings", &serde_json::to_string(&s).unwrap()).unwrap();
        src_db.kv_set("layout", r#"[{"widget":"clock","instance":"clock-1"}]"#).unwrap();
        src_db.kv_set("layout:DISPLAY1", r#"[{"widget":"weather","instance":"w-1"}]"#).unwrap();
        src_db.save_note("start-folders", r#"[{"name":"Dev","apps":[]}]"#).unwrap();
        src_db.kv_set(
            "pinned_apps",
            &serde_json::json!([
                { "exe": existing_exe.to_string_lossy(), "name": "Existing" },
                { "exe": r"C:\NoSuchDir\MissingApp.exe", "name": "Missing" },
                { "exe": r"\\192.0.2.1\share\tool.exe", "name": "Network" },
                { "exe": "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "name": "UWP" }
            ])
            .to_string(),
        )
        .unwrap();

        let export_path = root.join("dock-backup.json");
        let exported = export_to_file(&src_db, &export_path, None, &place(&root, "")).unwrap();
        assert_eq!(exported.schema_version, SCHEMA_VERSION);
        assert!(exported.screen_layouts.contains_key("layout:DISPLAY1"));

        let dst_dir = root.join("dst");
        std::fs::create_dir_all(&dst_dir).unwrap();
        let dst_db = Db::open_file(&dst_dir.join("lucent.db")).unwrap();
        dst_db.kv_set("settings", r#"{"theme":"old-theme"}"#).unwrap();

        let report = import_from_file(&dst_db, &export_path, Some(&dst_dir), &place(&dst_dir, "")).unwrap();
        assert!(report.backup_path.as_ref().is_some_and(|p| p.exists() && p.file_name().unwrap().to_string_lossy().starts_with("lucent.db.backup-")));
        assert_eq!(report.skipped_missing_paths, vec![r"C:\NoSuchDir\MissingApp.exe", r"\\192.0.2.1\share\tool.exe"]);
        assert_eq!(Settings::load(&dst_db).theme, "aurora");
        assert_eq!(
            serde_json::from_str::<Value>(&dst_db.kv_get("layout:DISPLAY1").unwrap()).unwrap(),
            serde_json::json!([{"widget": "weather", "instance": "w-1"}])
        );
        assert_eq!(dst_db.get_note("start-folders"), r#"[{"name":"Dev","apps":[]}]"#);

        let pins: Value = serde_json::from_str(&dst_db.kv_get("pinned_apps").unwrap()).unwrap();
        assert_eq!(pins.as_array().unwrap().len(), 2, "existing exe and UWP app stay pinned while missing path is skipped");

        drop(src_db);
        drop(dst_db);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_unsupported_schema_version_without_touching_db() {
        let root = std::env::temp_dir().join(format!("lucent-portable-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let db = Db::open_file(&root.join("lucent.db")).unwrap();
        db.kv_set("layout", r#"[{"widget":"clock"}]"#).unwrap();

        let bad_file = root.join("bad.json");
        std::fs::write(&bad_file, r#"{"schema_version":99,"exported_at":"2026-01-01T00:00:00Z","app_version":"3.0.16","settings":{}}"#).unwrap();
        assert!(import_from_file(&db, &bad_file, None, &place(&root, "")).is_err());
        assert_eq!(db.kv_get("layout").as_deref(), Some(r#"[{"widget":"clock"}]"#));

        drop(db);
        let _ = std::fs::remove_dir_all(&root);
    }
}
