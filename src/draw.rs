//! Procedural sprites and text helpers. Everything is drawn with shapes so the
//! game ships as a single binary with no asset files.

use crate::level::*;
use macroquad::prelude::*;
use std::sync::atomic::{AtomicU32, Ordering};

static SCALE: AtomicU32 = AtomicU32::new(0x3f80_0000); // 1.0f32

pub fn set_scale(s: f32) {
    SCALE.store(s.to_bits(), Ordering::Relaxed);
}
pub fn current_scale() -> f32 {
    scale()
}
fn scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

pub const GIRDER: Color = Color::new(0.86, 0.16, 0.32, 1.0);
pub const GIRDER_LIGHT: Color = Color::new(1.0, 0.45, 0.55, 1.0);
pub const LADDER: Color = Color::new(0.25, 0.85, 0.95, 1.0);
pub const HUD: Color = Color::new(1.0, 0.85, 0.2, 1.0);
pub const DIM: Color = Color::new(0.55, 0.55, 0.65, 1.0);

/// Crisp text: rasterise at the real on-screen size, then scale back down.
pub fn text(s: &str, x: f32, y: f32, size: f32, color: Color) {
    let sc = scale();
    draw_text_ex(
        s,
        x,
        y,
        TextParams {
            font_size: (size * sc).max(4.0) as u16,
            font_scale: 1.0 / sc,
            color,
            ..Default::default()
        },
    );
}

pub fn text_width(s: &str, size: f32) -> f32 {
    let sc = scale();
    measure_text(s, None, (size * sc).max(4.0) as u16, 1.0 / sc).width
}

pub fn text_c(s: &str, cx: f32, y: f32, size: f32, color: Color) {
    text(s, cx - text_width(s, size) / 2.0, y, size, color);
}

fn quad(a: Vec2, b: Vec2, c: Vec2, d: Vec2, col: Color) {
    draw_triangle(a, b, c, col);
    draw_triangle(a, c, d, col);
}

pub fn platform(p: &Platform, belt_sign: f32, t: f32) {
    let th = 8.0;
    let a = vec2(p.x1, p.y1);
    let b = vec2(p.x2, p.y2);
    if p.belt != 0.0 {
        // conveyor: dark belt, moving stripes, yellow rollers
        quad(a, b, b + vec2(0.0, th), a + vec2(0.0, th), Color::new(0.25, 0.25, 0.3, 1.0));
        let speed = p.belt * belt_sign;
        let off = (t * speed).rem_euclid(12.0);
        let mut x = p.x1 + off;
        while x < p.x2 {
            let y = p.y_at(x);
            draw_line(x, y + 1.0, x + 4.0, y + th - 1.0, 1.5, Color::new(0.6, 0.6, 0.7, 1.0));
            x += 12.0;
        }
        draw_line(p.x1, p.y1, p.x2, p.y2, 2.0, Color::new(0.8, 0.8, 0.85, 1.0));
        for &(x, y) in &[(p.x1, p.y1), (p.x2, p.y2)] {
            draw_circle(x, y + th / 2.0, 5.0, Color::new(0.95, 0.75, 0.1, 1.0));
            let ang = t * speed / 5.0;
            draw_line(
                x,
                y + th / 2.0,
                x + ang.cos() * 4.0,
                y + th / 2.0 + ang.sin() * 4.0,
                1.5,
                BLACK,
            );
        }
        // direction chevron in the middle
        let mx = (p.x1 + p.x2) / 2.0;
        let my = p.y_at(mx) + th / 2.0;
        let d = speed.signum() * 4.0;
        draw_triangle(
            vec2(mx + d, my),
            vec2(mx - d, my - 3.0),
            vec2(mx - d, my + 3.0),
            Color::new(1.0, 0.9, 0.2, 0.9),
        );
        return;
    }
    quad(a, b, b + vec2(0.0, th), a + vec2(0.0, th), GIRDER);
    // truss
    let mut x = p.x1;
    let mut up = true;
    while x < p.x2 {
        let nx = (x + 8.0).min(p.x2);
        let (y0, y1) = (p.y_at(x), p.y_at(nx));
        if up {
            draw_line(x, y0 + th, nx, y1, 1.2, Color::new(0.35, 0.02, 0.1, 1.0));
        } else {
            draw_line(x, y0, nx, y1 + th, 1.2, Color::new(0.35, 0.02, 0.1, 1.0));
        }
        up = !up;
        x = nx;
    }
    draw_line(p.x1, p.y1, p.x2, p.y2, 1.5, GIRDER_LIGHT);
    draw_line(p.x1, p.y1 + th, p.x2, p.y2 + th, 1.0, Color::new(0.45, 0.05, 0.15, 1.0));
}

