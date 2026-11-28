//! Mouse-driven level editor.

use crate::draw;
use crate::level::*;
use crate::store::Store;
use macroquad::prelude::*;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Girder,
    Conveyor,
    Ladder,
    Broken,
    Lift,
    Rivet,
    Hammer,
    Gem,
    Oil,
    SpringDrop,
    Player,
    Boss,
    Captive,
}

const TOOLS: [(Tool, &str, &str); 13] = [
    (Tool::Girder, "GIRD", "1"),
    (Tool::Conveyor, "BELT", "2"),
    (Tool::Ladder, "LADR", "3"),
    (Tool::Broken, "BRKN", "4"),
    (Tool::Lift, "LIFT", "5"),
    (Tool::Rivet, "RIVT", "6"),
    (Tool::Hammer, "HAMR", "7"),
    (Tool::Gem, "GEM", "8"),
    (Tool::Oil, "OIL", "9"),
    (Tool::SpringDrop, "SPRG", "0"),
    (Tool::Player, "HERO", "P"),
    (Tool::Boss, "BOSS", "B"),
    (Tool::Captive, "PUP", "V"),
];

const TOOL_KEYS: [KeyCode; 13] = [
    KeyCode::Key1,
    KeyCode::Key2,
    KeyCode::Key3,
    KeyCode::Key4,
    KeyCode::Key5,
    KeyCode::Key6,
    KeyCode::Key7,
    KeyCode::Key8,
    KeyCode::Key9,
    KeyCode::Key0,
    KeyCode::P,
    KeyCode::B,
    KeyCode::V,
];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Plat(usize),
    Ladder(usize),
    Lift(usize),
    Rivet(usize),
    Hammer(usize),
    Gem(usize),
    Oil,
}

pub enum EdAction {
    None,
    Exit,
    Test,
}

struct Browser {
    items: Vec<(String, Level, Option<PathBuf>)>,
    sel: usize,
    confirm_delete: bool,
}

pub struct Editor {
    pub level: Level,
    tool: Tool,
    drag: Option<Vec2>,
    snap: bool,
    belt: f32,
    lift_dir: f32,
    msg: String,
    msg_t: f32,
    naming: bool,
    settings: Option<usize>,
    browser: Option<Browser>,
    help: bool,
    dirty: bool,
    confirm_exit: f32,
    undo: Vec<Level>,
    t: f32,
    mouse: Vec2,
}

fn dist_seg(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(0.001)).clamp(0.0, 1.0);
    (a + ab * t - p).length()
}

const SETTINGS: [&str; 8] = [
    "NAME",
    "GOAL",
    "BARREL INTERVAL",
    "MAX FIREBALLS",
    "SPRING INTERVAL",
    "CONVEYOR FLIP",
    "BONUS TIMER",
    "CLEAR ALL HAZARDS + GEOMETRY",
];

impl Editor {
    pub fn new(level: Option<Level>) -> Editor {
        let fresh = level.is_none();
        let mut e = Editor {
            level: level.unwrap_or_default(),
            tool: Tool::Girder,
            drag: None,
            snap: true,
            belt: 50.0,
            lift_dir: -1.0,
            msg: String::new(),
            msg_t: 0.0,
            naming: false,
            settings: None,
            browser: None,
            help: false,
            dirty: false,
            confirm_exit: 0.0,
            undo: vec![],
            t: 0.0,
            mouse: Vec2::ZERO,
        };
        if fresh {
            e.say("NEW LEVEL - PRESS F1 FOR HELP");
        }
        e
    }

    fn say(&mut self, s: &str) {
        self.msg = s.to_string();
        self.msg_t = 3.0;
    }

