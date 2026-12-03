//! Browser design & control suite.
//!
//! Served from the device's flash; talks to the device over REST + WebSocket
//! (`api-types`). Heavy work (editing, preview rendering, LLM calls with the
//! user's own API key) happens here in the browser, not on the ESP32.
//!
//! Pages (see docs/web-suite.md):
//! * Dashboard – status, DACs, play/stop (read-only until unlocked)
//! * Editor    – preset/show editor with live preview (same `show-engine` as the device)
//! * Shows     – library, ILDA import, timeline
//! * Display   – pixel-exact mirror of the 2" touchscreen (also `/display?embed=1` for iframes)
//! * Settings  – password, network, projector geometry, safety zones, AI/LLM
//!
//! TODO(phase-2): `leptos_router` routes, WebSocket client, auth flow.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Page {
    Dashboard,
    Editor,
    Shows,
    Display,
    Settings,
}

impl Page {
    const ALL: [Page; 5] = [
        Page::Dashboard,
        Page::Editor,
        Page::Shows,
        Page::Display,
        Page::Settings,
    ];
    fn label(self) -> &'static str {
        match self {
            Page::Dashboard => "Dashboard",
            Page::Editor => "Editor",
            Page::Shows => "Shows",
            Page::Display => "Display",
            Page::Settings => "Settings",
        }
    }
}

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(App);
}

#[component]
fn App() -> impl IntoView {
    let (page, set_page) = signal(Page::Dashboard);
    let unlocked = RwSignal::new(false);
    view! {
        <nav>
            {Page::ALL.into_iter().map(|p| view! {
                <button class:active=move || page.get() == p on:click=move |_| set_page.set(p)>{p.label()}</button>
            }).collect_view()}
            <span class="spacer"></span>
            <span class="lock">{move || if unlocked.get() { "Unlocked" } else { "Read-only" }}</span>
        </nav>
        <main>
            {move || match page.get() {
                Page::Dashboard => view! { <Placeholder title="Dashboard" text="Live status, DAC list, play/stop. Controls unlock after entering the device password." /> }.into_any(),
                Page::Editor => view! { <Editor /> }.into_any(),
                Page::Shows => view! { <Placeholder title="Shows" text="Show library, ILDA import, cue timeline, LLM assistant." /> }.into_any(),
                Page::Display => view! { <DisplayMirror /> }.into_any(),
                Page::Settings => view! { <Placeholder title="Settings" text="Password, Wi-Fi, laser network, projector geometry, safety zones, AI." /> }.into_any(),
            }}
        </main>
    }
}

#[component]
fn Placeholder(title: &'static str, text: &'static str) -> impl IntoView {
    view! { <div class="card"><h2>{title}</h2><p>{text}</p></div> }
}

/// Renders a demo preset with the shared `show-engine` + `laser-core`
/// pipeline: the exact points the projector would receive.
#[component]
fn Editor() -> impl IntoView {
    let canvas = NodeRef::<leptos::html::Canvas>::new();
    Effect::new(move |_| {
        let Some(c) = canvas.get() else { return };
        let preset = show_model::Preset {
            id: "demo".into(),
            name: "Demo".into(),
            layers: vec![show_model::Layer {
                generator: show_model::Generator::Lissajous {
                    a: 3.0,
                    b: 2.0,
                    delta: 0.5,
                    size: 0.8,
                },
                color: show_model::ColorSource::Rainbow { speed: 0.0 },
                transform: show_model::TransformParams::default(),
                modulations: vec![],
            }],
        };
        let frame = show_engine::render(&preset, 0.0, &audio_ai::ShowControl::default());
        let pts =
            laser_core::blanking::join(&frame, &laser_core::blanking::BlankingConfig::default());
        draw_points(&c, &pts);
    });
    view! {
        <div class="card">
            <h2>"Editor"</h2>
            <p>"Preview uses the same renderer as the device. Full editor (layers, modulation, timeline) is phase 3."</p>
            <canvas class="preview" node_ref=canvas width="480" height="480"></canvas>
        </div>
    }
}

fn draw_points(canvas: &web_sys::HtmlCanvasElement, pts: &[laser_core::Point]) {
    let Ok(Some(ctx)) = canvas.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx.dyn_into::<web_sys::CanvasRenderingContext2d>() else {
        return;
    };
    let (w, h) = (f64::from(canvas.width()), f64::from(canvas.height()));
    ctx.set_fill_style_str("#000");
    ctx.fill_rect(0.0, 0.0, w, h);
    ctx.set_line_width(2.0);
    let map = |p: &laser_core::Point| {
        (
            f64::midpoint(f64::from(p.x), 1.0) * w,
            (1.0 - f64::midpoint(f64::from(p.y), 1.0)) * h,
        )
    };
    for seg in pts.windows(2) {
        if seg[1].is_blank() {
            continue;
        }
        let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        ctx.set_stroke_style_str(&format!(
            "rgb({},{},{})",
            to8(seg[1].r),
            to8(seg[1].g),
            to8(seg[1].b)
        ));
        let (a, b) = (map(&seg[0]), map(&seg[1]));
        ctx.begin_path();
        ctx.move_to(a.0, a.1);
        ctx.line_to(b.0, b.1);
        ctx.stroke();
    }
}

/// Mirror of the physical 240x320 display. Frames arrive as binary WebSocket
/// messages (`api_types::display`); clicks/drags are sent back as touches.
#[component]
fn DisplayMirror() -> impl IntoView {
    view! {
        <div class="card">
            <h2>"Device display"</h2>
            <p>"Pixel-exact mirror of the touchscreen. Embeddable via "<code>"/display?embed=1"</code>". Touch input requires unlock."</p>
            <canvas class="device" width=api_types::display::WIDTH height=api_types::display::HEIGHT></canvas>
        </div>
    }
}
