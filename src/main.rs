#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! Girder Panic - an arcade climbing game in the spirit of the early-80s
//! barrel-dodging classics.

mod draw;
mod editor;
mod game;
mod level;
mod sound;
mod store;

use editor::{EdAction, Editor};
use game::{Game, Input, Mode};
use level::{builtin_levels, Level, H, W};
use macroquad::prelude::*;
use sound::{Sfx, Sounds};
use store::Store;

/// Write panics to <data dir>/crash.log as well as stderr. On Windows release
/// builds there is no console, so without this a crash is silent.
fn install_crash_log() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let dir = store::data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let msg = format!(
            "Girder Panic {} crashed ({} {}):\n{}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            info
        );
        let _ = std::fs::write(dir.join("crash.log"), &msg);
        default(info);
    }));
}

fn window_conf() -> Conf {
    Conf {
        window_title: "Girder Panic".to_owned(),
        window_width: 700,
        window_height: 800,
        window_resizable: true,
        high_dpi: true,
        ..Default::default()
    }
}

struct View {
    scale: f32,
    off: Vec2,
}

fn setup_view() -> View {
    let (sw, sh) = (screen_width(), screen_height());
    let scale = (sw / W).min(sh / H);
    let (vw, vh) = (W * scale, H * scale);
    let off = vec2((sw - vw) / 2.0, (sh - vh) / 2.0);
    let dpi = screen_dpi_scale();
    let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, W, H));
    cam.zoom.y = -cam.zoom.y; // from_display_rect is set up for render targets; flip for the screen
    cam.viewport = Some((
        (off.x * dpi) as i32,
        (off.y * dpi) as i32,
        (vw * dpi) as i32,
        (vh * dpi) as i32,
    ));
    set_camera(&cam);
    draw::set_scale(scale * dpi);
    View { scale, off }
}

fn world_mouse(v: &View) -> Vec2 {
    let (mx, my) = mouse_position();
    (vec2(mx, my) - v.off) / v.scale
}

fn any_key() -> bool {
    get_last_key_pressed().is_some() || is_mouse_button_pressed(MouseButton::Left)
}

// ------------------------------------------------------------------ screens

struct Attract {
    page: usize,
    t: f32,
    demo: Option<Box<Game>>,
    demo_pick: usize,
}

struct Menu {
    sel: usize,
    idle: f32,
}

struct Select {
    items: Vec<(String, bool)>, // name, is_builtin
    builtins: Vec<Level>,
    customs: Vec<Level>,
    sel: usize,
}

struct Initials {
    letters: [u8; 3],
    pos: usize,
    score: u32,
    stage: u32,
    t: f32,
}

enum Screen {
    Attract(Attract),
    Menu(Menu),
    Select(Select),
    Play(Box<Game>),
    Initials(Initials),
    Scores { t: f32, highlight: Option<usize> },
    HowTo { t: f32 },
    Editor(Box<Editor>),
    Test(Box<Game>, Box<Editor>),
}

const MENU: [&str; 6] = ["START GAME", "SELECT LEVEL", "LEVEL EDITOR", "HIGH SCORES", "HOW TO PLAY", "QUIT"];

fn new_attract() -> Screen {
    Screen::Attract(Attract {
        page: 0,
        t: 0.0,
        demo: None,
        demo_pick: macroquad::rand::gen_range(0, 4),
    })
}

fn title_banner(t: f32, y: f32) {
    let title = "GIRDER PANIC";
    let size = 54.0;
    let w = draw::text_width(title, size);
    let mut x = W / 2.0 - w / 2.0;
    for (i, ch) in title.chars().enumerate() {
        let s = ch.to_string();
        let wob = (t * 4.0 + i as f32 * 0.5).sin() * 3.0;
        draw::text(&s, x + 3.0, y + wob + 3.0, size, Color::new(0.3, 0.0, 0.08, 1.0));
        draw::text(&s, x, y + wob, size, if ch == ' ' { WHITE } else { draw::GIRDER });
        x += draw::text_width(&s, size);
    }
}