pub fn ladder(l: &Ladder) {
    let (x1, x2) = (l.x - 6.0, l.x + 6.0);
    let len = l.bot - l.top;
    let segs: Vec<(f32, f32)> = if l.broken {
        vec![(l.top, l.top + len * 0.25), (l.bot - len * 0.4, l.bot)]
    } else {
        vec![(l.top, l.bot)]
    };
    for (a, b) in segs {
        draw_line(x1, a, x1, b, 1.5, LADDER);
        draw_line(x2, a, x2, b, 1.5, LADDER);
        let mut y = b - 4.0;
        while y > a {
            draw_line(x1, y, x2, y, 1.2, LADDER);
            y -= 7.0;
        }
    }
}

pub fn lift(l: &Lift, t: f32) {
    let cable = Color::new(0.6, 0.6, 0.65, 1.0);
    draw_line(l.x - l.width * 0.3, l.top - 10.0, l.x - l.width * 0.3, l.bot, 1.0, cable);
    draw_line(l.x + l.width * 0.3, l.top - 10.0, l.x + l.width * 0.3, l.bot, 1.0, cable);
    // motor housings
    draw_rectangle(l.x - 14.0, l.top - 22.0, 28.0, 14.0, Color::new(0.75, 0.3, 0.1, 1.0));
    draw_rectangle_lines(l.x - 14.0, l.top - 22.0, 28.0, 14.0, 1.0, Color::new(1.0, 0.6, 0.3, 1.0));
    let arrow = if l.speed < 0.0 { "^" } else { "v" };
    text_c(arrow, l.x, l.top - 11.0, 14.0, WHITE);
    for i in 0..l.cars {
        let y = l.car_y(i, t);
        let x = l.x - l.width / 2.0;
        draw_rectangle(x, y, l.width, 6.0, Color::new(0.95, 0.55, 0.15, 1.0));
        draw_line(x, y, x + l.width, y, 1.5, Color::new(1.0, 0.85, 0.5, 1.0));
    }
}

/// Construction worker hero. `pos` = feet centre.
pub fn hero(pos: Vec2, facing: f32, climbing: bool, anim: f32, hammer: f32, t: f32) {
    let x = pos.x;
    let y = pos.y;
    let skin = Color::new(1.0, 0.8, 0.62, 1.0);
    let vest = Color::new(1.0, 0.5, 0.05, 1.0);
    let jeans = Color::new(0.2, 0.35, 0.75, 1.0);
    let boots = Color::new(0.35, 0.2, 0.1, 1.0);
    let helmet = Color::new(1.0, 0.9, 0.1, 1.0);
    if climbing {
        let s = (anim * 10.0).sin();
        // legs
        draw_rectangle(x - 5.0, y - 8.0 + s * 1.5, 4.0, 8.0, jeans);
        draw_rectangle(x + 1.0, y - 8.0 - s * 1.5, 4.0, 8.0, jeans);
        // body (back view)
        draw_rectangle(x - 6.0, y - 16.0, 12.0, 9.0, vest);
        draw_line(x - 6.0, y - 12.0, x + 6.0, y - 12.0, 1.5, Color::new(0.9, 0.9, 0.3, 1.0));
        // arms up
        draw_rectangle(x - 8.0, y - 22.0 - s * 2.0, 3.0, 8.0, skin);
        draw_rectangle(x + 5.0, y - 22.0 + s * 2.0, 3.0, 8.0, skin);
        // head + helmet from behind
        draw_circle(x, y - 19.0, 4.0, Color::new(0.45, 0.25, 0.1, 1.0));
        draw_rectangle(x - 5.0, y - 24.0, 10.0, 4.0, helmet);
        return;
    }
    let step = (anim * 14.0).sin();
    // legs
    draw_rectangle(x - 4.0 + step * 2.0, y - 8.0, 3.5, 7.0, jeans);
    draw_rectangle(x + 0.5 - step * 2.0, y - 8.0, 3.5, 7.0, jeans);
    draw_rectangle(x - 5.0 + step * 2.0, y - 2.0, 5.0, 2.0, boots);
    draw_rectangle(x + 0.0 - step * 2.0, y - 2.0, 5.0, 2.0, boots);
    // torso + vest stripe
    draw_rectangle(x - 5.0, y - 16.0, 10.0, 9.0, vest);
    draw_line(x - 5.0, y - 12.0, x + 5.0, y - 12.0, 1.5, Color::new(0.95, 0.95, 0.4, 1.0));
    // head
    draw_circle(x + facing * 0.5, y - 19.5, 4.0, skin);
    draw_circle(x + facing * 2.5, y - 20.0, 0.9, BLACK);
    // helmet with brim on facing side
    draw_rectangle(x - 4.5, y - 25.0, 9.0, 4.0, helmet);
    draw_rectangle(x + if facing > 0.0 { 1.0 } else { -7.0 }, y - 22.0, 6.0, 1.5, helmet);
    if hammer > 0.0 {
        let blink = hammer < 2.0 && (t * 10.0).sin() > 0.0;
        let up = (t * 9.0).sin() > 0.0;
        let (hx, hy) = if up {
            (x + facing * 3.0, y - 34.0)
        } else {
            (x + facing * 15.0, y - 12.0)
        };
        draw_line(x + facing * 4.0, y - 14.0, hx, hy, 2.0, Color::new(0.55, 0.3, 0.1, 1.0));
        let hc = if blink { Color::new(1.0, 0.4, 0.4, 1.0) } else { Color::new(0.75, 0.75, 0.8, 1.0) };
        draw_rectangle(hx - 5.0, hy - 4.0, 10.0, 8.0, hc);
    } else {
        // arm
        draw_rectangle(x + facing * 3.0 - 1.5, y - 15.0 + step.abs(), 3.0, 7.0, skin);
    }
}

