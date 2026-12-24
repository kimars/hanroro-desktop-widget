use super::*;
use std::time::{Duration, Instant};
fn follow(current: f64, target: f64, dt: f64, rate: f64) -> f64 {
    current + (target - current) * (-(-rate * dt.clamp(0., 0.1)).exp_m1())
}
#[derive(Clone, Debug)]
pub struct Motion {
    pub x: f64,
    pub y: f64,
    direction: i32,
    mode: &'static str,
    age: f64,
    until: f64,
    velocity: f64,
    horizontal: f64,
    landing: f64,
    rng: u64,
}
impl Default for Motion {
    fn default() -> Self {
        Self {
            x: 80.,
            y: 0.,
            direction: 1,
            mode: "idle",
            age: 0.,
            until: 2.,
            velocity: 0.,
            horizontal: 0.,
            landing: 0.,
            rng: chrono::Utc::now().timestamp_nanos_opt().unwrap_or(47) as u64,
        }
    }
}
impl Motion {
    fn random(&mut self) -> f64 {
        self.rng = self
            .rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.rng >> 11) as f64 / ((1u64 << 53) as f64)
    }
    fn step(&mut self, dt: f64, bounds: [f64; 4], size: f64, speed: f64, walking: bool) {
        let dt = dt.clamp(0., 0.05);
        self.age += dt;
        self.landing = (self.landing - dt).max(0.);
        let [left, top, right, bottom] = bounds;
        let floor = (bottom - size).max(top);
        if self.mode == "held" {
            self.horizontal = 0.;
            return;
        }
        if !walking && self.mode == "walk" {
            self.mode = "idle";
            self.age = 0.;
            self.until = 3.;
        }
        self.horizontal = follow(
            self.horizontal,
            if self.mode == "walk" && walking {
                self.direction as f64 * speed
            } else {
                0.
            },
            dt,
            10.,
        );
        if self.horizontal.abs() < 0.05 {
            self.horizontal = 0.;
        }
        self.x += self.horizontal * dt;
        if self.mode == "fall" {
            self.velocity = (self.velocity + 1200. * dt).min(1000.);
            self.y += self.velocity * dt;
            if self.y >= floor {
                self.y = floor;
                self.mode = "sit";
                self.age = 0.;
                self.until = 1.5;
                self.velocity = 0.;
                self.landing = 0.4;
            }
        } else if self.mode == "walk" && walking {
            self.y = floor;
            if self.x <= left {
                self.direction = 1;
                self.horizontal = self.horizontal.abs() * 0.3;
            } else if self.x >= right - size {
                self.direction = -1;
                self.horizontal = -self.horizontal.abs() * 0.3;
            }
        } else {
            self.y = floor;
        }
        self.x = self.x.clamp(left, (right - size).max(left));
        self.y = self.y.clamp(top, floor);
        if self.mode != "fall" && self.age >= self.until {
            self.mode = if walking && self.mode != "walk" {
                "walk"
            } else if self.random() < 0.5 {
                "idle"
            } else {
                "sit"
            };
            self.age = 0.;
            self.until = if self.mode == "walk" {
                4. + self.random() * 6.
            } else {
                2. + self.random() * 3.
            };
        }
    }
}
pub struct Pet {
    motion: Motion,
    active: bool,
    screen: Value,
    bounds: [f64; 4],
    size: f64,
    last: Instant,
    next_look: Instant,
    look: usize,
    path: String,
    signature: String,
    phase: f64,
    walk_blend: f64,
    angle: f64,
    tilt: f64,
    hwnd: String,
}
impl Default for Pet {
    fn default() -> Self {
        Self {
            motion: Motion::default(),
            active: false,
            screen: Value::Null,
            bounds: [0., 0., 1920., 1080.],
            size: 240.,
            last: Instant::now(),
            next_look: Instant::now() + Duration::from_secs(90),
            look: 0,
            path: String::new(),
            signature: String::new(),
            phase: 0.,
            walk_blend: 0.,
            angle: 0.,
            tilt: 0.,
            hwnd: String::new(),
        }
    }
}
impl Pet {
    fn looks(c: &controller::Controller) -> Vec<String> {
        let mut paths = vec![
            c.assets
                .join("pet/standing.png")
                .to_string_lossy()
                .into_owned(),
            c.assets
                .join("pet/seated.png")
                .to_string_lossy()
                .into_owned(),
        ];
        paths.extend(
            c.store
                .array("petPhotos")
                .iter()
                .filter_map(Value::as_str)
                .filter(|p| std::path::Path::new(p).is_file())
                .map(str::to_owned),
        );
        paths
    }
    pub fn event(&mut self, c: &mut controller::Controller, name: &str, args: &[Value]) {
        match name {
            "petPress" => {
                self.motion.mode = "held";
                self.motion.age = 0.;
                self.motion.velocity = 0.;
            }
            "petMove" => {
                let n = |i: usize| args.get(i).and_then(Value::as_f64).unwrap_or(0.);
                let old = self.motion.x;
                self.bounds = [n(3), n(4), n(3) + n(5), n(4) + n(6)];
                self.screen["name"] = args.get(2).cloned().unwrap_or(Value::Null);
                self.motion.x = n(0).clamp(
                    self.bounds[0],
                    (self.bounds[2] - self.size).max(self.bounds[0]),
                );
                self.motion.y = n(1).clamp(
                    self.bounds[1],
                    (self.bounds[3] - self.size).max(self.bounds[1]),
                );
                self.tilt = ((old - self.motion.x) * 0.16).clamp(-7., 7.);
            }
            "petRelease" => {
                self.motion.mode = if args.first() == Some(&json!(true)) {
                    "fall"
                } else {
                    "idle"
                };
                self.motion.age = 0.;
                self.motion.until = 2.;
                self.motion.velocity = 0.;
                self.motion.horizontal = 0.;
                c.store.data["petPosition"] = json!({"screen":self.screen["name"],"x":((self.motion.x-self.bounds[0])/(self.bounds[2]-self.bounds[0]-self.size).max(1.)).clamp(0.,1.)});
                c.mark();
            }
            "petNextLook" => {
                self.look = (self.look + 1) % Self::looks(c).len();
                self.path = Self::looks(c)[self.look].clone();
            }
            "petToggleWalking" => c.set_option("petWalking", json!(!c.store.flag("petWalking"))),
            "petSettings" => c.effects.push(controller::Effect::Section(8)),
            "petHide" => c.set_option("petEnabled", json!(false)),
            "resetPet" => {
                c.store.data["petPosition"] = json!({});
                c.set_option("petEnabled", json!(true));
                self.active = false;
            }
            _ => {}
        }
    }
    pub fn poll(&mut self, c: &controller::Controller) {
        let dt = self.last.elapsed().as_secs_f64();
        self.last = Instant::now();
        if !c.desktop || !c.store.flag("petEnabled") || c.paused {
            if self.active {
                native::runtime_op(&json!({"op":"pet","visible":false}));
                self.active = false;
            }
            return;
        }
        let screens = native::runtime_op(&json!({"op":"screens"}));
        let selected = screens
            .as_array()
            .and_then(|s| {
                s.iter()
                    .find(|s| s["name"] == c.store.data["screen"])
                    .or_else(|| s.first())
            })
            .cloned()
            .unwrap_or(Value::Null);
        if !self.active {
            self.screen = selected;
            self.bounds = [
                self.screen["x"].as_f64().unwrap_or(0.),
                self.screen["y"].as_f64().unwrap_or(0.),
                self.screen["x"].as_f64().unwrap_or(0.)
                    + self.screen["width"].as_f64().unwrap_or(1920.),
                self.screen["y"].as_f64().unwrap_or(0.)
                    + self.screen["height"].as_f64().unwrap_or(1080.),
            ];
            self.size = c.store.number("petSize").clamp(120., 400.);
            let position = if c.store.data["petPosition"]["screen"] == self.screen["name"] {
                c.store.data["petPosition"]["x"].as_f64().unwrap_or(0.7)
            } else {
                0.7
            };
            self.motion.x = self.bounds[0]
                + position.clamp(0., 1.) * (self.bounds[2] - self.bounds[0] - self.size).max(0.);
            self.motion.y = self.bounds[3] - self.size;
            self.active = true;
        }
        self.size = c.store.number("petSize").clamp(120., 400.);
        let walking = c.store.flag("petWalking") && c.store.flag("motion");
        self.motion.step(
            dt,
            self.bounds,
            self.size,
            c.store.number("petSpeed"),
            walking,
        );
        let paths = Self::looks(c);
        let appearance = c.store.string("petPhoto");
        let signature = format!("{appearance}:{paths:?}");
        if signature != self.signature {
            self.signature = signature;
            self.look = if appearance == "tee" {
                1
            } else {
                appearance
                    .strip_prefix("custom:")
                    .and_then(|s| s.parse::<usize>().ok())
                    .map(|i| i + 2)
                    .filter(|i| *i < paths.len())
                    .unwrap_or(0)
            };
            self.path = paths[self.look].clone();
        }
        if appearance == "auto"
            && Instant::now() >= self.next_look
            && !matches!(self.motion.mode, "held" | "fall")
        {
            self.look = (self.look + 1) % paths.len();
            self.path = paths[self.look].clone();
            self.next_look = Instant::now() + Duration::from_secs(90);
        }
        self.phase += dt.clamp(0., 0.1);
        self.walk_blend = follow(
            self.walk_blend,
            if self.motion.mode == "walk" { 1. } else { 0. },
            dt,
            10.,
        );
        self.angle = follow(
            self.angle,
            if self.motion.mode == "held" {
                self.tilt
            } else {
                0.
            },
            dt,
            12.,
        );
        self.tilt = follow(self.tilt, 0., dt, 8.);
        let sway = if c.store.flag("motion") {
            (self.phase * 9.).sin() * 1.1 * self.walk_blend
        } else {
            0.
        };
        let bob = if c.store.flag("motion") {
            (1. - (self.phase * 18.).cos()) * 0.5 * self.walk_blend
        } else {
            0.
        };
        let landing = if self.motion.landing > 0. && c.store.flag("motion") {
            ((0.4 - self.motion.landing) * std::f64::consts::PI / 0.4).sin() * 2.
        } else {
            0.
        };
        let handle=native::runtime_op(&json!({"op":"pet","visible":true,"size":self.size,"path":self.path,"x":self.motion.x,"y":self.motion.y,"fractionX":self.motion.x-self.motion.x.round(),"offsetY":-bob+landing+self.motion.y-self.motion.y.round(),"direction":self.motion.direction,"angle":self.angle+sway,"walking":walking})).as_str().unwrap_or("").to_owned();
        #[cfg(windows)]
        if handle != self.hwnd {
            if let Ok(id) = handle.parse::<usize>() {
                crate::platform::desktop::attach_auxiliary(windows::Win32::Foundation::HWND(
                    id as *mut _,
                ));
            }
        }
        self.hwnd = handle;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn suspend_and_fall_stay_on_screen() {
        let mut m = Motion::default();
        m.mode = "fall";
        m.y = 10.;
        for _ in 0..200 {
            m.step(30., [0., 0., 1920., 1080.], 240., 55., false);
        }
        assert_eq!(m.y, 840.);
        assert!(m.x >= 0. && m.x <= 1680.);
        assert_ne!(m.mode, "fall");
    }
    #[test]
    fn held_motion_stays_under_pointer() {
        let mut m = Motion::default();
        m.mode = "held";
        m.x = 210.;
        m.y = 300.;
        m.step(10., [0., 0., 1920., 1080.], 240., 55., true);
        assert_eq!((m.x, m.y), (210., 300.));
    }
}