    fn checkpoint(&mut self) {
        self.undo.push(self.level.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.dirty = true;
    }

    fn snapped(&self, p: Vec2) -> Vec2 {
        if self.snap {
            vec2((p.x / 4.0).round() * 4.0, (p.y / 4.0).round() * 4.0)
        } else {
            p
        }
    }

    fn hit_test(&self, p: Vec2) -> Option<Hit> {
        let l = &self.level;
        let mut best: Option<(f32, Hit)> = None;
        let mut consider = |d: f32, h: Hit| {
            if d < 12.0 && best.map_or(true, |(bd, _)| d < bd) {
                best = Some((d, h));
            }
        };
        for (i, v) in l.rivets.iter().enumerate() {
            consider((*v - p).length() * 0.7, Hit::Rivet(i));
        }
        for (i, v) in l.hammers.iter().enumerate() {
            consider((*v - vec2(0.0, 30.0) - p).length() * 0.7, Hit::Hammer(i));
        }
        for (i, v) in l.gems.iter().enumerate() {
            consider((*v - vec2(0.0, 14.0) - p).length() * 0.7, Hit::Gem(i));
        }
        if let Some(o) = l.oil {
            consider((o - vec2(0.0, 11.0) - p).length() * 0.7, Hit::Oil);
        }
        for (i, ld) in l.ladders.iter().enumerate() {
            consider(dist_seg(p, vec2(ld.x, ld.top), vec2(ld.x, ld.bot)), Hit::Ladder(i));
        }
        for (i, lf) in l.lifts.iter().enumerate() {
            consider(dist_seg(p, vec2(lf.x, lf.top), vec2(lf.x, lf.bot)), Hit::Lift(i));
        }
        for (i, pl) in l.platforms.iter().enumerate() {
            let d = dist_seg(p, vec2(pl.x1, pl.y1 + 4.0), vec2(pl.x2, pl.y2 + 4.0));
            consider(d + 1.0, Hit::Plat(i));
        }
        best.map(|(_, h)| h)
    }

    fn delete(&mut self, h: Hit) {
        self.checkpoint();
        let l = &mut self.level;
        match h {
            Hit::Plat(i) => {
                l.platforms.remove(i);
            }
            Hit::Ladder(i) => {
                l.ladders.remove(i);
            }
            Hit::Lift(i) => {
                l.lifts.remove(i);
            }
            Hit::Rivet(i) => {
                l.rivets.remove(i);
            }
            Hit::Hammer(i) => {
                l.hammers.remove(i);
            }
            Hit::Gem(i) => {
                l.gems.remove(i);
            }
            Hit::Oil => l.oil = None,
        }
    }

    fn add_ladder(&mut self, p: Vec2, broken: bool) {
        let l = &self.level;
        let bot = match l.floor_below(p.x, p.y, 300.0) {
            Some(y) => y,
            None => {
                self.say("NO GIRDER BELOW THE CURSOR");
                return;
            }
        };
        let top = l
            .platforms
            .iter()
            .filter(|pl| pl.covers(p.x))
            .map(|pl| pl.y_at(p.x))
            .filter(|&y| y < bot - 16.0)
            .fold(None, |acc: Option<f32>, y| Some(acc.map_or(y, |a: f32| a.max(y))));
        match top {
            Some(top) => {
                self.checkpoint();
                self.level.ladders.push(Ladder {
                    x: p.x,
                    top,
                    bot,
                    broken,
                });
            }
            None => self.say("NEED A GIRDER ABOVE TOO"),
        }
    }

    fn place_point(&mut self, p: Vec2) {
        let floor = self.level.floor_below(p.x, p.y, 60.0);
        let on_floor = floor.map(|y| vec2(p.x, y));
        match self.tool {
            Tool::Rivet | Tool::Hammer | Tool::Gem | Tool::Oil => {
                let Some(fp) = on_floor else {
                    self.say("PLACE IT JUST ABOVE A GIRDER");
                    return;
                };
                self.checkpoint();
                match self.tool {
                    Tool::Rivet => self.level.rivets.push(fp),
                    Tool::Hammer => self.level.hammers.push(fp),
                    Tool::Gem => self.level.gems.push(fp),
                    _ => self.level.oil = Some(fp),
                }
            }
            Tool::Player | Tool::Boss | Tool::Captive => {
                let fp = on_floor.unwrap_or(p);
                self.checkpoint();
                match self.tool {
                    Tool::Player => self.level.player = fp,
                    Tool::Boss => self.level.boss = fp,
                    _ => self.level.captive = fp,
                }
            }
            Tool::SpringDrop => {
                self.checkpoint();
                self.level.spring_drop = p.x;
                if self.level.spring_rate <= 0.0 {
                    self.level.spring_rate = 2.5;
                    self.say("SPRINGS ENABLED (TAB TO CHANGE RATE)");
                }
            }
            _ => {}
        }
    }

    fn finish_drag(&mut self, a: Vec2, b: Vec2) {
        match self.tool {
            Tool::Girder | Tool::Conveyor => {
                let mut b = b;
                if self.tool == Tool::Conveyor || (b.y - a.y).abs() < 4.0 {
                    b.y = a.y;
                }
                if (b.x - a.x).abs() < 16.0 {
                    self.say("DRAG FURTHER TO MAKE A GIRDER");
                    return;
                }
                let belt = if self.tool == Tool::Conveyor { self.belt } else { 0.0 };
                self.checkpoint();
                self.level.platforms.push(Platform::new(a.x, a.y, b.x, b.y, belt));
            }
            Tool::Lift => {
                let (top, bot) = (a.y.min(b.y), a.y.max(b.y));
                if bot - top < 80.0 {
                    self.say("DRAG A TALLER SHAFT (80+ PX)");
                    return;
                }
                self.checkpoint();
                self.level.lifts.push(Lift {
                    x: a.x,
                    top,
                    bot,
                    speed: 42.0 * self.lift_dir,
                    cars: 3,
                    width: 44.0,
                });
            }
            _ => {}
        }
    }

    fn adjust_setting(&mut self, row: usize, d: f32) {
        self.checkpoint();
        let l = &mut self.level;
        match row {
            1 => {
                l.goal = if l.goal == Goal::Reach { Goal::Rivets } else { Goal::Reach };
            }
            2 => l.barrel_rate = ((l.barrel_rate + d * 0.2).max(0.0) * 10.0).round() / 10.0,
            3 => l.fire_max = (l.fire_max as i32 + d as i32).clamp(0, 12) as u32,
            4 => l.spring_rate = ((l.spring_rate + d * 0.2).max(0.0) * 10.0).round() / 10.0,
            5 => l.belt_flip = (l.belt_flip + d).max(0.0),
            6 => l.time_bonus = (l.time_bonus as i32 + d as i32 * 500).clamp(1000, 20000) as u32,
            _ => {}
        }
    }

    fn setting_value(&self, row: usize) -> String {
        let l = &self.level;
        let off = |v: f32, unit: &str| if v <= 0.0 { "OFF".to_string() } else { format!("{:.1}{}", v, unit) };
        match row {
            0 => l.name.clone(),
            1 => if l.goal == Goal::Reach { "REACH THE PUP".into() } else { "PULL ALL RIVETS".into() },
            2 => off(l.barrel_rate, " S"),
            3 => if l.fire_max == 0 { "OFF".into() } else { l.fire_max.to_string() },
            4 => off(l.spring_rate, " S"),
            5 => off(l.belt_flip, " S"),
            6 => l.time_bonus.to_string(),
            _ => "PRESS ENTER".into(),
        }
    }

    pub fn update(&mut self, dt: f32, mouse: Vec2, store: &Store) -> EdAction {
        self.t += dt;
        self.msg_t -= dt;
        self.confirm_exit -= dt;
        self.mouse = mouse;
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl)
            || is_key_down(KeyCode::LeftSuper) || is_key_down(KeyCode::RightSuper);

        // --- text entry for the level name
        if self.naming {
            while let Some(c) = get_char_pressed() {
                if (c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '\'') && self.level.name.len() < 24 {
                    self.level.name.push(c);
                    self.dirty = true;
                }
            }
            if is_key_pressed(KeyCode::Backspace) {
                self.level.name.pop();
            }
            if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Escape) {
                self.naming = false;
                if self.level.name.trim().is_empty() {
                    self.level.name = "Untitled".into();
                }
            }
            return EdAction::None;
        }