pub fn hero_dying(pos: Vec2, t: f32) {
    let ang = (t * 12.0).min(12.0 * 0.8);
    let x = pos.x;
    let y = pos.y;
    if t < 1.0 {
        // spin
        let f = if (ang as i32) % 2 == 0 { 1.0 } else { -1.0 };
        hero(pos, f, false, 0.0, 0.0, 0.0);
    } else {
        // flat on back with halo
        draw_rectangle(x - 10.0, y - 6.0, 20.0, 6.0, Color::new(1.0, 0.5, 0.05, 1.0));
        draw_circle(x + 12.0, y - 4.0, 4.0, Color::new(1.0, 0.8, 0.62, 1.0));
        draw_circle_lines(x + 12.0, y - 12.0, 5.0, 1.0, Color::new(1.0, 1.0, 0.5, 1.0));
    }
}

/// Big Bolt, the barrel-tossing robot.
pub fn boss(pos: Vec2, throw_t: f32, t: f32, angry: bool) {
    let x = pos.x;
    let y = pos.y;
    let bob = (t * 3.0).sin() * 1.5;
    let metal = Color::new(0.55, 0.58, 0.68, 1.0);
    let dark = Color::new(0.3, 0.32, 0.4, 1.0);
    // treads
    draw_rectangle(x - 22.0, y - 8.0, 44.0, 8.0, dark);
    for i in 0..5 {
        draw_circle(x - 17.0 + i as f32 * 8.5, y - 4.0, 3.0, metal);
    }
    // body
    let by = y - 40.0 + bob;
    draw_rectangle(x - 20.0, by, 40.0, 32.0, metal);
    draw_rectangle_lines(x - 20.0, by, 40.0, 32.0, 1.5, dark);
    // chest panel lights
    for i in 0..3 {
        let on = ((t * 4.0) as i32 + i) % 3 == 0;
        let c = if on { Color::new(0.2, 1.0, 0.4, 1.0) } else { Color::new(0.1, 0.3, 0.15, 1.0) };
        draw_circle(x - 8.0 + i as f32 * 8.0, by + 22.0, 2.5, c);
    }
    // head
    let hy = by - 20.0;
    draw_rectangle(x - 14.0, hy, 28.0, 18.0, metal);
    draw_rectangle_lines(x - 14.0, hy, 28.0, 18.0, 1.5, dark);
    let eye = if angry || throw_t > 0.0 { RED } else { Color::new(1.0, 0.6, 0.1, 1.0) };
    draw_rectangle(x - 10.0, hy + 5.0, 7.0, 4.0, eye);
    draw_rectangle(x + 3.0, hy + 5.0, 7.0, 4.0, eye);
    // mouth grille
    for i in 0..4 {
        draw_line(x - 7.0 + i as f32 * 4.5, hy + 12.0, x - 7.0 + i as f32 * 4.5, hy + 16.0, 1.0, dark);
    }
    // antenna
    draw_line(x, hy, x, hy - 8.0, 1.5, dark);
    let blink = if (t * 2.0).fract() < 0.5 { RED } else { Color::new(0.4, 0.0, 0.0, 1.0) };
    draw_circle(x, hy - 9.0, 2.5, blink);
    // arms
    let raise = if throw_t > 0.0 { 1.0 } else { 0.0 };
    for s in [-1.0f32, 1.0] {
        let sx = x + s * 20.0;
        let sy = by + 6.0;
        let ex = sx + s * 8.0;
        let ey = sy + 14.0 - raise * 30.0;
        draw_line(sx, sy, ex, ey, 4.0, dark);
        draw_circle(ex, ey, 4.0, metal);
    }
    if throw_t > 0.0 {
        // barrel held overhead
        barrel(vec2(x, by - 30.0), 0.0, false);
    }
}