fn draw_scores(store: &Store, t: f32, highlight: Option<usize>) {
    draw::text_c("HALL OF FAME", W / 2.0, 120.0, 32.0, draw::HUD);
    draw::text("RANK", 110.0, 170.0, 14.0, draw::DIM);
    draw::text("NAME", 190.0, 170.0, 14.0, draw::DIM);
    draw::text("SCORE", 290.0, 170.0, 14.0, draw::DIM);
    draw::text("STAGE", 400.0, 170.0, 14.0, draw::DIM);
    let colors = [draw::HUD, WHITE, Color::new(0.3, 0.9, 1.0, 1.0), Color::new(1.0, 0.5, 0.6, 1.0)];
    for (i, e) in store.scores.iter().enumerate() {
        let y = 205.0 + i as f32 * 32.0;
        let mut c = colors[i.min(3)];
        if Some(i) == highlight && (t * 6.0).fract() < 0.5 {
            c = RED;
        }
        let rank = match i {
            0 => "1ST".to_string(),
            1 => "2ND".to_string(),
            2 => "3RD".to_string(),
            n => format!("{}TH", n + 1),
        };
        draw::text(&rank, 110.0, y, 20.0, c);
        draw::text(&e.name, 190.0, y, 20.0, c);
        draw::text(&format!("{:>7}", e.score), 280.0, y, 20.0, c);
        draw::text(&format!("{:>3}", e.stage), 410.0, y, 20.0, c);
    }
}

fn draw_howto(t: f32) {
    draw::text_c("HOW TO PLAY", W / 2.0, 90.0, 30.0, draw::HUD);
    draw::text_c("BIG BOLT HAS GRABBED PIXEL THE PUP!", W / 2.0, 122.0, 15.0, WHITE);
    let rows: [(&str, &str); 8] = [
        ("hero", "MACK  -  YOU. ARROWS/WASD MOVE, SPACE JUMPS"),
        ("boss", "BIG BOLT  -  DON'T TOUCH. THROWS BARRELS"),
        ("barrel", "BARREL  -  JUMP OVER FOR 100"),
        ("fire", "FIREBALL  -  CLIMBS LADDERS, CHASES YOU"),
        ("spring", "SPRING  -  BOUNCES, THEN DROPS"),
        ("hammer", "HAMMER  -  SMASH STUFF FOR 9 SECONDS"),
        ("rivet", "RIVET  -  WALK OVER TO PULL. GET THEM ALL"),
        ("gem", "GEM  -  BONUS POINTS"),
    ];
    for (i, (kind, txt)) in rows.iter().enumerate() {
        let y = 180.0 + i as f32 * 48.0;
        let c = vec2(80.0, y);
        match *kind {
            "hero" => draw::hero(c + vec2(0.0, 10.0), 1.0, false, t, 0.0, t),
            "boss" => {
                // a small boss would be confusing; draw his head only
                draw_rectangle(c.x - 14.0, c.y - 12.0, 28.0, 18.0, Color::new(0.55, 0.58, 0.68, 1.0));
                draw_rectangle(c.x - 10.0, c.y - 7.0, 7.0, 4.0, RED);
                draw_rectangle(c.x + 3.0, c.y - 7.0, 7.0, 4.0, RED);
            }
            "barrel" => draw::barrel(c, t * 4.0, false),
            "fire" => draw::fireball(c, t, 0.0),
            "spring" => draw::spring(c, if (t * 3.0).fract() < 0.2 { 0.1 } else { 0.0 }),
            "hammer" => draw::hammer_item(c + vec2(0.0, 30.0), t),
            "rivet" => draw::rivet(c - vec2(0.0, 4.0)),
            _ => draw::gem(c + vec2(0.0, 14.0), t),
        }
        draw::text(txt, 120.0, y + 5.0, 15.0, WHITE);
    }
    draw::text_c("FALLING MORE THAN A SHORT HOP IS FATAL. WATCH THE BONUS TIMER.", W / 2.0, 580.0, 12.0, draw::DIM);
    draw::text_c("M MUTE   F11 FULLSCREEN   P PAUSE   ESC QUIT TO MENU", W / 2.0, 602.0, 12.0, draw::DIM);
}

