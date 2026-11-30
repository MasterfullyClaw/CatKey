//! Original, hand-authored pixel cursor characters. No external art or assets.
//! Styles 4–8 come from Phosphor (MIT, by the same author); 9–13 are Cat Key's cats.
//! `ani` turns a style's poses into Windows animated cursors (.ani), so the system
//! animates them itself and nothing has to run while the pointer idles.
//! Every frame retains the same visible pointer tip. Art time never moves input.
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, OnceLock},
};

pub const MAX_STYLE: u32 = 13;
const SIDE: usize = 48;
const SOURCE_CACHE_LIMIT: usize = 200; // Ten characters × five phases × four frames.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    #[default]
    Idle,
    Left,
    Release,
    Right,
    RightRelease,
}
impl Phase {
    pub fn from_action(action: u32) -> Self {
        match action {
            1 => Self::Left,
            2 => Self::Release,
            3 => Self::Right,
            4 => Self::RightRelease,
            _ => Self::Idle,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Left => "left-down",
            Self::Release => "left-release",
            Self::Right => "right-down",
            Self::RightRelease => "right-release",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub phase: Phase,
    pub index: u8,
}
impl Frame {
    pub fn at(phase: Phase, seconds: f64) -> Self {
        let seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        let rate = if phase == Phase::Idle { 6.0 } else { 12.0 };
        let tick = (seconds * rate).floor() as u64;
        if matches!(phase, Phase::Release | Phase::RightRelease) && tick >= 4 {
            return Self::default();
        }
        let index = match phase {
            Phase::Idle | Phase::Right => (tick % 4) as u8,
            Phase::Left => tick.min(3) as u8,
            _ => tick as u8,
        };
        Self { phase, index }
    }
    pub fn id(self) -> u8 {
        self.phase as u8 * 4 + self.index
    }
}

/// Only sampled current button states are used; no unreliable "pressed since"
/// bit, hooks, input injection, keyboard sampling or event logging.
#[derive(Default)]
pub struct Animation {
    buttons: [bool; 2],
    phase: Phase,
    started: f64,
    previous_time: Option<f64>,
}
impl Animation {
    pub fn sample(&mut self, seconds: f64, buttons: [bool; 2], enabled: bool) -> Frame {
        let seconds = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        let restart = self
            .previous_time
            .is_none_or(|old| seconds < old || seconds - old > 1.0);
        self.previous_time = Some(seconds);
        if !enabled {
            self.buttons = buttons;
            self.phase = Phase::Idle;
            self.started = seconds;
            return Frame::default();
        }
        let next = if restart {
            Some(if buttons[1] {
                Phase::Right
            } else if buttons[0] {
                Phase::Left
            } else {
                Phase::Idle
            })
        } else if buttons[1] && !self.buttons[1] {
            Some(Phase::Right)
        } else if buttons[0] && !self.buttons[0] {
            Some(Phase::Left)
        } else if !buttons[0] && self.buttons[0] {
            Some(if buttons[1] {
                Phase::Right
            } else {
                Phase::Release
            })
        } else if !buttons[1] && self.buttons[1] {
            Some(if buttons[0] {
                Phase::Left
            } else {
                Phase::RightRelease
            })
        } else {
            None
        };
        self.buttons = buttons;
        if let Some(next) = next {
            self.phase = next;
            self.started = seconds;
        }
        let frame = Frame::at(self.phase, seconds - self.started);
        if frame.phase == Phase::Idle && self.phase != Phase::Idle {
            self.phase = Phase::Idle;
            self.started = seconds;
        }
        frame
    }
}

pub struct Art {
    pub rgba: Vec<u8>,
    pub side: usize,
    pub hotspot: [u32; 2],
}
type SourceCache = VecDeque<((u32, Frame), Arc<Art>)>;
static SOURCE_CACHE: OnceLock<Mutex<SourceCache>> = OnceLock::new();

/// Cache unscaled source art separately from graphics-device resources.
pub fn frame(style: u32, animation: Frame) -> Arc<Art> {
    let style = style.clamp(4, MAX_STYLE);
    let animation = Frame {
        index: animation.index.min(3),
        ..animation
    };
    let key = (style, animation);
    let mut cache = SOURCE_CACHE
        .get_or_init(|| Mutex::new(VecDeque::new()))
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    if let Some(index) = cache.iter().position(|entry| entry.0 == key) {
        let entry = cache.remove(index).unwrap();
        let result = Arc::clone(&entry.1);
        cache.push_back(entry);
        return result;
    }
    let result = Arc::new(draw(style, animation));
    cache.push_back((key, Arc::clone(&result)));
    while cache.len() > SOURCE_CACHE_LIMIT {
        cache.pop_front();
    }
    result
}

struct Canvas {
    pixels: Vec<[u8; 4]>,
}
impl Canvas {
    fn new() -> Self {
        Self {
            pixels: vec![[0; 4]; SIDE * SIDE],
        }
    }
    fn point(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if (0..SIDE as i32).contains(&x) && (0..SIDE as i32).contains(&y) {
            self.pixels[y as usize * SIDE + x as usize] = [c[0], c[1], c[2], 255];
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.point(xx, yy, c);
            }
        }
    }
    fn ellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32, c: [u8; 3]) {
        for yy in y - ry..=y + ry {
            for xx in x - rx..=x + rx {
                if (xx - x).pow(2) * ry.pow(2) + (yy - y).pow(2) * rx.pow(2)
                    <= rx.pow(2) * ry.pow(2)
                {
                    self.point(xx, yy, c);
                }
            }
        }
    }
    fn line(&mut self, a: [i32; 2], b: [i32; 2], radius: i32, c: [u8; 3]) {
        let steps = (b[0] - a[0]).abs().max((b[1] - a[1]).abs()).max(1);
        for i in 0..=steps {
            self.ellipse(
                a[0] + (b[0] - a[0]) * i / steps,
                a[1] + (b[1] - a[1]) * i / steps,
                radius,
                radius,
                c,
            );
        }
    }
    fn polygon(&mut self, points: &[[i32; 2]], c: [u8; 3]) {
        for y in 0..SIDE as i32 {
            for x in 0..SIDE as i32 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let mut inside = false;
                let mut a = points[points.len() - 1];
                for &b in points {
                    if (a[1] as f32 > py) != (b[1] as f32 > py)
                        && px
                            < (b[0] - a[0]) as f32 * (py - a[1] as f32) / (b[1] - a[1]) as f32
                                + a[0] as f32
                    {
                        inside = !inside;
                    }
                    a = b;
                }
                if inside {
                    self.point(x, y, c);
                }
            }
        }
    }
    fn outline(&mut self) {
        let before = self.pixels.clone();
        for y in 0..SIDE as i32 {
            for x in 0..SIDE as i32 {
                if before[y as usize * SIDE + x as usize][3] != 0 {
                    continue;
                }
                let neighbor = (-1..=1).any(|dy| {
                    (-1..=1).any(|dx| {
                        let (xx, yy) = (x + dx, y + dy);
                        (0..SIDE as i32).contains(&xx)
                            && (0..SIDE as i32).contains(&yy)
                            && before[yy as usize * SIDE + xx as usize][3] != 0
                    })
                });
                if neighbor {
                    self.point(x, y, [14, 18, 28]);
                }
            }
        }
    }
}

