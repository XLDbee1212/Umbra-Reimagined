//! The README's pictures (docs/player.jpg, docs/themes.jpg): the real dock and the real floating player, drawn by the
//! app's own renderer over a made-up wallpaper with made-up music. Off screen: no window is shown and the desktop is
//! never captured.
//!
//! Run by scripts/gen_readme_pictures.py, which makes the wallpaper and the cover first and adds the titles after.

use std::path::{Path, PathBuf};

use image::RgbaImage;
use lucent_core::i18n::Lang;
use lucent_core::storage::settings::Settings;
use lucent_core::win32::apps_enum::{self, AppEntry, AppWindow};
use lucent_render::{GlassDraw, GlassRenderer, Gpu};
use serde_json::{Value, json};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::platform::windows::{EventLoopBuilderExtWindows, WindowAttributesExtWindows};
use winit::window::{Window, WindowId};

use crate::dock::{Dock, PAD};
use crate::island::Island;
use crate::panel::{Panel, Style};
use crate::ui::icons;
use crate::ui::theme::{self, Body};
use crate::widgets::{self, Item, Span};

const TITLE: &str = "Totality";
const ARTIST: &str = "Umbra";
/// (start ms, line): made up for the picture.
const LYRICS: [(i64, &str); 4] = [(0, "The day went quiet"), (60_000, "Stay in the shadow with me"), (66_000, "until the light comes round"), (72_000, "and the morning starts again")];
const AT_MS: i64 = 64_500;

/// (theme, vertical centre in the picture, px).
const DOCKS: [(&str, f32); 5] = [("liquid-glass", 318.0), ("obsidian", 434.0), ("purple", 550.0), ("cerulean", 666.0), ("orange", 782.0)];

struct Wallpaper {
    img: RgbaImage,
    bgra: Vec<u8>,
}

impl Wallpaper {
    fn open(path: &Path) -> Wallpaper {
        let img = image::open(path).expect("wallpaper").to_rgba8();
        let bgra = img.pixels().flat_map(|p| [p[2], p[1], p[0], 255]).collect();
        Wallpaper { img, bgra }
    }

    /// Lay a premultiplied picture over it, its top-left at (x, y).
    fn lay(&mut self, x: i32, y: i32, w: u32, px: &[u8]) {
        for (i, s) in px.chunks_exact(4).enumerate() {
            let (dx, dy) = (x + (i as u32 % w) as i32, y + (i as u32 / w) as i32);
            if dx < 0 || dy < 0 || dx >= self.img.width() as i32 || dy >= self.img.height() as i32 {
                continue;
            }
            let d = self.img.get_pixel_mut(dx as u32, dy as u32);
            for c in 0..3 {
                d[c] = (s[c] as u32 + d[c] as u32 * (255 - s[3] as u32) / 255).min(255) as u8;
            }
        }
    }
}

fn media(cover: &str) -> Value {
    json!({
        "available": true, "title": TITLE, "artist": ARTIST, "album": "", "status": "Playing", "sourceApp": "", "isLiner": false,
        "thumbnail": cover, "canNext": true, "canPrevious": true, "canSeek": true,
        "durationMs": 214_000, "positionMs": AT_MS, "positionAt": chrono::Utc::now().timestamp_millis(),
    })
}