fn draw_title_page(t: f32, store: &Store, builtins: &[Level]) {
    // dim backdrop of the first stage
    draw::level_static(&builtins[0], t, 1.0, t);
    draw_rectangle(0.0, 0.0, W, H, Color::new(0.0, 0.0, 0.0, 0.72));
    title_banner(t, 180.0);
    draw::text_c("A BARREL-DODGING CLIMBER", W / 2.0, 220.0, 16.0, WHITE);
    draw::boss(vec2(W / 2.0 - 60.0, 360.0), if (t * 0.8).fract() < 0.3 { 0.3 } else { 0.0 }, t, false);
    draw::captive(vec2(W / 2.0 + 60.0, 360.0), t, false);
    draw::barrel(vec2(((t * 90.0) % (W + 40.0)) - 20.0, 400.0), t * 12.0, false);
    draw_line(0.0, 408.0, W, 408.0, 2.0, draw::GIRDER);
    draw::text_c(&format!("HIGH SCORE  {:06}", store.high()), W / 2.0, 460.0, 18.0, draw::HUD);
    if (t * 2.0).fract() < 0.65 {
        draw::text_c("PRESS ANY KEY", W / 2.0, 520.0, 24.0, WHITE);
    }
    draw::text_c("A RUST ARCADE GAME  -  ALL ART IS DRAWN IN CODE", W / 2.0, 610.0, 11.0, draw::DIM);
}

fn main() {
    // installed before the window/GL context is created, so start-up
    // failures (no OpenGL, no display) get logged too
    install_crash_log();
    macroquad::Window::from_config(window_conf(), game_main());
}