fn draw(style: u32, animation: Frame) -> Art {
    let mut c = Canvas::new();
    let f = animation.index as i32;
    let phase = animation.phase;
    let bob = if phase == Phase::Idle {
        [0, 1, 0, -1][f as usize]
    } else {
        0
    };
    match style {
        4 => {
            // A mischievous little mouth, with a deliberately obvious lick.
            c.ellipse(25, 21 + bob, 11, 8, [220, 66, 112]);
            c.ellipse(25, 22 + bob, 8, 5, [58, 20, 49]);
            c.rect(19, 17 + bob, 12, 3, [255, 241, 215]);
            c.rect(17, 17 + bob, 3, 2, [255, 146, 169]);
            let length = if phase == Phase::Left {
                4 + f * 4
            } else if phase == Phase::Right {
                [7, 10, 7, 4][f as usize]
            } else {
                3
            };
            let bend = if phase == Phase::Right { -f * 2 } else { f };
            c.line([26, 25 + bob], [29 + length, 27 + bend], 2, [255, 126, 165]);
            c.line([26, 25 + bob], [29 + length, 27 + bend], 0, [218, 64, 116]);
            if matches!(phase, Phase::Release | Phase::RightRelease) {
                c.ellipse(38 - f, 31 + f * 4, 2, 3, [139, 231, 255]);
                c.point(37 - f, 30 + f * 4, [244, 255, 255]);
            }
        }
        5 => {
            // Coiled snake, scales, fangs and a small falling venom droplet.
            let squeeze = if phase == Phase::Left { f } else { 0 };
            c.ellipse(25, 34, 13 - squeeze, 5, [37, 130, 80]);
            c.ellipse(25, 32, 9 - squeeze, 3, [110, 223, 108]);
            c.line([17 + squeeze, 32], [20, 24], 3, [72, 186, 91]);
            c.line(
                [20, 24],
                [29, 20 - f * (phase == Phase::Left) as i32],
                3,
                [91, 210, 99],
            );
            c.ellipse(
                32,
                18 + bob - f * (phase == Phase::Left) as i32,
                7,
                5,
                [123, 231, 104],
            );
            c.rect(31, 15 + bob, 2, 2, [18, 48, 45]);
            c.point(31, 15 + bob, [244, 255, 211]);
            c.rect(36, 21 + bob, 1, 3, [255, 243, 191]);
            if phase == Phase::Right {
                c.line([38, 19], [42 + f, 18], 0, [251, 88, 125]);
                c.line([42 + f, 18], [43 + f, 16], 0, [251, 88, 125]);
                c.line([42 + f, 18], [43 + f, 20], 0, [251, 88, 125]);
            }
            for x in [17, 22, 27, 32] {
                c.rect(x, 33, 2, 1, [196, 251, 121]);
            }
            if matches!(phase, Phase::Release | Phase::RightRelease) {
                c.ellipse(39, 27 + f * 4, 2, 3, [205, 255, 87]);
            }
        }
        6 => {
            // Ember dragon. No borrowed character silhouette or insignia.
            let wing = if phase == Phase::Right {
                [0, 5, 9, 4][f as usize]
            } else {
                bob * 2
            };
            c.polygon(
                &[[24, 23], [13, 10 - wing], [12, 27], [18, 24], [19, 30]],
                [195, 70, 64],
            );
            c.polygon(&[[23, 24], [16, 17 - wing / 2], [16, 25]], [255, 143, 80]);
            c.line([19, 34], [12, 39], 2, [194, 75, 58]);
            c.polygon(&[[10, 37], [8, 42], [14, 40]], [255, 177, 73]);
            c.ellipse(26, 29 + bob, 7, 9, [209, 92, 60]);
            c.ellipse(28, 30 + bob, 3, 6, [255, 192, 105]);
            c.line([27, 23], [29, 17], 4, [223, 103, 60]);
            c.ellipse(33, 17, 7, 4, [238, 128, 69]);
            c.polygon(&[[26, 14], [26, 8], [31, 13]], [254, 224, 153]);
            c.rect(32, 14, 2, 2, [33, 43, 49]);
            c.point(32, 14, [241, 255, 226]);
            c.rect(21, 37, 5, 2, [245, 180, 85]);
            c.rect(29, 37, 5, 2, [245, 180, 85]);
            if phase == Phase::Left {
                let end = 39 + f * 2;
                c.polygon(
                    &[[38, 17], [end, 12 - f], [46, 17], [end, 22 + f]],
                    [255, 86, 38],
                );
                c.polygon(&[[38, 17], [45, 15], [43, 19]], [255, 219, 73]);
                c.rect(39, 16, 3, 2, [255, 252, 198]);
            }
            if matches!(phase, Phase::Release | Phase::RightRelease) {
                c.rect(39 + f, 16 - f * 2, 2, 2, [255, 194, 73]);
                c.point(42 - f, 22 + f, [255, 115, 51]);
            }
        }
        7 => {
            // A carved chess knight stepping and landing on its tiny base.
            let lift = match phase {
                Phase::Left => [0, -2, -5, -3][f as usize],
                Phase::Release => [-3, 0, 1, 0][f as usize],
                Phase::Right => [0, -1, -2, -1][f as usize],
                _ => bob,
            };
            let shift = if phase == Phase::Right {
                [0, 2, 3, 1][f as usize]
            } else {
                0
            };
            c.rect(14, 39, 25, 3, [86, 62, 96]);
            c.rect(17, 37, 19, 2, [172, 132, 159]);
            c.polygon(
                &[
                    [18 + shift, 35 + lift],
                    [22 + shift, 25 + lift],
                    [17 + shift, 22 + lift],
                    [15 + shift, 16 + lift],
                    [21 + shift, 12 + lift],
                    [23 + shift, 7 + lift],
                    [27 + shift, 13 + lift],
                    [34 + shift, 17 + lift],
                    [35 + shift, 26 + lift],
                    [32 + shift, 35 + lift],
                ],
                [239, 222, 185],
            );
            c.polygon(
                &[
                    [24 + shift, 14 + lift],
                    [31 + shift, 18 + lift],
                    [31 + shift, 29 + lift],
                    [27 + shift, 35 + lift],
                    [34 + shift, 35 + lift],
                    [37 + shift, 25 + lift],
                    [34 + shift, 15 + lift],
                ],
                [171, 140, 125],
            );
            c.rect(18 + shift, 19 + lift, 4, 2, [255, 244, 214]);
            c.rect(25 + shift, 17 + lift, 2, 2, [42, 38, 55]);
            c.rect(17 + shift, 35 + lift, 19, 3, [245, 227, 189]);
            if matches!(phase, Phase::Release | Phase::RightRelease) {
                c.rect(10 - f, 39 + f, 3, 1, [249, 211, 133]);
                c.rect(40 + f, 39 + f, 3, 1, [249, 211, 133]);
            }
        }
        9 => {
            // A cat's paw: toe beans squish on a click, claws on a right-click.
            let press = match phase {
                Phase::Left => [1, 2, 3, 3][f as usize],
                Phase::Release => [2, 1, 0, 0][f as usize],
                _ => 0,
            };
            let fur = [255, 238, 222];
            c.ellipse(29, 31 + bob + press, 12, 11 - press / 2, fur);
            c.ellipse(29, 34 + bob + press, 6, 5 - press / 3, [255, 150, 182]);
            for (i, (x, y)) in [(19, 22), (25, 18), (33, 18), (39, 22)].into_iter().enumerate() {
                c.ellipse(x, y + bob + press, 4, 4, fur);
                c.ellipse(x, y + bob + press + 1, 2, 2 - (press > 1) as i32, [255, 150, 182]);
                if phase == Phase::Right && f > 0 {
                    let len = [0, 3, 5, 4][f as usize];
                    c.line([x, y - 4 + bob], [x + (i as i32 - 1) / 2, y - 4 - len + bob], 0, [250, 250, 255]);
                }
            }
            if matches!(phase, Phase::Release | Phase::RightRelease) {
                c.ellipse(44, 13 - f * 2, 2, 2, [255, 120, 170]);
                c.ellipse(47, 13 - f * 2, 2, 2, [255, 120, 170]);
                c.polygon(&[[42, 14 - f * 2], [49, 14 - f * 2], [45, 18 - f * 2]], [255, 120, 170]);
            }
        }
        10 => {
            // A striped tail that sways, puffs up on a click and curls on a right-click.
            let sway = if phase == Phase::Idle { [0, 2, 0, -2][f as usize] } else { 0 };
            let puff = match phase {
                Phase::Left => [1, 2, 3, 3][f as usize],
                Phase::Release => [3, 2, 1, 0][f as usize],
                _ => 0,
            };
            let curl = if phase == Phase::Right { f * 2 } else if phase == Phase::RightRelease { 6 - f * 2 } else { 0 };
            let pts = [[22, 44], [27, 38], [30, 31], [31 + sway, 24], [29 + sway + curl / 2, 18], [24 + sway + curl, 15 + curl / 2]];
            for w in pts.windows(2) {
                c.line(w[0], w[1], 3 + puff / 2, [255, 170, 92]);
            }
            for p in &pts[1..5] {
                c.rect(p[0] - 2 - puff / 2, p[1], 5 + puff, 2, [190, 98, 34]);
            }
            c.ellipse(pts[5][0], pts[5][1], 3 + puff / 2, 3 + puff / 2, [255, 246, 236]);
        }
        11 => {
            // A ball of yarn that rolls, squishes on a click and lets a strand go.
            let roll = f % 4;
            let squish = if phase == Phase::Left { [1, 2, 3, 3][f as usize] } else { 0 };
            c.ellipse(30, 31 + bob + squish, 12 + squish, 12 - squish, [126, 170, 255]);
            for k in 0..3 {
                let o = (k * 7 + roll * 2) % 18 - 9;
                c.line([20, 31 + o + bob], [40, 27 + o + bob], 0, [70, 110, 214]);
            }
            c.line([24, 21 + bob], [36, 41 + bob], 0, [70, 110, 214]);
            if matches!(phase, Phase::Release | Phase::Right | Phase::RightRelease) {
                let len = 4 + f * 3;
                c.line([40, 36], [40 + len / 2, 40 + len / 3], 1, [126, 170, 255]);
                c.line([40 + len / 2, 40 + len / 3], [46, 44], 0, [126, 170, 255]);
            }
        }
        12 => {
            // A fish that flaps its tail and jumps (with bubbles) when you click.
            let jump = match phase {
                Phase::Left => [0, 2, 4, 5][f as usize],
                Phase::Release => [4, 2, 1, 0][f as usize],
                _ => 0,
            };
            let flap = if f % 2 == 0 { 3 } else { -3 };
            let y = 30 + bob - jump;
            c.ellipse(29, y, 11, 7, [111, 205, 232]);
            c.ellipse(29, y + 2, 9, 3, [210, 245, 255]);
            c.polygon(&[[18, y], [10, y - 6 + flap], [10, y + 6 + flap]], [72, 160, 210]);
            c.polygon(&[[27, y - 6], [33, y - 11], [35, y - 6]], [72, 160, 210]);
            c.ellipse(35, y - 2, 2, 2, [255, 255, 255]);
            c.point(35, y - 2, [20, 30, 50]);
            if matches!(phase, Phase::Right | Phase::RightRelease | Phase::Release) {
                c.ellipse(42, y - 6 - f * 2, 2, 2, [190, 235, 255]);
                c.ellipse(45, y - 12 - f * 2, 1, 1, [190, 235, 255]);
            }
        }
        13 => {
            // A cat's face: it blinks, says "mew" on a click and bleps on a right-click.
            let fur = [255, 196, 140];
            c.polygon(&[[17, 22 + bob], [18, 10 + bob], [26, 18 + bob]], fur);
            c.polygon(&[[34, 18 + bob], [42, 10 + bob], [43, 22 + bob]], fur);
            c.polygon(&[[19, 19 + bob], [19, 13 + bob], [23, 18 + bob]], [255, 150, 182]);
            c.polygon(&[[37, 18 + bob], [41, 13 + bob], [41, 19 + bob]], [255, 150, 182]);
            c.ellipse(30, 28 + bob, 14, 12, fur);
            c.ellipse(30, 33 + bob, 7, 4, [255, 240, 226]);
            let blink = phase == Phase::Idle && f == 3;
            let happy = matches!(phase, Phase::Left | Phase::Release);
            for x in [24, 36] {
                if blink {
                    c.rect(x - 2, 26 + bob, 5, 1, [40, 26, 40]);
                } else if happy {
                    c.line([x - 2, 27 + bob], [x, 25 + bob], 0, [40, 26, 40]);
                    c.line([x, 25 + bob], [x + 2, 27 + bob], 0, [40, 26, 40]);
                } else {
                    c.ellipse(x, 26 + bob, 2, 3, [40, 26, 40]);
                    c.point(x + 1, 25 + bob, [255, 255, 255]);
                }
            }
            c.rect(29, 30 + bob, 3, 2, [255, 120, 160]);
            if happy {
                let open = [1, 2, 3, 2][f as usize];
                c.ellipse(30, 34 + bob, 3, open, [150, 40, 70]);
                if phase == Phase::Release {
                    // A little heart floats up.
                    c.ellipse(42, 13 - f * 2, 2, 2, [255, 110, 160]);
                    c.ellipse(45, 13 - f * 2, 2, 2, [255, 110, 160]);
                    c.polygon(&[[40, 14 - f * 2], [47, 14 - f * 2], [43, 18 - f * 2]], [255, 110, 160]);
                } else if f >= 1 {
                    c.rect(43, 30 - f, 4, 1, [255, 255, 255]);
                    c.rect(43, 34 - f, 3, 1, [255, 255, 255]);
                }
            } else if matches!(phase, Phase::Right | Phase::RightRelease) {
                c.ellipse(32, 35 + bob + f.min(2), 2, 2 + f.min(2), [255, 120, 160]);
            }
            let tw = if phase == Phase::Right { f % 2 } else { 0 };
            for (y, d) in [(31, -1), (33, 1)] {
                c.line([18, y + bob + tw], [9, y + d * 2 + bob], 0, [120, 80, 60]);
                c.line([42, y + bob + tw], [51, y + d * 2 + bob], 0, [120, 80, 60]);
            }
        }
        _ => {
            // Original bat-themed hero with blue cape, no franchise emblem.
            let spread = match phase {
                Phase::Left => [1, 4, 8, 10][f as usize],
                Phase::Right => [10, 4, 0, 5][f as usize],
                Phase::Release | Phase::RightRelease => [8, 5, 2, 0][f as usize],
                _ => [0, 2, 0, -1][f as usize],
            };
            c.polygon(
                &[
                    [24, 20],
                    [13 - spread / 2, 21 - spread],
                    [10 - spread / 2, 34],
                    [16, 31],
                    [18, 38],
                    [23, 32],
                    [28, 39],
                    [32, 32],
                    [39 + spread / 2, 35],
                    [37 + spread / 2, 21 - spread],
                    [29, 20],
                ],
                [65, 66, 139],
            );
            c.polygon(
                &[
                    [23, 22],
                    [15, 25],
                    [19, 32],
                    [23, 29],
                    [28, 34],
                    [33, 27],
                    [29, 22],
                ],
                [107, 99, 186],
            );
            c.ellipse(26, 27 + bob, 5, 8, [55, 61, 96]);
            c.rect(22, 34 + bob, 3, 6, [39, 46, 74]);
            c.rect(28, 34 + bob, 3, 6, [39, 46, 74]);
            c.ellipse(26, 17 + bob, 6, 6, [57, 67, 110]);
            c.polygon(
                &[[20, 15 + bob], [20, 6 + bob], [25, 12 + bob]],
                [70, 80, 125],
            );
            c.polygon(
                &[[27, 12 + bob], [32, 6 + bob], [32, 15 + bob]],
                [70, 80, 125],
            );
            c.rect(22, 16 + bob, 3, 1, [169, 248, 255]);
            c.rect(28, 16 + bob, 3, 1, [169, 248, 255]);
            c.rect(24, 20 + bob, 4, 2, [217, 164, 147]);
            c.polygon(
                &[
                    [26, 25 + bob],
                    [29, 28 + bob],
                    [26, 30 + bob],
                    [23, 28 + bob],
                ],
                [173, 221, 250],
            );
        }
    }
    c.outline();
    // The small high-contrast point stays visible and fixed through every pose.
    c.polygon(
        &[
            [2, 2],
            [2, 17],
            [6, 13],
            [9, 19],
            [12, 17],
            [9, 11],
            [15, 11],
        ],
        [12, 19, 30],
    );
    c.polygon(
        &[[3, 3], [3, 14], [6, 10], [10, 16], [8, 10], [12, 10]],
        [240, 251, 238],
    );
    c.point(2, 2, [240, 251, 238]);
    Art {
        rgba: c.pixels.into_iter().flatten().collect(),
        side: SIDE,
        hotspot: [2, 2],
    }
}