/// Apps every Windows has, two of them open.
fn apps() -> Vec<AppEntry> {
    let windows = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let store = |id: &str| format!(r"shell:AppsFolder\{id}!App");
    [
        ("File Explorer", format!(r"{windows}\explorer.exe"), true),
        ("Microsoft Edge", r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe".into(), true),
        ("Terminal", store("Microsoft.WindowsTerminal_8wekyb3d8bbwe"), false),
        ("Photos", store("Microsoft.Windows.Photos_8wekyb3d8bbwe"), false),
        ("Paint", store("Microsoft.Paint_8wekyb3d8bbwe"), false),
        ("Calculator", store("Microsoft.WindowsCalculator_8wekyb3d8bbwe"), false),
    ]
    .into_iter()
    .enumerate()
    .filter(|(_, (_, path, _))| apps_enum::icon_png(path).is_some())
    .map(|(i, (name, path, open))| AppEntry {
        id: path.clone(),
        name: name.into(),
        exe_path: None,
        icon_key: path.clone(),
        pinned_path: Some(path.clone()),
        launch_path: Some(path),
        windows: if open { vec![AppWindow { hwnd: i as i64 + 1, title: name.into(), is_minimized: false, is_active: i == 0 }] } else { Vec::new() },
        is_active: open && i == 0,
    })
    .collect()
}

fn icon(key: &str) -> Option<Vec<Vec<u8>>> {
    if key.starts_with("brand:") {
        widgets::brand::icon_mips(key)
    } else if let Some(name) = key.strip_prefix("lucide:") {
        icons::lucide_mips(name)
    } else if let Some(theme) = key.strip_prefix("lucent:") {
        widgets::brand::capsule_png(theme).and_then(icons::icon_mips)
    } else if key.starts_with("metric:") {
        widgets::system::metric_png(key).and_then(icons::icon_mips)
    } else {
        icons::icon_mips(&apps_enum::icon_png(key)?)
    }
}

fn settings(theme: &str) -> Settings {
    Settings { theme: theme.into(), size: "medium".into(), show_lyrics: true, start_button_width: 1.0, language: "en".into(), ..Settings::default() }
}

fn draw_docks(renderer: &mut GlassRenderer, wall: &mut Wallpaper, cover: &str, palette: [[f32; 3]; 3]) {
    const S: f32 = 1.7;
    let (w, _) = wall.img.dimensions();
    for (id, centre) in DOCKS {
        let mut d = Dock::new(settings(id), Lang::En);
        let item = |widget: &str, span| Item { instance: widget.into(), widget: widget.into(), span };
        d.set_layout(vec![item("apps", Span::Auto), item("media", Span::Two), item("weather", Span::Two), item("clock", Span::One)]);
        d.widgets.data.apply("media:state", media(cover));
        d.widgets.data.apply("ambient:palette", json!(palette));
        d.widgets.data.apply("provider:update", json!({ "id": "weather", "status": "ok", "data": { "city": "Lisbon", "unit": "C", "current": 21, "code": 0, "isDay": false, "high": 24, "low": 14, "hourly": [], "daily": [] } }));
        let win_h = d.window_height();
        d.set_window(w as f32 / S, win_h);
        let height = (win_h * S).round() as u32;
        let mut wanted = d.set_apps(apps());
        if let Some(m) = widgets::brand::stone_image(id).and_then(|b| icons::load_media(b, 128)) {
            renderer.set_media(m.w, m.h, &m.frames[0].0);
        }
        // Until the entrance and the icons have settled.
        let mut frame = None;
        for _ in 0..150 {
            for key in wanted.drain(..) {
                match icon(&key) {
                    Some(mips) => renderer.set_icon(d.icons.assign(&key), &mips),
                    None => eprintln!("no icon for {key}"),
                }
            }
            let mut f = d.frame(1.0 / 60.0, renderer.text(), S);
            wanted.append(&mut f.load_icons);
            for (key, src) in f.load_pictures.drain(..) {
                if let Some((mips, uv)) = icons::picture_bytes(&src).as_deref().and_then(icons::picture_mips) {
                    renderer.set_picture(d.pictures.assign(&key, uv), &mips);
                }
            }
            frame = Some(f);
        }
        let f = frame.unwrap();
        let pill = f.pill;
        let top = centre - (pill[1] + pill[3] / 2.0) * S;
        let body = d.body(true);
        let live = body == Body::Live;
        let inner = [pill[0] * S, top + pill[1] * S, pill[2] * S, pill[3] * S];
        let lum = if live {
            renderer.upload(w, wall.img.height(), &wall.bgra);
            crate::pill_luminance(&wall.bgra, w, inner.map(|v| v as u32)).0
        } else {
            let c = d.theme.surface;
            let px = |v: f32| (v * 255.0).round() as u8;
            renderer.upload(32, 16, &[px(c[2]), px(c[1]), px(c[0]), 0xFF].repeat(32 * 16));
            0.0
        };
        let look = crate::dock_look(&d, body, live, false, lum, S as f64);
        let tall = PAD + look.reach;
        let glass = GlassDraw {
            look,
            hover: f.hover,
            viewport: [(pill[0] - PAD) * S, (pill[1] - tall) * S, (pill[2] + 2.0 * PAD) * S, (pill[3] + 2.0 * tall) * S],
            inner: if live { inner } else { [0.0, 0.0, 32.0, 16.0] },
        };
        let px = renderer.picture((w, height), &glass, &[], &f.quads, &f.texts, f.over).expect("dock picture");
        wall.lay(0, top.round() as i32, w, &px);
    }
}

fn draw_player(event_loop: &ActiveEventLoop, gpus: &mut Vec<Gpu>, wall: &mut Wallpaper, cover: &str, palette: [[f32; 3]; 3]) {
    const SCALE: f32 = 2.55;
    const MIDDLE: f32 = 560.0;
    let mut panel = Panel::new(event_loop, gpus, (0, 0), (280.0, 48.0), 18.0, Lang::En, "UmbraReadmePicture", false).expect("panel");
    panel.scale = SCALE as f64;
    let mut island = Island::with_panel(panel, true);
    let settings = settings("liquid-glass");
    let (theme, size) = (theme::theme(&settings.theme, &settings.accent), theme::size(&settings.size));
    let style = Style { settings: &settings, theme: &theme, size: &size, lang: Lang::En };
    let (w, h) = wall.img.dimensions();
    let bgra = wall.bgra.clone();
    // Live before the colours come: they hide the glass of a card that is not.
    island.panel.set_backdrop(w, h, &bgra, (0.0, 0.0));
    island.apply("ambient:palette", json!(palette));
    let mut at = (0.0, 0.0);
    let started = std::time::Instant::now();
    // The card grows for its lyrics, then the line slides in.
    for n in 0.. {
        // The clock of the song stands still while the picture is made.
        island.apply("media:state", media(cover));
        let card = island.panel.card;
        at = ((w as f32 - card.0 * SCALE) / 2.0, MIDDLE - card.1 * SCALE / 2.0);
        island.panel.set_backdrop(w, h, &bgra, at);
        let frame = island.draw(&style);
        for (key, src) in frame.pictures {
            if let Some((mips, uv)) = icons::picture_bytes(&src).as_deref().and_then(icons::picture_mips) {
                island.panel.set_picture(&key, &mips, uv);
            }
        }
        for key in frame.icons {
            if let Some(mips) = icon(&key) {
                island.panel.set_icon(&key, &mips);
            }
        }
        if n == 0 {
            island.apply("lyrics", json!({ "key": widgets::act::lyrics_key(ARTIST, TITLE), "lines": LYRICS }));
        }
        if started.elapsed().as_secs_f32() > 1.5 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    let (pw, _, px) = island.panel.picture.take().expect("player picture");
    let pad = PAD * SCALE;
    wall.lay((at.0 - pad).round() as i32, (at.1 - pad).round() as i32, pw, &px);
}

struct Pictures {
    dir: PathBuf,
}

impl ApplicationHandler for Pictures {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        use base64::Engine;
        let png = std::fs::read(self.dir.join("cover.png")).expect("cover.png");
        let cover = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png));
        let palette = crate::ambiance::Cover::decode(&cover).expect("cover colours").palette;

        let attrs = Window::default_attributes().with_visible(false).with_active(false).with_decorations(false).with_no_redirection_bitmap(true).with_skip_taskbar(true);
        let window = std::sync::Arc::new(event_loop.create_window(attrs).expect("hidden window"));
        let instance = lucent_render::instance();
        let surface = instance.create_surface(window.clone()).expect("surface");
        let gpu = Gpu::new(&instance, &surface, None).expect("GPU");
        let mut renderer = GlassRenderer::new(&gpu, surface, 64, 64, "en").expect("renderer");
        let mut gpus = vec![gpu];

        let mut wall = Wallpaper::open(&self.dir.join("wallpaper.png"));
        draw_docks(&mut renderer, &mut wall, &cover, palette);
        wall.img.save(self.dir.join("themes.png")).expect("themes.png");
        let mut wall = Wallpaper::open(&self.dir.join("wallpaper.png"));
        draw_player(event_loop, &mut gpus, &mut wall, &cover, palette);
        wall.img.save(self.dir.join("player.png")).expect("player.png");
        event_loop.exit();
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
}

#[test]
#[ignore = "draws the README's pictures, needs a GPU: python scripts/gen_readme_pictures.py"]
fn draw_the_readme_pictures() {
    let dir = PathBuf::from(std::env::var("LUCENT_README_PICTURES").expect("LUCENT_README_PICTURES: the folder with wallpaper.png and cover.png"));
    let event_loop = EventLoop::builder().with_any_thread(true).build().expect("event loop");
    event_loop.run_app(&mut Pictures { dir }).expect("run");
}