/// Pixel the puppy, waiting to be rescued.
pub fn captive(pos: Vec2, t: f32, happy: bool) {
    let x = pos.x;
    let y = pos.y;
    let fur = Color::new(0.85, 0.6, 0.3, 1.0);
    let dark = Color::new(0.5, 0.3, 0.12, 1.0);
    let hop = if happy { ((t * 8.0).sin().abs()) * 4.0 } else { 0.0 };
    let y = y - hop;
    // body
    draw_rectangle(x - 8.0, y - 10.0, 16.0, 7.0, fur);
    // legs
    for i in 0..4 {
        draw_rectangle(x - 8.0 + i as f32 * 4.5, y - 3.0, 2.0, 3.0, dark);
    }
    // tail wag
    let wag = (t * 12.0).sin() * 3.0;
    draw_line(x - 8.0, y - 9.0, x - 12.0, y - 14.0 + wag, 2.0, fur);
    // head
    draw_circle(x + 9.0, y - 13.0, 5.0, fur);
    draw_rectangle(x + 4.0, y - 19.0, 3.0, 6.0, dark); // ear
    draw_circle(x + 11.0, y - 14.0, 1.0, BLACK);
    draw_circle(x + 14.0, y - 12.0, 1.2, BLACK);
    if happy {
        let hy = y - 32.0 - (t * 2.0).fract() * 8.0;
        heart(vec2(x, hy), 6.0);
    } else if (t * 1.2).fract() < 0.6 {
        text_c("HELP!", x + 4.0, y - 26.0, 13.0, WHITE);
    }
}

pub fn heart(c: Vec2, s: f32) {
    let col = Color::new(1.0, 0.3, 0.5, 1.0);
    draw_circle(c.x - s * 0.5, c.y, s * 0.55, col);
    draw_circle(c.x + s * 0.5, c.y, s * 0.55, col);
    draw_triangle(
        vec2(c.x - s * 1.05, c.y + s * 0.1),
        vec2(c.x + s * 1.05, c.y + s * 0.1),
        vec2(c.x, c.y + s * 1.2),
        col,
    );
}

pub fn barrel(c: Vec2, rot: f32, blue: bool) {
    let (body, band) = if blue {
        (Color::new(0.25, 0.45, 0.95, 1.0), Color::new(0.1, 0.2, 0.5, 1.0))
    } else {
        (Color::new(0.72, 0.42, 0.15, 1.0), Color::new(0.35, 0.18, 0.05, 1.0))
    };
    draw_circle(c.x, c.y, 7.0, body);
    draw_circle_lines(c.x, c.y, 7.0, 1.2, band);
    for k in 0..2 {
        let a = rot + k as f32 * std::f32::consts::FRAC_PI_2;
        let d = vec2(a.cos(), a.sin()) * 6.0;
        draw_line(c.x - d.x, c.y - d.y, c.x + d.x, c.y + d.y, 1.5, band);
    }
}

pub fn fireball(c: Vec2, t: f32, fade: f32) {
    let a = if fade > 0.0 { 0.3 + 0.4 * (t * 20.0).sin().abs() } else { 1.0 };
    let flick = (t * 25.0).sin() * 1.5;
    draw_circle(c.x, c.y + 1.0, 7.0, Color::new(1.0, 0.25, 0.0, a));
    draw_triangle(
        vec2(c.x - 6.0, c.y),
        vec2(c.x + 6.0, c.y),
        vec2(c.x + flick, c.y - 13.0),
        Color::new(1.0, 0.45, 0.0, a),
    );
    draw_circle(c.x, c.y + 2.0, 4.0, Color::new(1.0, 0.9, 0.2, a));
    draw_circle(c.x - 2.0, c.y, 1.3, Color::new(0.0, 0.0, 0.0, a));
    draw_circle(c.x + 2.0, c.y, 1.3, Color::new(0.0, 0.0, 0.0, a));
}