/// A Windows cursor (.cur) holding one frame at `size` pixels (nearest-neighbour scaled
/// from the 48-pixel art, so the pixels stay crisp).
fn cur_file(art: &Art, size: usize) -> Vec<u8> {
    let scale = |v: usize| v * SIDE / size;
    let mut px = Vec::with_capacity(size * size * 4);
    for y in (0..size).rev() {
        // Bottom-up rows, BGRA.
        for x in 0..size {
            let i = (scale(y) * SIDE + scale(x)) * 4;
            let p = &art.rgba[i..i + 4];
            px.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
    }
    let mask_row = size.div_ceil(32) * 4;
    let mask = vec![0u8; mask_row * size];
    let img_len = 40 + px.len() + mask.len();
    let mut out = Vec::with_capacity(22 + img_len);
    out.extend_from_slice(&[0, 0, 2, 0, 1, 0]); // reserved, type 2 = cursor, one image
    let side_byte = if size >= 256 { 0 } else { size as u8 };
    out.extend_from_slice(&[side_byte, side_byte, 0, 0]);
    let hot = |v: u32| ((v as usize * size) / SIDE) as u16;
    out.extend_from_slice(&hot(art.hotspot[0]).to_le_bytes());
    out.extend_from_slice(&hot(art.hotspot[1]).to_le_bytes());
    out.extend_from_slice(&(img_len as u32).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes());
    // BITMAPINFOHEADER: height counts the colour and mask halves.
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&((size * 2) as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    out.extend_from_slice(&px);
    out.extend_from_slice(&mask);
    out
}

fn chunk(out: &mut Vec<u8>, id: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(id);
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
}

/// One pose of a style as a Windows animated cursor (.ani) at `size` pixels: its four
/// frames, each shown for the matching number of jiffies (1/60 s).
pub fn ani(style: u32, phase: Phase, size: usize, jiffies: [u32; 4]) -> Vec<u8> {
    let size = size.clamp(32, 256);
    let mut header = Vec::with_capacity(36);
    for v in [36u32, 4, 4, 0, 0, 0, 0, jiffies[0].max(1), 1] {
        header.extend_from_slice(&v.to_le_bytes());
    }
    let mut rate = Vec::new();
    for j in jiffies {
        rate.extend_from_slice(&j.max(1).to_le_bytes());
    }
    let mut frames = b"fram".to_vec();
    for index in 0..4u8 {
        chunk(&mut frames, b"icon", &cur_file(&frame(style, Frame { phase, index }), size));
    }
    let mut body = b"ACON".to_vec();
    chunk(&mut body, b"anih", &header);
    chunk(&mut body, b"rate", &rate);
    chunk(&mut body, b"LIST", &frames);
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// The cursor styles, for the settings: (style number, name).
pub const STYLES: [(u32, &str); 10] = [
    (9, "Cat paw"),
    (13, "Cat face"),
    (10, "Cat tail"),
    (11, "Ball of yarn"),
    (12, "Fish"),
    (4, "Cheeky mouth"),
    (5, "Snake"),
    (6, "Ember dragon"),
    (7, "Chess knight"),
    (8, "Night hero"),
];

/// One idle frame as RGBA (48 × 48), for previews.
pub fn preview(style: u32) -> Vec<u8> {
    frame(style, Frame::default()).rgba.clone()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sampled_edges_trigger_distinct_bounded_phases_and_release_finishes() {
        let mut a = Animation::default();
        assert_eq!(a.sample(0.0, [false, false], true).phase, Phase::Idle);
        assert_eq!(
            a.sample(0.1, [true, false], true),
            Frame {
                phase: Phase::Left,
                index: 0
            }
        );
        assert_eq!(
            a.sample(0.4, [true, false], true),
            Frame {
                phase: Phase::Left,
                index: 3
            }
        );
        assert_eq!(a.sample(0.5, [false, false], true).phase, Phase::Release);
        assert_eq!(a.sample(0.9, [false, false], true).phase, Phase::Idle);
        assert_eq!(a.sample(1.0, [false, true], true).phase, Phase::Right);
        assert_eq!(
            a.sample(1.1, [false, false], true).phase,
            Phase::RightRelease
        );
        assert_eq!(a.sample(1.2, [true, false], false), Frame::default());
        assert_eq!(a.sample(f64::NAN, [false, false], true).index, 0);
    }
    #[test]
    fn authored_frames_preserve_tip_and_distinguish_press_release_right() {
        for style in 4..=MAX_STYLE {
            let mut samples = Vec::new();
            for phase in [
                Phase::Idle,
                Phase::Left,
                Phase::Release,
                Phase::Right,
                Phase::RightRelease,
            ] {
                for index in 0..4 {
                    let art = frame(style, Frame { phase, index });
                    assert_eq!(art.hotspot, [2, 2]);
                    assert_eq!(art.rgba.len(), SIDE * SIDE * 4);
                    let tip = (2 * SIDE + 2) * 4;
                    assert_eq!(art.rgba[tip + 3], 255);
                    assert!(art.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
                    if index == 2 {
                        samples.push(art.rgba.clone());
                    }
                }
            }
            assert_ne!(samples[0], samples[1], "style {style} press");
            assert_ne!(samples[1], samples[2], "style {style} release");
            assert_ne!(samples[1], samples[3], "style {style} right click");
        }
    }
    #[test]
    fn ani_files_are_well_formed() {
        let a = ani(9, Phase::Idle, 48, [10; 4]);
        assert_eq!(&a[0..4], b"RIFF");
        assert_eq!(&a[8..12], b"ACON");
        assert_eq!(u32::from_le_bytes([a[4], a[5], a[6], a[7]]) as usize, a.len() - 8);
        assert!(a.windows(4).filter(|w| w == b"icon").count() == 4);
        let big = ani(13, Phase::Left, 96, [5, 5, 5, 3600]);
        assert!(big.len() > a.len());
    }
    #[test]
    fn art_cache_reuses_identical_frames_and_all_keys_are_bounded() {
        let a = frame(5, Frame::at(Phase::Right, 0.18));
        let b = frame(5, Frame::at(Phase::Right, 0.18));
        assert!(Arc::ptr_eq(&a, &b));
        for phase in [
            Phase::Idle,
            Phase::Left,
            Phase::Release,
            Phase::Right,
            Phase::RightRelease,
        ] {
            for time in [0.0, 0.1, 0.2, 1.0, 1000.0, f64::INFINITY] {
                assert!(Frame::at(phase, time).id() < 20);
            }
        }
    }

    #[test]
    fn high_refresh_polling_uses_only_the_bounded_animation_frame_keys() {
        let mut animation = Animation::default();
        let mut observed = Vec::new();
        for poll in 0..1440 {
            let now = poll as f64 / 144.0;
            // Repeat press/release/right/release cycles using actual elapsed time.
            let cycle = now % 2.0;
            let buttons = [(0.5..0.9).contains(&cycle), (1.2..1.6).contains(&cycle)];
            let value = animation.sample(now, buttons, true);
            if !observed.contains(&value) {
                observed.push(value);
            }
        }
        assert!(observed.len() <= 20);
        assert!(observed.iter().any(|f| f.phase == Phase::Left));
        assert!(observed.iter().any(|f| f.phase == Phase::Release));
        assert!(observed.iter().any(|f| f.phase == Phase::Right));
        assert!(observed.iter().any(|f| f.phase == Phase::RightRelease));
        for phase in [
            Phase::Idle,
            Phase::Left,
            Phase::Release,
            Phase::Right,
            Phase::RightRelease,
        ] {
            assert_eq!(Frame::at(phase, 0.201), Frame::at(phase, 0.207));
        }
    }
}