        // --- level browser
        if let Some(b) = &mut self.browser {
            let n = b.items.len();
            if is_key_pressed(KeyCode::Escape) {
                self.browser = None;
                return EdAction::None;
            }
            if n > 0 {
                if is_key_pressed(KeyCode::Up) {
                    b.sel = (b.sel + n - 1) % n;
                    b.confirm_delete = false;
                }
                if is_key_pressed(KeyCode::Down) {
                    b.sel = (b.sel + 1) % n;
                    b.confirm_delete = false;
                }
                if is_key_pressed(KeyCode::Enter) {
                    let lvl = b.items[b.sel].1.clone();
                    let builtin = b.items[b.sel].2.is_none();
                    self.browser = None;
                    self.checkpoint();
                    self.level = lvl;
                    self.dirty = false;
                    if builtin {
                        self.say("BUILT-IN LEVEL LOADED - SAVING MAKES YOUR OWN COPY");
                    } else {
                        self.say("LEVEL LOADED");
                    }
                    return EdAction::None;
                }
                if is_key_pressed(KeyCode::Delete) {
                    if let Some(path) = b.items[b.sel].2.clone() {
                        if b.confirm_delete {
                            store.delete_level(&path);
                            b.items.remove(b.sel);
                            b.sel = b.sel.min(b.items.len().saturating_sub(1));
                            b.confirm_delete = false;
                        } else {
                            b.confirm_delete = true;
                        }
                    }
                }
            }
            return EdAction::None;
        }

