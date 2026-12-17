//! WebAssembly entry points. The browser build of the Keytier UI calls the
//! same JSON commands as the desktop app, so the web demo runs the real engine
//! entirely on the device.

#![forbid(unsafe_code)]

use wasm_bindgen::prelude::*;

/// Run a Keytier command. Returns `{"ok": …}` or `{"error": "…"}` as JSON.
#[wasm_bindgen]
pub fn dispatch(method: &str, input: &str) -> String {
    keytier_core::api::dispatch_str(method, input)
}

/// Engine version.
#[wasm_bindgen]
pub fn version() -> String {
    keytier_core::VERSION.to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn dispatches() {
        assert!(super::dispatch("version", "").contains(keytier_core::VERSION));
    }
}
