//! The three backgrounds of the guests' screen: the red curtain, confetti and
//! fireworks, ported from the mockups' scripts in
//! `docs/superpowers/specs/2026-12-04-backgrounds/` (`FondoTelon.dc.html`,
//! `FondoConfeti.dc.html` and `FondoFuegos.dc.html`). Their numbers, made for
//! a 1280 × 720 screen, are kept as they are.
//!
//! The curtain is still: its fabric is an image made once per screen size,
//! its gold trim a list of shapes. Confetti and fireworks move: they are
//! simulated in screen points with a seeded generator and drawn as shapes over
//! a small ground image stretched across the screen.

use std::f32::consts::{PI, TAU};

use eframe::egui::emath::Rot2;
use eframe::egui::epaint::QuadraticBezierShape;
use eframe::egui::{Color32, ColorImage, Mesh, Pos2, Rect, Shape, Stroke, Vec2, pos2, vec2};
use image::{Rgb, RgbImage};

use crate::event::Background;

// The scripts write 2π as 6.2832 and pick random angles below 6.28. The port
// keeps their numbers, so clippy's suggestion of `TAU` is turned down here.
/// 2π as the scripts write it: the velvet's folds, the ribbons' wave and the
/// sparks' directions.
#[allow(clippy::approx_constant)]
const SCRIPT_TAU: f64 = 6.2832;
/// The scripts' random angles and phases are below this.
#[allow(clippy::approx_constant)]
const SCRIPT_ANGLES: f32 = 6.28;

/// The size of the ground images, stretched over the screen.
const GROUND_SIZE: [usize; 2] = [160, 90];

/// The confetti's colors, `FondoConfetiMas.dc.html`: orange, gold, cream, pink
/// and pale gold, then red, yellow, lilac and sky blue.
const CONFETTI_COLORS: [Color32; 9] = [
    Color32::from_rgb(0xD5, 0x7C, 0x2F),
    Color32::from_rgb(0xC7, 0xA3, 0x4F),
    Color32::from_rgb(0xF3, 0xE9, 0xD2),
    Color32::from_rgb(0xE4, 0x6F, 0x84),
    Color32::from_rgb(0xE8, 0xCD, 0x86),
    Color32::from_rgb(0xEF, 0x5A, 0x5A),
    Color32::from_rgb(0xF4, 0xD0, 0x3F),
    Color32::from_rgb(0xB3, 0x9D, 0xF0),
    Color32::from_rgb(0x8F, 0xD3, 0xF5),
];

/// How many pieces fall on a 1280 × 720 screen, `FondoConfetiMas.dc.html` at
/// its defaults.
const CONFETTI_PIECES: f32 = 210.0;
/// How much faster the falling, swaying, spinning and flipping go than the
/// script's base motion, `FondoConfetiMas.dc.html` at its defaults.
const CONFETTI_SPEED: f32 = 1.4;
/// Pieces each cannon fires per burst, `FondoConfetiMas.dc.html` at its
/// defaults.
const CANNON_PIECES: usize = 90;

/// The fireworks' colors: gold, orange, cream and pink. Some sparks of each
/// burst are white instead.
const FIREWORK_COLORS: [[u8; 3]; 4] = [
    [242, 204, 107],
    [240, 138, 60],
    [255, 241, 210],
    [255, 126, 145],
];
const WHITE_SPARK: [u8; 3] = [255, 250, 235];
const ROCKET_COLOR: [u8; 3] = [255, 226, 170];
const STAR_COLOR: Color32 = Color32::from_rgb(0xFF, 0xF6, 0xE0);

// ---------------------------------------------------------------------------
// Telón rojo
// ---------------------------------------------------------------------------

/// The curtain's measures (the script's `e0`, `eT`, `eB`, `yT`, `top`,
/// `depth`, `swag` and `fold`), shared by the fabric and the trim.
struct CurtainGeometry {
    /// How far a drape reaches in from its side at the top of the screen…
    e0: f32,
    /// …at the tiebacks…
    e_t: f32,
    /// …and at the bottom of the screen.
    e_b: f32,
    /// The height of the tiebacks.
    y_t: f32,
    /// The bottom of the valance's band, where the swags hang from.
    top: f32,
    /// How far the middle of a swag hangs below `top`.
    depth: f32,
    /// The width of a swag: a fifth of the screen.
    swag: f32,
    /// The width of a fold of the back curtain.
    fold: f32,
}

/// The curtain on a `width` × `height` screen, `open` from 0 (closed) to 1
/// (open: the drapes keep a quarter of their width).
fn curtain_geometry(width: f32, height: f32, open: f32) -> CurtainGeometry {
    let keep = 1.0 - 0.75 * open.clamp(0.0, 1.0);
    CurtainGeometry {
        e0: 0.33 * width * keep,
        e_t: 0.165 * width * keep,
        e_b: 0.25 * width * keep,
        y_t: 0.66 * height,
        top: 0.05 * height,
        depth: 0.11 * height,
        swag: width / 5.0,
        fold: width / 28.0,
    }
}