async fn game_main() {
    let args: Vec<String> = std::env::args().collect();
    let shot_mode = args.iter().position(|a| a == "--screenshot").map(|i| args.get(i + 1).cloned());
    let mut sounds = Sounds::load(args.iter().any(|a| a == "--mute")).await;
    let mut store = Store::open();
    let builtins = builtin_levels();
    macroquad::rand::srand((get_time() * 1e6) as u64 ^ 0x9e37_79b9);

    let mut screen = new_attract();
    let mut paused = false;
    let mut fullscreen = false;
    let mut frame: u64 = 0;
    // --screenshot <page>: render a page for a few seconds, save PNG, exit (used for testing)
    let mut shot_t = 0.0f32;
    if let Some(Some(page)) = &shot_mode {
        screen = match page.as_str() {
            "scores" => Screen::Scores { t: 0.0, highlight: None },
            "howto" => Screen::HowTo { t: 0.0 },
            "menu" => Screen::Menu(Menu { sel: 0, idle: 0.0 }),
            "initials" => Screen::Initials(Initials { letters: *b"MAC", pos: 2, score: 12300, stage: 3, t: 0.0 }),
            "select" => {
                let customs: Vec<Level> = store.custom_levels().into_iter().map(|(_, l)| l).collect();
                let mut items: Vec<(String, bool)> = builtins.iter().map(|l| (l.name.clone(), true)).collect();
                items.extend(customs.iter().map(|l| (l.name.clone(), false)));
                Screen::Select(Select { items, builtins: builtins.clone(), customs, sel: 2 })
            }
            "editor" => Screen::Editor(Box::new(Editor::new(Some(builtins[0].clone())))),
            p if p.starts_with("level") => {
                let n: usize = p[5..].parse().unwrap_or(1);
                let mut g = Game::new(builtins.clone(), n - 1, Mode::Demo, store.high());
                g.phase_t = 2.0;
                Screen::Play(Box::new(g))
            }
            p if p.starts_with("demo") => {
                let n: usize = p[4..].parse().unwrap_or(1);
                let g = Game::new(builtins.clone(), n - 1, Mode::Demo, store.high());
                Screen::Attract(Attract { page: 1, t: 0.0, demo: Some(Box::new(g)), demo_pick: n - 1 })
            }
            _ => new_attract(),
        };
    }

    loop {
        let dt = get_frame_time().min(1.0 / 30.0);
        frame += 1;
        clear_background(Color::new(0.0, 0.0, 0.02, 1.0));
        let view = setup_view();
        draw_rectangle(0.0, 0.0, W, H, BLACK);
        let mouse = world_mouse(&view);

        let typing = matches!(&screen, Screen::Initials(_))
            || matches!(&screen, Screen::Editor(_));
        if is_key_pressed(KeyCode::F11) {
            fullscreen = !fullscreen;
            set_fullscreen(fullscreen);
        }
        if !typing && is_key_pressed(KeyCode::M) {
            sounds.muted = !sounds.muted;
        }

        let mut next: Option<Screen> = None;
        let mut back_to_editor = false;
        match &mut screen {
            Screen::Attract(a) => {
                a.t += dt;
                match a.page {
                    0 => {
                        draw_title_page(a.t, &store, &builtins);
                        if a.t > 7.0 {
                            a.page = 1;
                            a.t = 0.0;
                        }
                    }
                    1 => {
                        if a.demo.is_none() {
                            // demo picks a stage the autopilot handles well
                            let picks = [0usize, 1, 4, 5];
                            a.demo_pick = (a.demo_pick + 1) % picks.len();
                            a.demo = Some(Box::new(Game::new(builtins.clone(), picks[a.demo_pick], Mode::Demo, store.high())));
                        }
                        let g = a.demo.as_mut().unwrap();
                        let inp = g.ai_input(dt);
                        g.update(dt, inp);
                        g.draw();
                        draw::panel(150.0, 590.0, 260.0, 36.0);
                        if (a.t * 2.0).fract() < 0.7 {
                            draw::text_c("DEMO  -  PRESS ANY KEY", W / 2.0, 614.0, 16.0, draw::HUD);
                        }
                        if g.finished() || a.t > 35.0 {
                            a.demo = None;
                            a.page = 2;
                            a.t = 0.0;
                        }
                    }
                    2 => {
                        draw_scores(&store, a.t, None);
                        if a.t > 7.0 {
                            a.page = 3;
                            a.t = 0.0;
                        }
                    }
                    _ => {
                        draw_howto(a.t);
                        if a.t > 9.0 {
                            a.page = 0;
                            a.t = 0.0;
                        }
                    }
                }
                if shot_mode.is_none() && any_key() {
                    if is_key_pressed(KeyCode::Escape) && a.page == 0 {
                        break;
                    }
                    sounds.play(Sfx::Blip);
                    next = Some(Screen::Menu(Menu { sel: 0, idle: 0.0 }));
                }
            }
            Screen::Menu(m) => {
                m.idle += dt;
                draw::level_static(&builtins[0], m.idle, 1.0, m.idle);
                draw_rectangle(0.0, 0.0, W, H, Color::new(0.0, 0.0, 0.0, 0.78));
                title_banner(m.idle, 130.0);
                for (i, item) in MENU.iter().enumerate() {
                    let y = 240.0 + i as f32 * 46.0;
                    let sel = i == m.sel;
                    if sel {
                        draw::barrel(vec2(150.0, y - 8.0), m.idle * 6.0, false);
                        draw::barrel(vec2(W - 150.0, y - 8.0), -m.idle * 6.0, false);
                    }
                    draw::text_c(item, W / 2.0, y, if sel { 26.0 } else { 22.0 }, if sel { draw::HUD } else { WHITE });
                }
                draw::text_c(
                    &format!("SOUND {}  (M)    F11 FULLSCREEN", if sounds.muted { "OFF" } else { "ON" }),
                    W / 2.0,
                    560.0,
                    12.0,
                    draw::DIM,
                );
                draw::text_c(&format!("DATA: {}", store.dir.display()), W / 2.0, 600.0, 10.0, draw::DIM);
                if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
                    m.sel = (m.sel + MENU.len() - 1) % MENU.len();
                    m.idle = 0.0;
                    sounds.play(Sfx::Blip);
                }
                if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
                    m.sel = (m.sel + 1) % MENU.len();
                    m.idle = 0.0;
                    sounds.play(Sfx::Blip);
                }
                // mouse hover / click
                for i in 0..MENU.len() {
                    let y = 240.0 + i as f32 * 46.0;
                    if mouse.y > y - 26.0 && mouse.y < y + 8.0 && mouse.x > 120.0 && mouse.x < W - 120.0 {
                        if mouse_delta_position() != Vec2::ZERO {
                            m.sel = i;
                        }
                        if is_mouse_button_pressed(MouseButton::Left) {
                            m.sel = i;
                        }
                    }
                }
                let activate = is_key_pressed(KeyCode::Enter)
                    || is_key_pressed(KeyCode::Space)
                    || is_key_pressed(KeyCode::KpEnter)
                    || (is_mouse_button_pressed(MouseButton::Left) && mouse.y > 214.0 && mouse.y < 240.0 + 46.0 * 6.0);
                if activate {
                    sounds.play(Sfx::Blip);
                    next = Some(match m.sel {
                        0 => Screen::Play(Box::new(Game::new(builtins.clone(), 0, Mode::Campaign, store.high()))),
                        1 => {
                            let customs: Vec<Level> = store.custom_levels().into_iter().map(|(_, l)| l).collect();
                            let mut items: Vec<(String, bool)> = builtins.iter().map(|l| (l.name.clone(), true)).collect();
                            items.extend(customs.iter().map(|l| (l.name.clone(), false)));
                            Screen::Select(Select { items, builtins: builtins.clone(), customs, sel: 0 })
                        }
                        2 => Screen::Editor(Box::new(Editor::new(None))),
                        3 => Screen::Scores { t: 0.0, highlight: None },
                        4 => Screen::HowTo { t: 0.0 },
                        _ => break,
                    });
                }
                if is_key_pressed(KeyCode::Escape) || m.idle > 25.0 {
                    next = Some(new_attract());
                }
            }
            Screen::Select(s) => {
                draw::text_c("SELECT LEVEL", W / 2.0, 70.0, 28.0, draw::HUD);
                let n = s.items.len();
                // preview of the selected level
                let lvl = if s.items[s.sel].1 { &s.builtins[s.sel] } else { &s.customs[s.sel - s.builtins.len()] };
                let pv = 0.42;
                push_preview(lvl, get_time() as f32, vec2(300.0, 110.0), pv);
                let start = s.sel.saturating_sub(14);
                for (row, (i, (name, builtin))) in s.items.iter().enumerate().skip(start).take(18).enumerate() {
                    let y = 120.0 + row as f32 * 26.0;
                    let sel = i == s.sel;
                    let label = if *builtin { format!("{:>2}. {}", i + 1, name) } else { format!(" *  {}", name) };
                    draw::text(&label, 24.0, y, if sel { 17.0 } else { 15.0 }, if sel { draw::HUD } else if *builtin { WHITE } else { Color::new(0.4, 0.9, 1.0, 1.0) });
                }
                draw::text("* = YOUR LEVELS", 24.0, 600.0, 11.0, Color::new(0.4, 0.9, 1.0, 1.0));
                draw::text_c("ENTER  PLAY FROM HERE      ESC  BACK", W / 2.0, 620.0, 12.0, draw::DIM);
                if is_key_pressed(KeyCode::Up) {
                    s.sel = (s.sel + n - 1) % n;
                }
                if is_key_pressed(KeyCode::Down) {
                    s.sel = (s.sel + 1) % n;
                }
                if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
                    let g = if s.items[s.sel].1 {
                        Game::new(s.builtins.clone(), s.sel, Mode::Campaign, store.high())
                    } else {
                        Game::new(s.customs.clone(), s.sel - s.builtins.len(), Mode::Campaign, store.high())
                    };
                    next = Some(Screen::Play(Box::new(g)));
                }
                if is_key_pressed(KeyCode::Escape) {
                    next = Some(Screen::Menu(Menu { sel: 1, idle: 0.0 }));
                }
            }
            Screen::Play(g) => {
                if is_key_pressed(KeyCode::P) || is_key_pressed(KeyCode::Pause) {
                    paused = !paused;
                }
                if shot_mode.is_some() {
                    let inp = g.ai_input(dt);
                    g.update(dt, inp);
                } else if !paused {
                    g.update(dt, Input::keyboard());
                }
                for e in g.events.drain(..) {
                    sounds.play(e);
                }
                g.draw();
                if paused {
                    draw::panel(180.0, 290.0, 200.0, 50.0);
                    draw::text_c("PAUSED", W / 2.0, 323.0, 26.0, WHITE);
                }
                if g.finished() || is_key_pressed(KeyCode::Escape) {
                    paused = false;
                    let score = g.score;
                    let stage = g.stage_number();
                    next = Some(if store.qualifies(score) {
                        Screen::Initials(Initials { letters: *b"AAA", pos: 0, score, stage, t: 0.0 })
                    } else {
                        Screen::Scores { t: 0.0, highlight: None }
                    });
                }
            }
            Screen::Initials(ini) => {
                ini.t += dt;
                draw::text_c("NEW HIGH SCORE!", W / 2.0, 160.0, 34.0, draw::HUD);
                draw::text_c(&format!("{}", ini.score), W / 2.0, 210.0, 28.0, WHITE);
                draw::text_c("ENTER YOUR INITIALS", W / 2.0, 280.0, 18.0, draw::DIM);
                for i in 0..3 {
                    let x = W / 2.0 - 60.0 + i as f32 * 60.0;
                    let c = if i == ini.pos && (ini.t * 4.0).fract() < 0.6 { draw::HUD } else { WHITE };
                    draw::text_c(&(ini.letters[i] as char).to_string(), x, 360.0, 56.0, c);
                    draw_rectangle(x - 18.0, 372.0, 36.0, 3.0, if i == ini.pos { draw::HUD } else { draw::DIM });
                }
                draw::text_c("TYPE LETTERS OR USE ARROWS, ENTER TO FINISH", W / 2.0, 440.0, 13.0, draw::DIM);
                while let Some(c) = get_char_pressed() {
                    if c.is_ascii_alphanumeric() {
                        ini.letters[ini.pos] = c.to_ascii_uppercase() as u8;
                        if ini.pos < 2 {
                            ini.pos += 1;
                        }
                        sounds.play(Sfx::Blip);
                    }
                }
                let cycle = |b: u8, d: i32| -> u8 {
                    const SET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789 ";
                    let i = SET.iter().position(|&x| x == b).unwrap_or(0) as i32;
                    SET[((i + d).rem_euclid(SET.len() as i32)) as usize]
                };
                if is_key_pressed(KeyCode::Up) {
                    ini.letters[ini.pos] = cycle(ini.letters[ini.pos], 1);
                }
                if is_key_pressed(KeyCode::Down) {
                    ini.letters[ini.pos] = cycle(ini.letters[ini.pos], -1);
                }
                if is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::Backspace) {
                    ini.pos = ini.pos.saturating_sub(1);
                }
                if is_key_pressed(KeyCode::Right) {
                    ini.pos = (ini.pos + 1).min(2);
                }
                if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) {
                    let name = String::from_utf8_lossy(&ini.letters).to_string();
                    let rank = store.insert(&name, ini.score, ini.stage);
                    sounds.play(Sfx::Win);
                    next = Some(Screen::Scores { t: 0.0, highlight: Some(rank) });
                }
            }
            Screen::Scores { t, highlight } => {
                *t += dt;
                draw_scores(&store, *t, *highlight);
                draw::text_c("PRESS ANY KEY", W / 2.0, 580.0, 14.0, draw::DIM);
                if (*t > 0.5 && any_key() && shot_mode.is_none()) || *t > 15.0 {
                    next = Some(new_attract());
                }
            }
            Screen::HowTo { t } => {
                *t += dt;
                draw_howto(*t);
                if *t > 0.3 && any_key() && shot_mode.is_none() {
                    next = Some(Screen::Menu(Menu { sel: 4, idle: 0.0 }));
                }
            }
            Screen::Editor(ed) => {
                match ed.update(dt, mouse, &store) {
                    EdAction::Exit => next = Some(Screen::Menu(Menu { sel: 2, idle: 0.0 })),
                    EdAction::Test => {
                        let g = Game::new(vec![ed.level.clone()], 0, Mode::Test, store.high());
                        let ed = std::mem::replace(ed, Box::new(Editor::new(None)));
                        next = Some(Screen::Test(Box::new(g), ed));
                    }
                    EdAction::None => {}
                }
                ed.draw();
            }
            Screen::Test(g, _) => {
                g.update(dt, Input::keyboard());
                for e in g.events.drain(..) {
                    sounds.play(e);
                }
                g.draw();
                if g.finished() || is_key_pressed(KeyCode::Escape) {
                    back_to_editor = true;
                }
            }
        }
        // drain any characters nobody consumed this frame
        while get_char_pressed().is_some() {}
        if back_to_editor {
            if let Screen::Test(_, ed) = std::mem::replace(&mut screen, new_attract()) {
                screen = Screen::Editor(ed);
            }
        }
        if let Some(n) = next {
            screen = n;
        }

        if let Some(page) = &shot_mode {
            shot_t += dt;
            let wait = if page.as_deref().map_or(false, |p| p.starts_with("demo")) { 14.0 } else { 3.0 };
            if shot_t > wait && frame > 10 {
                let mut img = get_screen_data();
                for px in img.bytes.chunks_mut(4) {
                    px[3] = 255;
                }
                img.export_png(&format!("shot_{}.png", page.clone().unwrap_or_default()));
                break;
            }
        }
        next_frame().await;
    }
}

