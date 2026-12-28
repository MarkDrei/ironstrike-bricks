//! Start settings, from the URL query on the web (`?test&seed=7&step=manual`) or from
//! command-line arguments natively (`--test --seed 7`).

use bevy::prelude::*;

/// Fixed time step used in test mode.
pub const TEST_STEP_SECONDS: f32 = 1.0 / 30.0;

#[derive(Resource, Clone, Debug)]
pub struct Settings {
    /// Reproducible mode: fixed seed, fixed camera path, fixed time steps.
    pub test: bool,
    pub seed: u64,
    /// Test mode only: time advances only when the page asks for it (frame-by-frame videos).
    pub manual_step: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { test: false, seed: 1234, manual_step: false }
    }
}

impl Settings {
    fn apply(&mut self, key: &str, value: Option<&str>) {
        match key {
            "test" => self.test = value.is_none_or(|v| v != "0"),
            "seed" => {
                if let Some(seed) = value.and_then(|v| v.parse().ok()) {
                    self.seed = seed;
                }
            }
            "step" => self.manual_step = value == Some("manual"),
            _ => {}
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn from_env() -> Self {
        let mut s = Self::default();
        let search = web_sys::window().and_then(|w| w.location().search().ok()).unwrap_or_default();
        if let Ok(params) = web_sys::UrlSearchParams::new_with_str(&search) {
            for key in ["test", "seed", "step"] {
                if params.has(key) {
                    let v = params.get(key);
                    let v = v.as_deref().filter(|v| !v.is_empty());
                    s.apply(key, v);
                }
            }
        }
        s.manual_step &= s.test;
        s
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_env() -> Self {
        let mut s = Self::default();
        let args: Vec<String> = std::env::args().skip(1).collect();
        let mut i = 0;
        while i < args.len() {
            if let Some(key) = args[i].strip_prefix("--") {
                let value = args.get(i + 1).filter(|v| !v.starts_with("--")).map(String::as_str);
                if value.is_some() {
                    i += 1;
                }
                s.apply(key, value);
            }
            i += 1;
        }
        s.manual_step &= s.test;
        s
    }
}