/// The curtain's fabric, `FondoTelon.dc.html`'s `draw()` without the trim,
/// pixel for pixel: the back curtain with its spotlight, the two tied drapes
/// and the valance with its swags. `open` 0 is closed, 1 open. Every pixel
/// is computed in `f64`, as in the script, from the measures shared with the
/// trim, and stored as the canvas stores it.
pub fn curtain_fabric(width: u32, height: u32, open: f32) -> RgbImage {
    let CurtainGeometry {
        e0,
        e_t,
        e_b,
        y_t,
        top,
        depth,
        swag,
        fold,
    } = curtain_geometry(width as f32, height as f32, open);
    let [e0, e_t, e_b, y_t, top, depth, swag, fold] =
        [e0, e_t, e_b, y_t, top, depth, swag, fold].map(f64::from);
    let (w, h) = (f64::from(width), f64::from(height));
    // How far a drape reaches in from its side at the height `y`.
    let edge = |y: f64| {
        if y <= y_t {
            let p = y / y_t;
            e0 + (e_t - e0) * p * p * (3.0 - 2.0 * p)
        } else {
            e_t + (e_b - e_t) * ((y - y_t) / (h - y_t)).powf(0.7)
        }
    };
    let mut image = RgbImage::new(width, height);
    for y in 0..height {
        let yf = f64::from(y);
        let e = edge(yf);
        let drape_light =
            (0.95 - 0.25 * yf / h) * (1.0 - 0.3 * (-((yf - y_t) / (0.05 * h)).powi(2)).exp());
        let back_row =
            (0.75 + 0.25 * smooth(0.1 * h, 0.35 * h, yf)) * (1.0 - 0.4 * smooth(0.78 * h, h, yf));
        let dy = (yf - 0.48 * h) / (0.42 * h);
        for x in 0..width {
            let xf = f64::from(x);
            // How far across its swag the pixel is, and how far the swag sags
            // there: 0 at its ends, 1 in its middle.
            let u = (xf / swag).fract();
            let sag = (std::f64::consts::PI * u).sin();
            let bottom = top + depth * sag.powf(0.8);
            let [red, green, blue] = if yf < top {
                fabric(xf / (0.012 * w), 0.8)
            } else if yf < bottom {
                let across = (yf - top) / (bottom - top);
                let light = (0.98 - 0.35 * across) * (0.65 + 0.35 * sag.sqrt());
                fabric(yf / bottom * 4.5, light)
            } else {
                let dist = xf.min(w - 1.0 - xf);
                if dist < e {
                    let v = dist / e;
                    let light = drape_light
                        * (0.75 + 0.25 * smooth(0.0, 0.12, v))
                        * (1.0 - 0.45 * smooth(0.86, 1.0, v));
                    fabric(v * 7.0 + if xf < w / 2.0 { 0.0 } else { 0.37 }, light)
                } else {
                    let dx = (xf - 0.5 * w) / (0.28 * w);
                    let light = (0.42 + 0.55 * (-(dx * dx + dy * dy)).exp())
                        * back_row
                        * (0.45 + 0.55 * smooth(0.0, 0.03 * w, dist - e));
                    fabric(xf / fold, light)
                }
            };
            let grain = f64::from((x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663)) & 255)
                / 255.0
                - 0.5;
            let pixel = [red + grain * 5.0, green + grain * 3.0, blue + grain * 3.0];
            image.put_pixel(x, y, Rgb(pixel.map(canvas_byte)));
        }
    }
    image
}

/// The velvet's color at `t` across its folds (a fold per unit), times
/// `light`: from shadow through base to light red, with a sheen on the
/// crests. The script's `fabric()`.
fn fabric(t: f64, light: f64) -> [f64; 3] {
    const SHADOW: [f64; 3] = [38.0, 3.0, 8.0];
    const BASE: [f64; 3] = [122.0, 14.0, 30.0];
    const LIGHT: [f64; 3] = [186.0, 38.0, 56.0];
    const SHEEN: [f64; 3] = [226.0, 96.0, 108.0];
    let tt = t + 0.18 * (t * 0.9 + 1.7).sin() + 0.08 * (t * 2.3 + 0.4).sin();
    let s = (0.5 - 0.5 * (SCRIPT_TAU * tt).cos()).powf(1.3);
    let mut color = if s < 0.55 {
        mix(SHADOW, BASE, s / 0.55)
    } else {
        mix(BASE, LIGHT, (s - 0.55) / 0.45)
    };
    if s > 0.9 {
        color = mix(color, SHEEN, (s - 0.9) * 5.0);
    }
    color.map(|c| c * light)
}

/// `a` moved toward `b` by the fraction `f`.
fn mix(a: [f64; 3], b: [f64; 3], f: f64) -> [f64; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * f)
}

/// The script's `smooth()`: 0 up to `a`, 1 from `b`, an S-curve between.
fn smooth(a: f64, b: f64, v: f64) -> f64 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A channel as the canvas's `Uint8ClampedArray` stores it: clamped to
/// 0..=255 and rounded half to even.
fn canvas_byte(value: f64) -> u8 {
    value.clamp(0.0, 255.0).round_ties_even() as u8
}

