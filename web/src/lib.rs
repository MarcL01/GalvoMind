//! WASM entry point for the design & control suite.
//!
//! All UI lives in `suite-ui` so the desktop emulator can run the very same
//! suite natively. This crate only boots it inside the browser canvas.

/// Called automatically when the WASM module loads.
#[cfg_attr(target_arch = "wasm32", wasm_bindgen::prelude::wasm_bindgen(start))]
pub fn main() {
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();

    let suite = suite_ui::Suite::new(show_engine::demo::presets()).expect("create suite window");
    slint::ComponentHandle::run(&suite.window).expect("run suite");
    // In the browser `run` returns immediately and the event loop keeps
    // going; keep the window and its timers alive for the page's lifetime.
    std::mem::forget(suite);
}