        // --- settings panel
        if let Some(row) = self.settings {
            let n = SETTINGS.len();
            if is_key_pressed(KeyCode::Escape) || is_key_pressed(KeyCode::Tab) {
                self.settings = None;
                return EdAction::None;
            }
            if is_key_pressed(KeyCode::Up) {
                self.settings = Some((row + n - 1) % n);
            }
            if is_key_pressed(KeyCode::Down) {
                self.settings = Some((row + 1) % n);
            }
            let row = self.settings.unwrap();
            if is_key_pressed(KeyCode::Left) {
                self.adjust_setting(row, -1.0);
            }
            if is_key_pressed(KeyCode::Right) {
                self.adjust_setting(row, 1.0);
            }
            if is_key_pressed(KeyCode::Enter) {
                match row {
                    0 => self.naming = true,
                    1 => self.adjust_setting(1, 1.0),
                    7 => {
                        self.checkpoint();
                        let keep = (self.level.name.clone(), self.level.player, self.level.boss, self.level.captive);
                        self.level = Level {
                            name: keep.0,
                            player: keep.1,
                            boss: keep.2,
                            captive: keep.3,
                            platforms: vec![],
                            ..Default::default()
                        };
                        self.say("CLEARED (CTRL+Z TO UNDO)");
                    }
                    _ => {}
                }
            }
            return EdAction::None;
        }