/// The curtain's gold trim, `FondoTelon.dc.html`'s `trim()`, as shapes in
/// screen points: the band along the top, braid and fringe on the swags, and
/// the rope tiebacks with their tassels. `open` as for the fabric.
pub fn curtain_trim(screen: Rect, open: f32) -> Vec<Shape> {
    const GOLD: Color32 = Color32::from_rgb(0xC7, 0xA3, 0x4F);
    const DEEP: Color32 = Color32::from_rgb(0xA8, 0x87, 0x3A);
    const LIGHT: Color32 = Color32::from_rgb(0xEB, 0xD0, 0x8C);
    // rgba(40, 20, 4, 0.55)
    const SHADOW: Color32 = Color32::from_rgba_unmultiplied_const(40, 20, 4, 140);
    let (w, h) = (screen.width(), screen.height());
    let g = curtain_geometry(w, h, open);
    let s = w / 1280.0;
    let at = |x: f32, y: f32| screen.min + vec2(x, y);
    // The bottom edge of a swag, `u` from 0 to 1 across it. The sine is kept
    // from going below 0, where f32's π would take it at the swag's end.
    let swag_y = |u: f32| g.top + g.depth * (PI * u).sin().max(0.0).powf(0.8);
    let band = |y: f32, height: f32, color: Color32| {
        Shape::rect_filled(Rect::from_min_size(at(0.0, y), vec2(w, height)), 0.0, color)
    };
    let mut shapes = vec![
        band(g.top, 4.0 * s, SHADOW),
        band(g.top - 2.0 * s, 3.0 * s, GOLD),
        band(g.top - 2.0 * s, s, LIGHT),
    ];
    // Five swags: the swag is a fifth of the width.
    for k in 0..5 {
        let left = k as f32 * g.swag;
        // The fringe: a strand every 3 points, in alternating shades.
        for n in 0.. {
            let x = left + (2.0 + 3.0 * n as f32) * s;
            if x >= left + g.swag - 2.0 * s {
                break;
            }
            let y0 = swag_y(x / g.swag - k as f32);
            let len = (10.0 + 3.0 * (x * 0.37).sin()) * s;
            let color = if n % 2 == 1 { GOLD } else { DEEP };
            shapes.push(Shape::line_segment(
                [at(x, y0), at(x + 0.6 * s, y0 + len)],
                Stroke::new(1.4 * s, color),
            ));
        }
        // The braid along the swag's edge.
        let braid: Vec<Pos2> = (0..=40)
            .map(|j| {
                let u = j as f32 / 40.0;
                at((k as f32 + u) * g.swag, swag_y(u))
            })
            .collect();
        let ends = [braid[0], braid[40]];
        for stroke in [
            Stroke::new(6.0 * s, SHADOW),
            Stroke::new(3.5 * s, GOLD),
            Stroke::new(1.2 * s, LIGHT),
        ] {
            shapes.push(Shape::line(braid.clone(), stroke));
            shapes.extend(round_ends(ends, stroke));
        }
    }
    // A rope and a tassel on the left, and the same mirrored on the right.
    for left in [true, false] {
        let from_side = |x: f32| if left { x } else { w - x };
        let rope = [
            at(from_side(-4.0 * s), g.y_t - 10.0 * s),
            at(from_side(g.e_t * 0.55), g.y_t + 16.0 * s),
            at(from_side(g.e_t + 8.0 * s), g.y_t + 2.0 * s),
        ];
        for stroke in [
            Stroke::new(13.0 * s, SHADOW),
            Stroke::new(9.0 * s, GOLD),
            Stroke::new(2.5 * s, LIGHT),
        ] {
            shapes.push(Shape::QuadraticBezier(
                QuadraticBezierShape::from_points_stroke(rope, false, Color32::TRANSPARENT, stroke),
            ));
            shapes.extend(round_ends([rope[0], rope[2]], stroke));
        }
        let (tx, ty) = (from_side(g.e_t + 6.0 * s), g.y_t + 6.0 * s);
        for j in -5..=5 {
            let color = if j % 2 != 0 { GOLD } else { DEEP };
            let j = j as f32;
            shapes.push(Shape::line_segment(
                [
                    at(tx + j * 1.2 * s, ty + 12.0 * s),
                    at(tx + j * 2.6 * s, ty + 64.0 * s),
                ],
                Stroke::new(2.6 * s, color),
            ));
        }
        shapes.push(Shape::ellipse_filled(
            at(tx, ty + 12.0 * s),
            vec2(9.0 * s, 5.0 * s),
            GOLD,
        ));
        shapes.push(Shape::circle_filled(at(tx, ty + 4.0 * s), 7.0 * s, GOLD));
        shapes.push(Shape::circle_filled(
            at(tx - 2.0 * s, ty + 2.0 * s),
            2.5 * s,
            LIGHT,
        ));
    }
    shapes
}

/// Discs over the ends of a thick line: the script's `lineCap = 'round'`,
/// as egui ends its lines square.
fn round_ends(ends: [Pos2; 2], stroke: Stroke) -> [Shape; 2] {
    ends.map(|end| Shape::circle_filled(end, stroke.width / 2.0, stroke.color))
}

// ---------------------------------------------------------------------------
// The grounds
// ---------------------------------------------------------------------------

/// The plain ground under a background, 160 × 90, to be stretched behind
/// everything: the curtain's color (shown until its fabric is ready), the
/// confetti's teal glow or the fireworks' night sky.
pub fn ground(background: Background) -> ColorImage {
    let [w, h] = GROUND_SIZE.map(|n| n as f32);
    // The color at a point of the image, as a canvas gradient gives it.
    let color_at = |x: f32, y: f32| match background {
        Background::RedCurtain => Color32::from_rgb(0x2A, 0x05, 0x09),
        Background::Confetti => {
            let distance = pos2(x, y).distance(pos2(0.5 * w, 0.42 * h));
            let t = (distance - 0.05 * h) / (0.72 * w.max(h) - 0.05 * h);
            Color32::from_rgb(0x1C, 0x5E, 0x5B)
                .lerp_to_gamma(Color32::from_rgb(0x0A, 0x2A, 0x2C), t.clamp(0.0, 1.0))
        }
        Background::Fireworks => {
            let top = Color32::from_rgb(0x05, 0x08, 0x17);
            let middle = Color32::from_rgb(0x0D, 0x14, 0x33);
            let bottom = Color32::from_rgb(0x1A, 0x23, 0x50);
            let t = y / h;
            if t < 0.65 {
                top.lerp_to_gamma(middle, t / 0.65)
            } else {
                middle.lerp_to_gamma(bottom, (t - 0.65) / 0.35)
            }
        }
    };
    // Each pixel takes the color at its center.
    let pixels = (0..GROUND_SIZE[1])
        .flat_map(|y| (0..GROUND_SIZE[0]).map(move |x| (x, y)))
        .map(|(x, y)| color_at(x as f32 + 0.5, y as f32 + 0.5))
        .collect();
    ColorImage::new(GROUND_SIZE, pixels)
}