pub fn spring(c: Vec2, squash: f32) {
    let h = if squash > 0.0 { 7.0 } else { 14.0 };
    let base = c.y + 7.0;
    let col = Color::new(0.8, 0.85, 0.9, 1.0);
    let n = 5;
    for i in 0..n {
        let y0 = base - h * i as f32 / n as f32;
        let y1 = base - h * (i as f32 + 0.5) / n as f32;
        let y2 = base - h * (i as f32 + 1.0) / n as f32;
        draw_line(c.x - 7.0, y0, c.x + 7.0, y1, 2.0, col);
        draw_line(c.x + 7.0, y1, c.x - 7.0, y2, 2.0, col);
    }
    draw_rectangle(c.x - 8.0, base - 1.0, 16.0, 2.0, GRAY);
    draw_rectangle(c.x - 8.0, base - h - 1.0, 16.0, 2.0, GRAY);
}

/// Hammer pickup. `floor` = floor point; the hammer floats above it.
pub fn hammer_item(floor: Vec2, t: f32) {
    let y = floor.y - 30.0 + (t * 3.0).sin() * 1.5;
    draw_line(floor.x, y, floor.x, y + 12.0, 2.5, Color::new(0.55, 0.3, 0.1, 1.0));
    draw_rectangle(floor.x - 6.0, y - 4.0, 12.0, 7.0, Color::new(0.75, 0.75, 0.82, 1.0));
    draw_rectangle_lines(floor.x - 6.0, y - 4.0, 12.0, 7.0, 1.0, WHITE);
}

pub fn gem(floor: Vec2, t: f32) {
    let c = vec2(floor.x, floor.y - 14.0 + (t * 2.5).sin() * 1.5);
    let col = Color::new(0.3, 1.0, 0.95, 1.0);
    draw_triangle(c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0), c + vec2(0.0, -6.0), col);
    draw_triangle(c + vec2(-6.0, 0.0), c + vec2(6.0, 0.0), c + vec2(0.0, 8.0), Color::new(0.1, 0.7, 0.85, 1.0));
    if (t * 3.0).fract() < 0.15 {
        draw_circle(c.x + 2.0, c.y - 2.0, 1.5, WHITE);
    }
}

pub fn rivet(floor: Vec2) {
    draw_rectangle(floor.x - 4.0, floor.y - 1.0, 8.0, 10.0, Color::new(1.0, 0.85, 0.1, 1.0));
    draw_rectangle_lines(floor.x - 4.0, floor.y - 1.0, 8.0, 10.0, 1.0, Color::new(0.6, 0.4, 0.0, 1.0));
}

pub fn oil_drum(floor: Vec2, t: f32, lit: bool) {
    let x = floor.x;
    let y = floor.y;
    draw_rectangle(x - 10.0, y - 22.0, 20.0, 22.0, Color::new(0.15, 0.35, 0.85, 1.0));
    draw_line(x - 10.0, y - 16.0, x + 10.0, y - 16.0, 1.5, Color::new(0.5, 0.7, 1.0, 1.0));
    draw_line(x - 10.0, y - 5.0, x + 10.0, y - 5.0, 1.5, Color::new(0.5, 0.7, 1.0, 1.0));
    text_c("OIL", x, y - 7.0, 10.0, WHITE);
    if lit {
        for i in 0..3 {
            let fx = x - 6.0 + i as f32 * 6.0;
            let fh = 8.0 + ((t * 18.0 + i as f32 * 2.0).sin() * 4.0);
            draw_triangle(
                vec2(fx - 4.0, y - 22.0),
                vec2(fx + 4.0, y - 22.0),
                vec2(fx, y - 22.0 - fh),
                Color::new(1.0, 0.5 + 0.2 * i as f32, 0.0, 1.0),
            );
        }
    }
}

pub fn panel(x: f32, y: f32, w: f32, h: f32) {
    draw_rectangle(x, y, w, h, Color::new(0.03, 0.03, 0.12, 0.92));
    draw_rectangle_lines(x, y, w, h, 2.0, GIRDER);
}

/// Draw the static parts of a level (used by the game, the editor and menus).
pub fn level_static(l: &Level, t: f32, belt_sign: f32, lift_t: f32) {
    for ld in &l.ladders {
        ladder(ld);
    }
    for p in &l.platforms {
        platform(p, belt_sign, t);
    }
    for lf in &l.lifts {
        lift(lf, lift_t);
    }
}