        // --- global editor keys
        if is_key_pressed(KeyCode::F1) {
            self.help = !self.help;
        }
        if self.help {
            if is_key_pressed(KeyCode::Escape) {
                self.help = false;
            }
            return EdAction::None;
        }
        if is_key_pressed(KeyCode::Escape) {
            if self.dirty && self.confirm_exit <= 0.0 {
                self.confirm_exit = 2.5;
                self.say("UNSAVED CHANGES - ESC AGAIN TO LEAVE");
            } else {
                return EdAction::Exit;
            }
        }
        if is_key_pressed(KeyCode::Tab) {
            self.settings = Some(0);
        }
        if ctrl && is_key_pressed(KeyCode::Z) {
            if let Some(prev) = self.undo.pop() {
                self.level = prev;
                self.say("UNDO");
            }
        }
        if ctrl && is_key_pressed(KeyCode::S) {
            match self.level.validate() {
                Err(e) => self.say(&format!("CAN'T SAVE: {}", e.to_uppercase())),
                Ok(()) => match store.save_level(&self.level) {
                    Ok(p) => {
                        self.dirty = false;
                        let f = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                        self.say(&format!("SAVED {}", f));
                    }
                    Err(e) => self.say(&format!("SAVE FAILED: {}", e)),
                },
            }
        }
        if ctrl && is_key_pressed(KeyCode::N) {
            self.checkpoint();
            self.level = Level::default();
            self.say("NEW LEVEL");
        }
        if ctrl && is_key_pressed(KeyCode::O) {
            let mut items: Vec<(String, Level, Option<PathBuf>)> = builtin_levels()
                .into_iter()
                .map(|l| (format!("{} (built-in)", l.name), l, None))
                .collect();
            for (p, l) in store.custom_levels() {
                items.push((l.name.clone(), l, Some(p)));
            }
            self.browser = Some(Browser {
                items,
                sel: 0,
                confirm_delete: false,
            });
            return EdAction::None;
        }
        if !ctrl {
            if is_key_pressed(KeyCode::T) {
                return match self.level.validate() {
                    Ok(()) => EdAction::Test,
                    Err(e) => {
                        self.say(&format!("CAN'T TEST: {}", e.to_uppercase()));
                        EdAction::None
                    }
                };
            }
            if is_key_pressed(KeyCode::Q) {
                self.snap = !self.snap;
                self.say(if self.snap { "SNAP ON" } else { "SNAP OFF" });
            }
            if is_key_pressed(KeyCode::N) {
                self.naming = true;
            }
            for (i, k) in TOOL_KEYS.iter().enumerate() {
                if is_key_pressed(*k) {
                    self.tool = TOOLS[i].0;
                    self.drag = None;
                }
            }
            if is_key_pressed(KeyCode::D) {
                // reverse hovered conveyor/lift, else flip the default
                match self.hit_test(mouse) {
                    Some(Hit::Plat(i)) if self.level.platforms[i].belt != 0.0 => {
                        self.checkpoint();
                        self.level.platforms[i].belt = -self.level.platforms[i].belt;
                    }
                    Some(Hit::Lift(i)) => {
                        self.checkpoint();
                        self.level.lifts[i].speed = -self.level.lifts[i].speed;
                    }
                    _ => {
                        self.belt = -self.belt;
                        self.lift_dir = -self.lift_dir;
                        self.say(&format!(
                            "NEW BELTS RUN {} / NEW LIFTS GO {}",
                            if self.belt > 0.0 { "RIGHT" } else { "LEFT" },
                            if self.lift_dir < 0.0 { "UP" } else { "DOWN" }
                        ));
                    }
                }
            }
            if is_key_pressed(KeyCode::Equal) || is_key_pressed(KeyCode::KpAdd) {
                self.bump_hovered(1.0);
            }
            if is_key_pressed(KeyCode::Minus) || is_key_pressed(KeyCode::KpSubtract) {
                self.bump_hovered(-1.0);
            }
        }
        if is_key_pressed(KeyCode::Delete) || is_key_pressed(KeyCode::Backspace) {
            if let Some(h) = self.hit_test(mouse) {
                self.delete(h);
            }
        }