// ---------------------------------------------------------------------------
// Randomness
// ---------------------------------------------------------------------------

/// splitmix64, in place of the scripts' `Math.random()`: seeded, so the same
/// seed draws the same picture.
struct SplitMix64(u64);

impl SplitMix64 {
    /// A number from 0 up to (not including) 1, like `Math.random()`.
    fn random(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        // The top 24 bits: every value is exact in an f32, and below 1.
        (z >> 40) as f32 / (1u32 << 24) as f32
    }

    /// One of `items`, each as likely.
    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        let i = (self.random() * items.len() as f32) as usize;
        items[i.min(items.len() - 1)]
    }
}

// ---------------------------------------------------------------------------
// Confeti
// ---------------------------------------------------------------------------

/// Confetti, `FondoConfetiMas.dc.html`: pieces fall slowly all the time, and
/// with `festejo` (the "Procesando…" screen) two cannons in the bottom
/// corners fire a burst every few seconds. Simulated in screen points.
pub struct Confetti {
    random: SplitMix64,
    pieces: Vec<Piece>,
    /// Seconds since the start, for the swaying.
    clock: f32,
    /// Seconds until the cannons fire, counted while `festejo` is on.
    next_burst: f32,
}

/// A piece of confetti, the script's `piece()`.
struct Piece {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// Flying from a cannon; it falls like the others once it slows down.
    burst: bool,
    /// Falling speed, in points per second.
    fall: f32,
    sway: f32,
    phase: f32,
    sway_speed: f32,
    angle: f32,
    spin: f32,
    /// How far the piece has turned over: its face shows while the cosine
    /// is positive.
    flip: f32,
    flip_speed: f32,
    size: f32,
    color: Color32,
    form: Form,
}

/// The kinds of confetti: 68 % rectangles, 19 % dots and 13 % ribbons.
#[derive(Clone, Copy)]
enum Form {
    Rectangle,
    Dot,
    Ribbon,
}

/// Where a new piece starts.
#[derive(Clone, Copy, PartialEq)]
enum Start {
    /// Anywhere on the screen: the first pieces.
    Anywhere,
    /// Just above the screen.
    Above,
    LeftCannon,
    RightCannon,
}

/// The first burst comes this long after `festejo` turns on…
const FIRST_BURST: f32 = 0.4;
/// …then one every this many seconds.
const BURST_EVERY: f32 = 3.8;

impl Confetti {
    pub fn new(seed: u64) -> Confetti {
        Confetti {
            random: SplitMix64(seed),
            pieces: Vec::new(),
            clock: 0.0,
            next_burst: FIRST_BURST,
        }
    }

    /// Moves the confetti on by `dt` seconds on a screen of `size` points:
    /// moves the pieces, drops those below the screen, tops up the falling
    /// ones to an amount that follows the screen's area, then fires the
    /// cannons if `festejo` has been on long enough.
    pub fn step(&mut self, dt: f32, size: Vec2, festejo: bool) {
        let (w, h) = (size.x, size.y);
        if w < 2.0 || h < 2.0 {
            return;
        }
        self.clock += dt * CONFETTI_SPEED;
        let clock = self.clock;
        let gravity = 1.1 * h;
        for p in &mut self.pieces {
            if p.burst {
                p.vy += gravity * dt;
                p.vx -= p.vx * 3.0 * dt;
                p.vy -= p.vy * 3.0 * dt;
                p.x += p.vx * dt;
                p.y += p.vy * dt;
                if p.vy > p.fall {
                    p.burst = false;
                }
            } else {
                p.y += p.fall * CONFETTI_SPEED * dt;
                p.x += (p.phase + clock * p.sway_speed).cos() * p.sway * CONFETTI_SPEED * dt;
            }
            p.angle += p.spin * CONFETTI_SPEED * dt;
            p.flip += p.flip_speed * CONFETTI_SPEED * dt;
        }
        self.pieces.retain(|p| p.y < h + 30.0);
        let target = (CONFETTI_PIECES * w * h / 921_600.0).round() as usize;
        let falling = self.pieces.iter().filter(|p| !p.burst).count();
        let start = if self.pieces.is_empty() {
            Start::Anywhere
        } else {
            Start::Above
        };
        for _ in falling..target {
            let piece = self.piece(w, h, start);
            self.pieces.push(piece);
        }
        if festejo {
            self.next_burst -= dt;
            if self.next_burst <= 0.0 {
                self.next_burst = BURST_EVERY;
                for _ in 0..CANNON_PIECES {
                    let left = self.piece(w, h, Start::LeftCannon);
                    let right = self.piece(w, h, Start::RightCannon);
                    self.pieces.extend([left, right]);
                }
            }
        } else {
            self.next_burst = FIRST_BURST;
        }
    }

    /// The pieces as shapes, `origin` being the screen's top left corner.
    pub fn shapes(&self, origin: Pos2) -> Vec<Shape> {
        self.pieces.iter().map(|p| p.shape(origin)).collect()
    }

    /// Pieces falling slowly.
    #[cfg(test)]
    pub fn falling(&self) -> usize {
        self.pieces.iter().filter(|p| !p.burst).count()
    }

    /// Pieces flying from the cannons.
    #[cfg(test)]
    pub fn bursting(&self) -> usize {
        self.pieces.iter().filter(|p| p.burst).count()
    }

