//! Start settings, from the URL query on the web (`?test&seed=7&step=manual&view=player&fly`) or
//! from command-line arguments natively (`--test --seed 7 --view player --fly`).
//! `test` must come before `view` (it resets the view to orbit).

use bevy::prelude::*;

/// Fixed time step used in test mode.
pub const TEST_STEP_SECONDS: f32 = 1.0 / 30.0;

#[derive(Resource, Clone, Debug)]
pub struct Settings {
    /// Reproducible mode: fixed seed, fixed camera path, fixed time steps.
    pub test: bool,
    /// World seed (`seed=7`). Without it: the seed of the save, or `HOME_SEED` in a new game.
    pub seed: Option<u64>,
    /// Parallel world of a new game (`world=-2`).
    pub world: i32,
    /// Start in the boat at the `cam` position (`boat`), for test images.
    pub boat: bool,
    /// Save and load even in test mode (`save`).
    pub save: bool,
    /// Test mode only: time advances only when the page asks for it (frame-by-frame videos).
    pub manual_step: bool,
    /// Orbit: camera circles the world (default in test mode). Player: first-person control.
    /// Set with `view=orbit|player`.
    pub orbit_view: bool,
    /// Start in fly mode (`fly`).
    pub start_flying: bool,
    /// Show the touch overlay from the start (`touch`), e.g. for screenshots.
    pub touch_ui: bool,
    /// Time of day at start in hours (`time=20.5`).
    pub start_hour: Option<f32>,
    /// Time of day runs this much faster (`lapse=75`), for time-lapse videos.
    pub lapse: f32,
    /// Start flying here (`cam=x,y,z,yaw,pitch`, angles in radians), for test images.
    pub cam: Option<[f32; 5]>,
    /// Graphics levels (`gfx=1200`, see `gfx.rs`) instead of the saved ones.
    pub gfx: Option<String>,
    /// Open the graphics menu at start (`menu`).
    pub menu: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            test: false,
            seed: None,
            world: 0,
            boat: false,
            save: false,
            manual_step: false,
            orbit_view: false,
            start_flying: false,
            touch_ui: false,
            start_hour: None,
            lapse: 1.0,
            cam: None,
            gfx: None,
            menu: false,
        }
    }
}

impl Settings {
    pub fn apply(&mut self, key: &str, value: Option<&str>) {
        match key {
            "test" => {
                self.test = value.is_none_or(|v| v != "0");
                self.orbit_view = self.test;
            }
            "view" => self.orbit_view = value == Some("orbit"),
            "fly" => self.start_flying = value.is_none_or(|v| v != "0"),
            "touch" => self.touch_ui = value.is_none_or(|v| v != "0"),
            "world" => self.world = value.and_then(|v| v.parse().ok()).unwrap_or(0),
            "boat" => self.boat = value.is_none_or(|v| v != "0"),
            "save" => self.save = value.is_none_or(|v| v != "0"),
            "gfx" => self.gfx = value.map(str::to_string),
            "menu" => self.menu = value.is_none_or(|v| v != "0"),
            "lapse" => self.lapse = value.and_then(|v| v.parse().ok()).unwrap_or(1.0),
            "cam" => {
                let n: Vec<f32> = value.unwrap_or("").split(',').filter_map(|v| v.parse().ok()).collect();
                self.cam = n.try_into().ok();
            }
            "time" => {
                if let Some(h) = value.and_then(|v| v.parse::<f32>().ok()) {
                    self.start_hour = Some(h.rem_euclid(24.0));
                }
            }
            "seed" => {
                if let Some(seed) = value.and_then(|v| v.parse().ok()) {
                    self.seed = Some(seed);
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
            for key in [
                "test", "view", "fly", "touch", "time", "lapse", "cam", "gfx", "menu", "save", "world",
                "boat", "seed", "step",
            ] {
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