/// Small static preview of a level, used by the level-select screen.
fn push_preview(l: &Level, t: f32, origin: Vec2, s: f32) {
    let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, W, H));
    // map the whole level into a box at `origin` with scale `s` by changing
    // the camera target/zoom so world (0..W,0..H) lands in that sub-rect.
    cam.zoom = vec2(2.0 / W * s, 2.0 / H * s);
    let centre = vec2(W / 2.0, H / 2.0);
    let box_centre = origin + vec2(W * s, H * s) / 2.0;
    cam.target = centre - (box_centre - centre) / s;
    // draw a frame first in the normal camera
    draw_rectangle_lines(origin.x - 2.0, origin.y - 2.0, W * s + 4.0, H * s + 4.0, 1.5, draw::GIRDER);
    let saved = draw::current_scale();
    // need the same viewport as the main camera
    let (sw, sh) = (screen_width(), screen_height());
    let scale = (sw / W).min(sh / H);
    let dpi = screen_dpi_scale();
    let off = vec2((sw - W * scale) / 2.0, (sh - H * scale) / 2.0);
    cam.viewport = Some(((off.x * dpi) as i32, (off.y * dpi) as i32, (W * scale * dpi) as i32, (H * scale * dpi) as i32));
    set_camera(&cam);
    draw::set_scale(saved * s);
    draw::level_static(l, t, 1.0, t);
    for r in &l.rivets {
        draw::rivet(*r);
    }
    if let Some(o) = l.oil {
        draw::oil_drum(o, t, false);
    }
    draw::boss(l.boss, 0.0, t, false);
    draw::captive(l.captive, t, false);
    draw::hero(l.player, 1.0, false, 0.0, 0.0, t);
    // restore
    let mut main = Camera2D::from_display_rect(Rect::new(0.0, 0.0, W, H));
    main.zoom.y = -main.zoom.y;
    main.viewport = cam.viewport;
    set_camera(&main);
    draw::set_scale(saved);
    draw::text(&l.name.to_uppercase(), origin.x, origin.y + H * s + 20.0, 14.0, WHITE);
    let goal = if l.goal == level::Goal::Rivets { "GOAL: PULL ALL RIVETS" } else { "GOAL: REACH THE PUP" };
    draw::text(goal, origin.x, origin.y + H * s + 38.0, 11.0, draw::DIM);
}