    /// A new piece, the script's `piece()`.
    fn piece(&mut self, w: f32, h: f32, start: Start) -> Piece {
        let r = &mut self.random;
        let roll = r.random();
        let mut piece = Piece {
            x: r.random() * w,
            y: if start == Start::Anywhere {
                r.random() * h
            } else {
                -20.0 - r.random() * h * 0.3
            },
            vx: 0.0,
            vy: 0.0,
            burst: false,
            fall: h * (0.06 + 0.06 * r.random()),
            sway: (14.0 + r.random() * 26.0) * (w / 1280.0),
            phase: r.random() * SCRIPT_ANGLES,
            sway_speed: 1.0 + r.random() * 1.5,
            angle: r.random() * SCRIPT_ANGLES,
            spin: (r.random() - 0.5) * 6.0,
            flip: r.random() * SCRIPT_ANGLES,
            flip_speed: 3.0 + r.random() * 5.0,
            size: (7.0 + r.random() * 7.0) * (w / 1280.0),
            color: r.pick(&CONFETTI_COLORS),
            form: if roll < 0.68 {
                Form::Rectangle
            } else if roll < 0.87 {
                Form::Dot
            } else {
                Form::Ribbon
            },
        };
        if matches!(start, Start::LeftCannon | Start::RightCannon) {
            let left = start == Start::LeftCannon;
            let tilt = 0.2 + r.random() * 0.55;
            let speed = h * (1.6 + r.random() * 0.7);
            let inward = if left { 1.0 } else { -1.0 };
            piece.x = if left { -8.0 } else { w + 8.0 };
            piece.y = h + 8.0;
            piece.vx = inward * tilt.sin() * speed;
            piece.vy = -tilt.cos() * speed;
            piece.burst = true;
        }
        piece
    }
}