        // --- mouse
        if mouse.y < 44.0 {
            if is_mouse_button_pressed(MouseButton::Left) {
                let i = (mouse.x / (W / TOOLS.len() as f32)) as usize;
                if mouse.y < 24.0 && i < TOOLS.len() {
                    self.tool = TOOLS[i].0;
                }
            }
            if is_mouse_button_released(MouseButton::Left) {
                self.drag = None;
            }
            return EdAction::None;
        }
        let mp = self.snapped(mouse);
        if is_mouse_button_pressed(MouseButton::Right) {
            if let Some(h) = self.hit_test(mouse) {
                self.delete(h);
            }
        }
        if is_mouse_button_pressed(MouseButton::Left) {
            match self.tool {
                Tool::Girder | Tool::Conveyor | Tool::Lift => self.drag = Some(mp),
                Tool::Ladder => self.add_ladder(mp, false),
                Tool::Broken => self.add_ladder(mp, true),
                _ => self.place_point(mp),
            }
        }
        if is_mouse_button_released(MouseButton::Left) {
            if let Some(a) = self.drag.take() {
                self.finish_drag(a, mp);
            }
        }
        EdAction::None
    }

    fn bump_hovered(&mut self, d: f32) {
        match self.hit_test(self.mouse) {
            Some(Hit::Plat(i)) if self.level.platforms[i].belt != 0.0 => {
                self.checkpoint();
                let b = &mut self.level.platforms[i].belt;
                let mag = (b.abs() + d * 10.0).clamp(10.0, 150.0);
                *b = b.signum() * mag;
                let v = *b;
                self.say(&format!("BELT SPEED {}", v.abs()));
            }
            Some(Hit::Lift(i)) => {
                self.checkpoint();
                let lf = &mut self.level.lifts[i];
                if is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift) {
                    lf.cars = (lf.cars as i32 + d as i32).clamp(1, 8) as u32;
                    let c = lf.cars;
                    self.say(&format!("LIFT CARS {}", c));
                } else {
                    let mag = (lf.speed.abs() + d * 6.0).clamp(12.0, 120.0);
                    lf.speed = lf.speed.signum() * mag;
                    let v = lf.speed.abs();
                    self.say(&format!("LIFT SPEED {}", v));
                }
            }
            _ => self.say("HOVER A CONVEYOR OR LIFT TO USE +/-"),
        }
    }

    pub fn draw(&self) {
        let l = &self.level;
        let t = self.t;
        if self.snap {
            let mut y = 48.0;
            while y < H {
                let mut x = 0.0;
                while x < W {
                    draw_rectangle(x, y, 1.0, 1.0, Color::new(0.2, 0.2, 0.3, 1.0));
                    x += 16.0;
                }
                y += 16.0;
            }
        }
        draw::level_static(l, t, 1.0, t);
        for r in &l.rivets {
            draw::rivet(*r);
        }
        if let Some(o) = l.oil {
            draw::oil_drum(o, t, false);
        }
        for h in &l.hammers {
            draw::hammer_item(*h, 0.0);
        }
        for g in &l.gems {
            draw::gem(*g, 0.0);
        }
        draw::boss(l.boss, 0.0, t, false);
        draw::captive(l.captive, t, false);
        draw::hero(l.player, 1.0, false, 0.0, 0.0, t);
        if l.spring_rate > 0.0 {
            let mut y = 50.0;
            while y < H {
                draw_line(l.spring_drop, y, l.spring_drop, y + 5.0, 1.0, Color::new(0.8, 0.8, 0.9, 0.5));
                y += 10.0;
            }
            draw::text_c("SPRING DROP", l.spring_drop, 58.0, 11.0, Color::new(0.8, 0.8, 0.9, 0.8));
        }

        // hover highlight
        if self.browser.is_none() && self.settings.is_none() && !self.help && self.mouse.y >= 44.0 {
            if let Some(h) = self.hit_test(self.mouse) {
                let c = Color::new(1.0, 1.0, 1.0, 0.8);
                match h {
                    Hit::Plat(i) => {
                        let p = &l.platforms[i];
                        draw_line(p.x1, p.y1 - 2.0, p.x2, p.y2 - 2.0, 2.0, c);
                        draw_line(p.x1, p.y1 + 10.0, p.x2, p.y2 + 10.0, 2.0, c);
                    }
                    Hit::Ladder(i) => {
                        let d = &l.ladders[i];
                        draw_rectangle_lines(d.x - 9.0, d.top, 18.0, d.bot - d.top, 2.0, c);
                    }
                    Hit::Lift(i) => {
                        let d = &l.lifts[i];
                        draw_rectangle_lines(d.x - d.width / 2.0, d.top, d.width, d.bot - d.top, 2.0, c);
                    }
                    Hit::Rivet(i) => draw_circle_lines(l.rivets[i].x, l.rivets[i].y + 4.0, 9.0, 2.0, c),
                    Hit::Hammer(i) => draw_circle_lines(l.hammers[i].x, l.hammers[i].y - 30.0, 11.0, 2.0, c),
                    Hit::Gem(i) => draw_circle_lines(l.gems[i].x, l.gems[i].y - 14.0, 10.0, 2.0, c),
                    Hit::Oil => {
                        let o = l.oil.unwrap();
                        draw_circle_lines(o.x, o.y - 11.0, 15.0, 2.0, c);
                    }
                }
            }
        }

        // drag preview
        let mp = self.snapped(self.mouse);
        if let Some(a) = self.drag {
            match self.tool {
                Tool::Girder | Tool::Conveyor => {
                    let mut b = mp;
                    if self.tool == Tool::Conveyor || (b.y - a.y).abs() < 4.0 {
                        b.y = a.y;
                    }
                    let belt = if self.tool == Tool::Conveyor { self.belt } else { 0.0 };
                    let p = Platform::new(a.x, a.y, b.x, b.y, belt);
                    draw::platform(&p, 1.0, t);
                }
                Tool::Lift => {
                    let (top, bot) = (a.y.min(mp.y), a.y.max(mp.y));
                    draw_rectangle_lines(a.x - 22.0, top, 44.0, bot - top, 1.5, ORANGE);
                }
                _ => {}
            }
        }

        // cursor
        if self.mouse.y >= 44.0 {
            draw_line(mp.x - 6.0, mp.y, mp.x + 6.0, mp.y, 1.0, WHITE);
            draw_line(mp.x, mp.y - 6.0, mp.x, mp.y + 6.0, 1.0, WHITE);
            draw::text(&format!("{},{}", mp.x as i32, mp.y as i32), mp.x + 8.0, mp.y - 6.0, 10.0, draw::DIM);
        }

        // toolbar
        draw_rectangle(0.0, 0.0, W, 44.0, Color::new(0.02, 0.02, 0.08, 0.95));
        let bw = W / TOOLS.len() as f32;
        for (i, (tool, name, key)) in TOOLS.iter().enumerate() {
            let x = i as f32 * bw;
            let sel = *tool == self.tool;
            draw_rectangle(x + 1.0, 2.0, bw - 2.0, 22.0, if sel { draw::GIRDER } else { Color::new(0.12, 0.12, 0.2, 1.0) });
            draw::text_c(name, x + bw / 2.0, 14.0, 11.0, WHITE);
            draw::text_c(key, x + bw / 2.0, 22.0, 8.0, draw::DIM);
        }
        let status = format!(
            "{}{}  |  {}  |  TAB SETTINGS  F1 HELP  T TEST  CTRL+S SAVE",
            l.name.to_uppercase(),
            if self.dirty { "*" } else { "" },
            if self.snap { "SNAP" } else { "FREE" }
        );
        draw::text(&status, 6.0, 38.0, 11.0, draw::HUD);
        if self.msg_t > 0.0 {
            let w = draw::text_width(&self.msg, 13.0) + 20.0;
            draw::panel(W / 2.0 - w / 2.0, H - 34.0, w, 24.0);
            draw::text_c(&self.msg, W / 2.0, H - 17.0, 13.0, WHITE);
        }

        if self.naming {
            draw::panel(100.0, 260.0, 360.0, 80.0);
            draw::text_c("LEVEL NAME", W / 2.0, 285.0, 14.0, draw::HUD);
            let cur = if (t * 3.0).fract() < 0.5 { "_" } else { " " };
            draw::text_c(&format!("{}{}", l.name, cur), W / 2.0, 315.0, 18.0, WHITE);
            draw::text_c("ENTER TO FINISH", W / 2.0, 333.0, 10.0, draw::DIM);
        } else if let Some(row) = self.settings {
            draw::panel(70.0, 150.0, 420.0, 300.0);
            draw::text_c("LEVEL SETTINGS", W / 2.0, 178.0, 18.0, draw::HUD);
            for (i, name) in SETTINGS.iter().enumerate() {
                let y = 212.0 + i as f32 * 26.0;
                let sel = i == row;
                if sel {
                    draw_rectangle(80.0, y - 15.0, 400.0, 22.0, Color::new(0.3, 0.05, 0.12, 1.0));
                }
                draw::text(name, 92.0, y, 13.0, if sel { WHITE } else { draw::DIM });
                let v = self.setting_value(i);
                let w = draw::text_width(&v, 13.0);
                draw::text(&v, 468.0 - w, y, 13.0, if sel { draw::HUD } else { WHITE });
            }
            draw::text_c("UP/DOWN SELECT   LEFT/RIGHT CHANGE   ENTER EDIT   TAB CLOSE", W / 2.0, 438.0, 10.0, draw::DIM);
        } else if let Some(b) = &self.browser {
            draw::panel(60.0, 90.0, 440.0, 470.0);
            draw::text_c("OPEN LEVEL", W / 2.0, 118.0, 18.0, draw::HUD);
            let start = b.sel.saturating_sub(12);
            for (row, (i, (name, _, path))) in b.items.iter().enumerate().skip(start).take(16).enumerate() {
                let y = 148.0 + row as f32 * 24.0;
                let sel = i == b.sel;
                if sel {
                    draw_rectangle(70.0, y - 15.0, 420.0, 21.0, Color::new(0.3, 0.05, 0.12, 1.0));
                }
                let col = if path.is_some() { WHITE } else { Color::new(0.7, 0.85, 1.0, 1.0) };
                draw::text(name, 84.0, y, 13.0, if sel { draw::HUD } else { col });
            }
            let hint = if b.confirm_delete { "PRESS DEL AGAIN TO DELETE THIS LEVEL" } else { "ENTER OPEN   DEL DELETE (YOUR LEVELS)   ESC CANCEL" };
            draw::text_c(hint, W / 2.0, 548.0, 11.0, if b.confirm_delete { RED } else { draw::DIM });
        } else if self.help {
            draw::panel(30.0, 60.0, 500.0, 540.0);
            draw::text_c("LEVEL EDITOR HELP", W / 2.0, 90.0, 18.0, draw::HUD);
            let lines = [
                "1 GIRDER     drag to draw (slopes ok)",
                "2 CONVEYOR   drag; D sets direction",
                "3 LADDER     click between two girders",
                "4 BROKEN     ladder you can't fully climb",
                "5 LIFT       drag a vertical shaft",
                "6 RIVET  7 HAMMER  8 GEM  9 OIL DRUM",
                "0 SPRING DROP  x where springs fall",
                "P HERO START   B BOSS   V PUP (GOAL)",
                "",
                "RIGHT CLICK / DEL   delete under cursor",
                "D        reverse hovered belt or lift",
                "+ / -    speed of hovered belt or lift",
                "SHIFT +/-  number of cars on a lift",
                "Q        toggle grid snap",
                "N        rename level",
                "TAB      settings: goal, hazards, bonus",
                "T        test play (ESC to come back)",
                "CTRL+S SAVE  CTRL+O OPEN  CTRL+N NEW",
                "CTRL+Z   undo",
                "ESC      back to menu",
            ];
            for (i, s) in lines.iter().enumerate() {
                draw::text(s, 56.0, 122.0 + i as f32 * 23.0, 13.0, WHITE);
            }
        }
    }
}