impl Piece {
    /// The piece as the script paints it: turned by `angle`, squashed as it
    /// turns over, and see-through at 75 % while its back shows.
    fn shape(&self, origin: Pos2) -> Shape {
        let face = self.flip.cos();
        let color = if face < 0.0 {
            self.color.gamma_multiply(0.75)
        } else {
            self.color
        };
        let turn = Rot2::from_angle(self.angle);
        let center = origin + vec2(self.x, self.y);
        let place = |x: f32, y: f32| center + turn * vec2(x, y);
        match self.form {
            Form::Rectangle => {
                let (half_width, half_height) =
                    (self.size / 2.0, self.size / 4.0 * face.abs().max(0.1));
                let corners = vec![
                    place(-half_width, -half_height),
                    place(half_width, -half_height),
                    place(half_width, half_height),
                    place(-half_width, half_height),
                ];
                Shape::convex_polygon(corners, color, Stroke::NONE)
            }
            Form::Dot => {
                let (radius, squash) = (self.size * 0.32, face.abs().max(0.2));
                let rim = (0..12)
                    .map(|i| {
                        let a = i as f32 * TAU / 12.0;
                        place(radius * a.cos() * squash, radius * a.sin())
                    })
                    .collect();
                Shape::convex_polygon(rim, color, Stroke::NONE)
            }
            Form::Ribbon => {
                let wave = (0..=6)
                    .map(|j| {
                        let t = j as f32 / 6.0;
                        let y = (t * SCRIPT_TAU as f32 + self.flip).sin() * self.size * 0.2;
                        place((t - 0.5) * self.size * 1.6, y)
                    })
                    .collect();
                Shape::line(wave, Stroke::new(self.size * 0.22, color))
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Fuegos artificiales
// ---------------------------------------------------------------------------

/// Fireworks, `FondoFuegos.dc.html`: a night sky with twinkling stars, and a
/// rocket going up every second or two that bursts into sparks; with
/// `festejo` (the "Procesando…" screen) more often and bigger. Simulated in
/// screen points.
pub struct Fireworks {
    random: SplitMix64,
    /// The screen size of the last step, which the stars were made for.
    size: Vec2,
    stars: Vec<Star>,
    rockets: Vec<Rocket>,
    sparks: Vec<Spark>,
    flashes: Vec<Flash>,
    /// Seconds since the start, for the twinkling.
    clock: f32,
    /// Seconds until the next launch.
    timer: f32,
    #[cfg(test)]
    launched: usize,
}

struct Star {
    x: f32,
    y: f32,
    size: f32,
    alpha: f32,
    speed: f32,
    phase: f32,
}

struct Rocket {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// It bursts on reaching this height, or once it slows down.
    stop: f32,
    color: [u8; 3],
}

struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    age: f32,
    life: f32,
    color: [u8; 3],
    /// The last 6 positions, oldest first.
    trail: Vec<Pos2>,
}

/// The glow of a burst.
struct Flash {
    x: f32,
    y: f32,
    age: f32,
    color: [u8; 3],
}

impl Fireworks {
    pub fn new(seed: u64) -> Fireworks {
        Fireworks {
            random: SplitMix64(seed),
            size: Vec2::ZERO,
            stars: Vec::new(),
            rockets: Vec::new(),
            sparks: Vec::new(),
            flashes: Vec::new(),
            clock: 0.0,
            timer: 0.0,
            #[cfg(test)]
            launched: 0,
        }
    }

    /// Moves the fireworks on by `dt` seconds on a screen of `size` points;
    /// with `festejo` rockets go up more often and burst bigger. The stars
    /// are made again whenever `size` changes.
    pub fn step(&mut self, dt: f32, size: Vec2, festejo: bool) {
        let (w, h) = (size.x, size.y);
        if w < 2.0 || h < 2.0 {
            return;
        }
        if size != self.size {
            self.size = size;
            self.stars = self.stars_for(w, h);
        }
        self.clock += dt;
        self.timer -= dt;
        if self.timer <= 0.0 {
            self.launch(w, h);
            if festejo && self.random.random() < 0.5 {
                self.launch(w, h);
            }
            self.timer = if festejo {
                0.45 + self.random.random() * 0.35
            } else {
                1.3 + self.random.random() * 0.9
            };
        }
        let mut flying = Vec::with_capacity(self.rockets.len());
        for mut rocket in std::mem::take(&mut self.rockets) {
            rocket.vy += 0.55 * h * dt;
            rocket.x += rocket.vx * dt;
            rocket.y += rocket.vy * dt;
            if rocket.y <= rocket.stop || rocket.vy >= -0.1 * h {
                self.explode(&rocket, h, festejo);
            } else {
                flying.push(rocket);
            }
        }
        self.rockets = flying;
        for spark in &mut self.sparks {
            spark.trail.push(pos2(spark.x, spark.y));
            if spark.trail.len() > 6 {
                spark.trail.remove(0);
            }
            spark.vy += 0.22 * h * dt;
            spark.vx -= spark.vx * 1.4 * dt;
            spark.vy -= spark.vy * 1.4 * dt;
            spark.x += spark.vx * dt;
            spark.y += spark.vy * dt;
            spark.age += dt;
        }
        self.sparks.retain(|spark| spark.age < spark.life);
        for flash in &mut self.flashes {
            flash.age += dt;
        }
        self.flashes.retain(|flash| flash.age < 0.35);
    }

    /// The stars, glows, rockets and sparks as shapes, `origin` being the
    /// screen's top left corner.
    pub fn shapes(&self, origin: Pos2) -> Vec<Shape> {
        let (w, h) = (self.size.x, self.size.y);
        let scale = w / 1280.0;
        let at = |x: f32, y: f32| origin + vec2(x, y);
        let mut shapes = Vec::with_capacity(
            self.stars.len() + self.flashes.len() + self.rockets.len() + 2 * self.sparks.len(),
        );
        for star in &self.stars {
            let alpha = star.alpha * (0.65 + 0.35 * (self.clock * star.speed + star.phase).sin());
            shapes.push(Shape::rect_filled(
                Rect::from_min_size(at(star.x, star.y), Vec2::splat(star.size)),
                0.0,
                STAR_COLOR.gamma_multiply(alpha),
            ));
        }
        // From here on the script adds light to what is below ("lighter").
        for flash in &self.flashes {
            let alpha = 0.32 * (1.0 - flash.age / 0.35);
            shapes.push(glow(
                at(flash.x, flash.y),
                h * 0.2,
                lighter(flash.color, alpha),
            ));
        }
        let rocket_stroke = Stroke::new(2.0 * scale, lighter(ROCKET_COLOR, 0.9));
        for rocket in &self.rockets {
            let tail = at(rocket.x - rocket.vx * 0.05, rocket.y - rocket.vy * 0.05);
            shapes.push(Shape::line_segment(
                [tail, at(rocket.x, rocket.y)],
                rocket_stroke,
            ));
        }
        for spark in &self.sparks {
            let fade = (1.0 - spark.age / spark.life).powf(1.6);
            let head = at(spark.x, spark.y);
            if !spark.trail.is_empty() {
                let mut trail: Vec<Pos2> = spark.trail.iter().map(|p| at(p.x, p.y)).collect();
                trail.push(head);
                let color = lighter(spark.color, fade * 0.55);
                shapes.push(Shape::line(trail, Stroke::new(1.8 * scale, color)));
            }
            shapes.push(Shape::circle_filled(
                head,
                1.7 * scale,
                lighter(spark.color, fade),
            ));
        }
        shapes
    }

    #[cfg(test)]
    pub fn rockets(&self) -> usize {
        self.rockets.len()
    }

    #[cfg(test)]
    pub fn sparks(&self) -> usize {
        self.sparks.len()
    }

    #[cfg(test)]
    pub fn stars(&self) -> usize {
        self.stars.len()
    }

    /// Rockets sent up so far.
    #[cfg(test)]
    pub fn launched(&self) -> usize {
        self.launched
    }

    /// The stars for a `w` × `h` screen, in its top 85 %.
    fn stars_for(&mut self, w: f32, h: f32) -> Vec<Star> {
        let count = (140.0 * w * h / 921_600.0).round() as usize;
        let r = &mut self.random;
        (0..count)
            .map(|_| Star {
                x: r.random() * w,
                y: r.random() * h * 0.85,
                size: (0.5 + r.random() * 0.9) * (w / 1280.0),
                alpha: 0.25 + r.random() * 0.5,
                speed: 0.6 + r.random() * 1.8,
                phase: r.random() * SCRIPT_ANGLES,
            })
            .collect()
    }

    /// Sends a rocket up, the script's `launch()`: mostly from the sides.
    fn launch(&mut self, w: f32, h: f32) {
        let r = &mut self.random;
        let side = r.random();
        let x = if side < 0.38 {
            w * (0.06 + r.random() * 0.24)
        } else if side < 0.76 {
            w * (0.7 + r.random() * 0.24)
        } else {
            w * (0.3 + r.random() * 0.4)
        };
        let rocket = Rocket {
            x,
            y: h + 6.0,
            vx: (r.random() - 0.5) * 0.05 * w,
            vy: -h * (0.95 + r.random() * 0.25),
            stop: h * (0.12 + r.random() * 0.3),
            color: r.pick(&FIREWORK_COLORS),
        };
        self.rockets.push(rocket);
        #[cfg(test)]
        {
            self.launched += 1;
        }
    }

    /// Bursts `rocket` into sparks and a glow, the script's `explode()`.
    fn explode(&mut self, rocket: &Rocket, h: f32, big: bool) {
        let r = &mut self.random;
        let n = if big { 80 } else { 60 };
        let speed = h * (0.3 + r.random() * 0.12) * if big { 1.15 } else { 1.0 };
        for j in 0..n {
            let a = j as f32 / n as f32 * SCRIPT_TAU as f32 + r.random() * 0.08;
            let v = speed * (0.72 + r.random() * 0.28);
            self.sparks.push(Spark {
                x: rocket.x,
                y: rocket.y,
                vx: a.cos() * v,
                vy: a.sin() * v,
                age: 0.0,
                life: 1.3 + r.random() * 0.8,
                color: if r.random() < 0.14 {
                    WHITE_SPARK
                } else {
                    rocket.color
                },
                trail: Vec::with_capacity(7),
            });
        }
        self.flashes.push(Flash {
            x: rocket.x,
            y: rocket.y,
            age: 0.0,
            color: rocket.color,
        });
    }
}

/// A color for the script's "lighter" blending, which adds `rgb` times
/// `alpha` to what is below it: egui's additive color.
fn lighter([r, g, b]: [u8; 3], alpha: f32) -> Color32 {
    Color32::from_rgb(r, g, b).gamma_multiply(alpha).additive()
}

/// A burst's glow: `color` at `center`, fading to nothing at `radius`. The
/// script's radial gradient as a mesh fan.
fn glow(center: Pos2, radius: f32, color: Color32) -> Shape {
    const SEGMENTS: u32 = 32;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, color);
    for i in 0..SEGMENTS {
        let a = i as f32 * TAU / SEGMENTS as f32;
        mesh.colored_vertex(
            center + radius * vec2(a.cos(), a.sin()),
            Color32::TRANSPARENT,
        );
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % SEGMENTS);
    }
    Shape::mesh(mesh)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curtain_matches_the_mockup() {
        // FondoTelon.dc.html's draw() without trim(), run in Node at 320 × 180
        // (docs/superpowers/specs/2026-12-04-backgrounds/curtain-fabric-reference.js).
        let closed = curtain_fabric(320, 180, 0.0);
        let open = curtain_fabric(320, 180, 1.0);
        let points = [
            ((10, 4), [164, 52, 64], [164, 52, 64]),
            ((32, 12), [94, 11, 23], [94, 11, 23]),
            ((20, 60), [119, 16, 31], [29, 4, 7]),
            ((299, 60), [35, 4, 8], [12, 2, 3]),
            ((160, 86), [97, 10, 23], [97, 10, 23]),
            ((120, 40), [72, 8, 17], [72, 8, 17]),
            ((160, 175), [35, 4, 9], [35, 4, 9]),
            ((30, 119), [44, 4, 10], [96, 30, 38]),
        ];
        for ((x, y), want_closed, want_open) in points {
            for (image, want) in [(&closed, want_closed), (&open, want_open)] {
                let got = image.get_pixel(x, y).0;
                assert!(
                    got.iter().zip(want).all(|(g, w)| g.abs_diff(w) <= 2),
                    "({x}, {y}): {got:?} vs {want:?}"
                );
            }
        }
    }

    #[test]
    fn the_curtain_opens_to_a_quarter() {
        let close = |a: f32, b: f32| (a - b).abs() < 0.01;
        let closed = curtain_geometry(1280.0, 720.0, 0.0);
        assert!(
            close(closed.e_t, 211.2)
                && close(closed.y_t, 475.2)
                && close(closed.top, 36.0)
                && close(closed.swag, 256.0)
        );
        let open = curtain_geometry(1280.0, 720.0, 1.0);
        assert!(close(open.e0, 105.6) && close(open.e_t, 52.8) && close(open.e_b, 80.0));
    }

    #[test]
    fn the_trim_stays_on_the_screen_above_the_stage() {
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0)] {
            let screen = Rect::from_min_size(pos2(0.0, 0.0), vec2(w, h));
            let s = w / 1280.0;
            for open in [0.0, 1.0] {
                let shapes = curtain_trim(screen, open);
                assert!(!shapes.is_empty());
                for shape in shapes {
                    let r = shape.visual_bounding_rect();
                    assert!(
                        screen.expand(12.0 * s).contains_rect(r) && r.bottom() < 0.8 * h,
                        "{w}x{h} {open}: {r:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_grounds_are_the_mockups_colors() {
        let near = |c: Color32, want: [u8; 3]| {
            [c.r(), c.g(), c.b()]
                .iter()
                .zip(want)
                .all(|(g, w)| g.abs_diff(w) <= 2)
        };
        assert!(
            ground(Background::RedCurtain)
                .pixels()
                .iter()
                .all(|c| near(*c, [0x2A, 0x05, 0x09]))
        );
        let sky = ground(Background::Fireworks);
        assert!(
            near(sky[(0, 0)], [0x05, 0x08, 0x17])
                && near(sky[(80, 58)], [0x0D, 0x14, 0x33])
                && near(sky[(0, 89)], [0x1A, 0x23, 0x50])
        );
        let teal = ground(Background::Confetti);
        assert!(near(teal[(80, 38)], [0x1C, 0x5E, 0x5B]) && teal[(0, 0)].g() < teal[(80, 38)].g());
    }

    #[test]
    fn confetti_keeps_the_same_amount() {
        let (small, big) = (vec2(1280.0, 720.0), vec2(1920.0, 1080.0));
        let mut confetti = Confetti::new(7);
        for _ in 0..600 {
            confetti.step(1.0 / 60.0, small, false);
            assert_eq!(confetti.falling(), 210);
        }
        confetti.step(1.0 / 60.0, big, false);
        assert_eq!(confetti.falling(), 473);
        for _ in 0..1800 {
            confetti.step(1.0 / 60.0, small, false);
        }
        assert_eq!(confetti.falling(), 210); // the extra pieces fell off the smaller screen
    }

    #[test]
    fn confetti_comes_in_nine_colors() {
        let mut confetti = Confetti::new(7);
        confetti.step(0.0, vec2(1920.0, 1080.0), false);
        for color in CONFETTI_COLORS {
            assert!(
                confetti.pieces.iter().any(|p| p.color == color),
                "{color:?}"
            );
        }
        for hex in [
            [0xEF, 0x5A, 0x5A],
            [0xF4, 0xD0, 0x3F],
            [0xB3, 0x9D, 0xF0],
            [0x8F, 0xD3, 0xF5],
        ] {
            assert!(CONFETTI_COLORS.contains(&Color32::from_rgb(hex[0], hex[1], hex[2])));
        }
    }

    #[test]
    fn falling_pieces_move_at_the_mockups_speed() {
        let (mut confetti, size) = (Confetti::new(7), vec2(1280.0, 720.0));
        confetti.step(0.0, size, false);
        let before: Vec<_> = confetti
            .pieces
            .iter()
            .map(|p| (p.y, p.fall, p.angle, p.spin, p.flip, p.flip_speed))
            .collect();
        confetti.step(0.1, size, false);
        for (p, &(y, fall, angle, spin, flip, flip_speed)) in confetti.pieces.iter().zip(&before) {
            assert!((p.y - (y + fall * 1.4 * 0.1)).abs() < 1e-3);
            assert!((p.angle - (angle + spin * 1.4 * 0.1)).abs() < 1e-3);
            assert!((p.flip - (flip + flip_speed * 1.4 * 0.1)).abs() < 1e-3);
        }
    }

    #[test]
    fn the_cannons_fire_four_tenths_of_a_second_into_festejo() {
        let size = vec2(1280.0, 720.0);
        let mut confetti = Confetti::new(7);
        for _ in 0..60 {
            confetti.step(1.0 / 60.0, size, false);
        }
        for _ in 0..7 {
            confetti.step(0.05, size, true);
        }
        assert_eq!(confetti.bursting(), 0);
        confetti.step(0.1, size, true);
        assert_eq!(confetti.bursting(), 180);
    }

    #[test]
    fn the_cannons_fire_four_tenths_of_a_second_into_every_festejo() {
        let size = vec2(1280.0, 720.0);
        let mut confetti = Confetti::new(7);
        for _ in 0..3 {
            confetti.step(0.15, size, true);
        }
        assert_eq!(confetti.bursting(), 180);
        for _ in 0..120 {
            confetti.step(1.0 / 60.0, size, false); // the burst settles
        }
        assert_eq!(confetti.bursting(), 0);
        for _ in 0..7 {
            confetti.step(0.05, size, true);
        }
        assert_eq!(confetti.bursting(), 0);
        confetti.step(0.1, size, true);
        assert_eq!(confetti.bursting(), 180);
    }

    #[test]
    fn stars_follow_the_screen_size() {
        let mut fireworks = Fireworks::new(7);
        for (size, stars) in [
            (vec2(1280.0, 720.0), 140),
            (vec2(1920.0, 1080.0), 315),
            (vec2(1280.0, 720.0), 140),
        ] {
            fireworks.step(1.0 / 60.0, size, false);
            assert_eq!(fireworks.stars(), stars);
        }
    }

    #[test]
    fn the_first_rocket_goes_up_at_once_and_bursts_into_sixty_sparks() {
        let mut fireworks = Fireworks::new(7);
        fireworks.step(1.0 / 60.0, vec2(1280.0, 720.0), false);
        assert_eq!((fireworks.launched(), fireworks.rockets()), (1, 1));
        for _ in 0..600 {
            if fireworks.sparks() > 0 {
                break;
            }
            fireworks.step(1.0 / 60.0, vec2(1280.0, 720.0), false);
        }
        assert_eq!(fireworks.sparks(), 60);
    }

    #[test]
    fn festejo_launches_at_least_twice_as_often() {
        let launched = |festejo| {
            let mut fireworks = Fireworks::new(7);
            for _ in 0..1200 {
                fireworks.step(1.0 / 60.0, vec2(1280.0, 720.0), festejo);
            }
            fireworks.launched()
        };
        assert!(
            launched(true) >= 2 * launched(false),
            "{} vs {}",
            launched(true),
            launched(false)
        );
    }

    #[test]
    fn the_same_seed_draws_the_same_picture() {
        let size = vec2(1280.0, 720.0);
        let (mut a, mut b) = (Fireworks::new(3), Fireworks::new(3));
        let (mut c, mut d) = (Confetti::new(3), Confetti::new(3));
        for _ in 0..120 {
            a.step(1.0 / 60.0, size, true);
            b.step(1.0 / 60.0, size, true);
            c.step(1.0 / 60.0, size, true);
            d.step(1.0 / 60.0, size, true);
        }
        assert!(!a.shapes(Pos2::ZERO).is_empty() && !c.shapes(Pos2::ZERO).is_empty());
        assert_eq!(a.shapes(Pos2::ZERO), b.shapes(Pos2::ZERO));
        assert_eq!(c.shapes(Pos2::ZERO), d.shapes(Pos2::ZERO));
    }
}
