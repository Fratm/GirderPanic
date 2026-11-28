//! Level data, the plain-text `.lvl` file format, and the bundled levels.
//!
//! File format (one item per line, `#` starts a comment, coordinates are in
//! the 560x640 playfield, y grows downward, object y values are the *floor*
//! they stand on and are snapped to the nearest platform below on load):
//!
//! ```text
//! name Rolling Girders
//! goal reach            # reach | rivets
//! player 110 628        # start position (feet)
//! boss 70 196
//! captive 270 112
//! oil 28 628            # optional oil drum (fireballs come out of it)
//! barrels 2.6           # seconds between barrels, 0 = none
//! fire 3                # max fireballs alive, 0 = none
//! springs 0             # seconds between springs, 0 = none
//! spring_drop 500       # x where springs drop straight down
//! flip 0                # seconds between conveyor reversals, 0 = never
//! time 5000             # starting bonus
//! plat x1 y1 x2 y2 [belt]   # girder (sloped ok); belt = conveyor speed px/s
//! ladder x top bottom [broken]
//! lift x top bottom speed cars width   # speed < 0 goes up
//! rivet x y
//! hammer x y
//! gem x y
//! ```

use macroquad::prelude::*;

pub const W: f32 = 560.0;
pub const H: f32 = 640.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    Reach,
    Rivets,
}

#[derive(Clone, Debug)]
pub struct Platform {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub belt: f32,
}

impl Platform {
    pub fn new(x1: f32, y1: f32, x2: f32, y2: f32, belt: f32) -> Self {
        if x1 <= x2 {
            Platform { x1, y1, x2, y2, belt }
        } else {
            Platform { x1: x2, y1: y2, x2: x1, y2: y1, belt }
        }
    }
    pub fn y_at(&self, x: f32) -> f32 {
        let w = self.x2 - self.x1;
        if w.abs() < 0.001 {
            return self.y1;
        }
        let t = ((x - self.x1) / w).clamp(0.0, 1.0);
        self.y1 + (self.y2 - self.y1) * t
    }
    pub fn slope(&self) -> f32 {
        (self.y2 - self.y1) / (self.x2 - self.x1).max(1.0)
    }
    pub fn covers(&self, x: f32) -> bool {
        x >= self.x1 && x <= self.x2
    }
}

#[derive(Clone, Debug)]
pub struct Ladder {
    pub x: f32,
    pub top: f32,
    pub bot: f32,
    pub broken: bool,
}

impl Ladder {
    /// Highest point the player can reach on this ladder.
    pub fn climb_min(&self) -> f32 {
        if self.broken {
            self.bot - (self.bot - self.top) * 0.4
        } else {
            self.top
        }
    }
}

#[derive(Clone, Debug)]
pub struct Lift {
    pub x: f32,
    pub top: f32,
    pub bot: f32,
    pub speed: f32,
    pub cars: u32,
    pub width: f32,
}

impl Lift {
    pub fn car_y(&self, i: u32, t: f32) -> f32 {
        let span = (self.bot - self.top).max(1.0);
        let spacing = span / self.cars.max(1) as f32;
        let off = (t * self.speed + i as f32 * spacing).rem_euclid(span);
        self.top + off
    }
}

#[derive(Clone, Debug)]
pub struct Level {
    pub name: String,
    pub goal: Goal,
    pub player: Vec2,
    pub boss: Vec2,
    pub captive: Vec2,
    pub platforms: Vec<Platform>,
    pub ladders: Vec<Ladder>,
    pub lifts: Vec<Lift>,
    pub rivets: Vec<Vec2>,
    pub hammers: Vec<Vec2>,
    pub gems: Vec<Vec2>,
    pub oil: Option<Vec2>,
    pub barrel_rate: f32,
    pub fire_max: u32,
    pub spring_rate: f32,
    pub spring_drop: f32,
    pub belt_flip: f32,
    pub time_bonus: u32,
}

impl Default for Level {
    fn default() -> Self {
        Level {
            name: "Untitled".into(),
            goal: Goal::Reach,
            player: vec2(60.0, 628.0),
            boss: vec2(80.0, 196.0),
            captive: vec2(280.0, 112.0),
            platforms: vec![Platform::new(0.0, 628.0, W, 628.0, 0.0)],
            ladders: vec![],
            lifts: vec![],
            rivets: vec![],
            hammers: vec![],
            gems: vec![],
            oil: None,
            barrel_rate: 3.0,
            fire_max: 2,
            spring_rate: 0.0,
            spring_drop: 500.0,
            belt_flip: 0.0,
            time_bonus: 5000,
        }
    }
}

fn num(tok: Option<&&str>, line: usize) -> Result<f32, String> {
    tok.ok_or(format!("line {}: missing number", line))?
        .parse::<f32>()
        .map_err(|_| format!("line {}: bad number", line))
}

impl Level {
    pub fn parse(text: &str) -> Result<Level, String> {
        let mut l = Level {
            platforms: vec![],
            ..Default::default()
        };
        for (i, raw) in text.lines().enumerate() {
            let ln = i + 1;
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let t: Vec<&str> = line.split_whitespace().collect();
            let n = |k: usize| num(t.get(k), ln);
            match t[0] {
                "name" => l.name = line[4..].trim().to_string(),
                "goal" => {
                    l.goal = match t.get(1).copied() {
                        Some("rivets") => Goal::Rivets,
                        _ => Goal::Reach,
                    }
                }
                "player" => l.player = vec2(n(1)?, n(2)?),
                "boss" => l.boss = vec2(n(1)?, n(2)?),
                "captive" => l.captive = vec2(n(1)?, n(2)?),
                "oil" => l.oil = Some(vec2(n(1)?, n(2)?)),
                "barrels" => l.barrel_rate = n(1)?,
                "fire" => l.fire_max = n(1)? as u32,
                "springs" => l.spring_rate = n(1)?,
                "spring_drop" => l.spring_drop = n(1)?,
                "flip" => l.belt_flip = n(1)?,
                "time" => l.time_bonus = n(1)? as u32,
                "plat" => {
                    let belt = if t.len() > 5 { n(5)? } else { 0.0 };
                    l.platforms.push(Platform::new(n(1)?, n(2)?, n(3)?, n(4)?, belt));
                }
                "ladder" => {
                    let (a, b) = (n(2)?, n(3)?);
                    l.ladders.push(Ladder {
                        x: n(1)?,
                        top: a.min(b),
                        bot: a.max(b),
                        broken: t.get(4) == Some(&"broken"),
                    })
                }
                "lift" => {
                    let (a, b) = (n(2)?, n(3)?);
                    l.lifts.push(Lift {
                        x: n(1)?,
                        top: a.min(b),
                        bot: a.max(b),
                        speed: n(4)?,
                        cars: (n(5)? as u32).max(1),
                        width: n(6)?,
                    })
                }
                "rivet" => l.rivets.push(vec2(n(1)?, n(2)?)),
                "hammer" => l.hammers.push(vec2(n(1)?, n(2)?)),
                "gem" => l.gems.push(vec2(n(1)?, n(2)?)),
                other => return Err(format!("line {}: unknown item '{}'", ln, other)),
            }
        }
        if l.platforms.is_empty() {
            return Err("level has no platforms".into());
        }
        l.snap_all();
        Ok(l)
    }

    /// Nearest platform surface at x that is at or below y (within `reach`).
    pub fn floor_below(&self, x: f32, y: f32, reach: f32) -> Option<f32> {
        self.platforms
            .iter()
            .filter(|p| p.covers(x))
            .map(|p| p.y_at(x))
            .filter(|&sy| sy >= y - 6.0 && sy - y <= reach)
            .min_by(|a, b| a.partial_cmp(b).unwrap())
    }

    /// Nearest platform surface at x, in either direction.
    pub fn nearest_surface(&self, x: f32, y: f32, within: f32) -> Option<f32> {
        self.platforms
            .iter()
            .filter(|p| p.covers(x))
            .map(|p| p.y_at(x))
            .filter(|&sy| (sy - y).abs() <= within)
            .min_by(|a, b| (a - y).abs().partial_cmp(&(b - y).abs()).unwrap())
    }

    /// Snap objects onto floors and ladder ends onto surfaces so hand-written
    /// files do not need exact coordinates on sloped girders.
    pub fn snap_all(&mut self) {
        let snap = |l: &Level, v: Vec2| -> Vec2 {
            match l.floor_below(v.x, v.y, 30.0) {
                Some(y) => vec2(v.x, y),
                None => v,
            }
        };
        self.player = snap(self, self.player);
        self.boss = snap(self, self.boss);
        self.captive = snap(self, self.captive);
        if let Some(o) = self.oil {
            self.oil = Some(snap(self, o));
        }
        let rv: Vec<Vec2> = self.rivets.iter().map(|&v| snap(self, v)).collect();
        let hm: Vec<Vec2> = self.hammers.iter().map(|&v| snap(self, v)).collect();
        let gm: Vec<Vec2> = self.gems.iter().map(|&v| snap(self, v)).collect();
        self.rivets = rv;
        self.hammers = hm;
        self.gems = gm;
        let mut lads = self.ladders.clone();
        for ld in lads.iter_mut() {
            if let Some(y) = self.nearest_surface(ld.x, ld.top, 14.0) {
                ld.top = y;
            }
            if let Some(y) = self.nearest_surface(ld.x, ld.bot, 14.0) {
                ld.bot = y;
            }
        }
        self.ladders = lads;
    }

    pub fn to_text(&self) -> String {
        let mut s = String::new();
        let f = |v: f32| -> String {
            if (v - v.round()).abs() < 0.05 {
                format!("{}", v.round() as i32)
            } else {
                format!("{:.1}", v)
            }
        };
        s += &format!("name {}\n", self.name);
        s += &format!(
            "goal {}\n",
            if self.goal == Goal::Rivets { "rivets" } else { "reach" }
        );
        s += &format!("player {} {}\n", f(self.player.x), f(self.player.y));
        s += &format!("boss {} {}\n", f(self.boss.x), f(self.boss.y));
        s += &format!("captive {} {}\n", f(self.captive.x), f(self.captive.y));
        if let Some(o) = self.oil {
            s += &format!("oil {} {}\n", f(o.x), f(o.y));
        }
        s += &format!("barrels {}\n", self.barrel_rate);
        s += &format!("fire {}\n", self.fire_max);
        s += &format!("springs {}\n", self.spring_rate);
        s += &format!("spring_drop {}\n", f(self.spring_drop));
        s += &format!("flip {}\n", self.belt_flip);
        s += &format!("time {}\n", self.time_bonus);
        for p in &self.platforms {
            if p.belt != 0.0 {
                s += &format!(
                    "plat {} {} {} {} {}\n",
                    f(p.x1), f(p.y1), f(p.x2), f(p.y2), f(p.belt)
                );
            } else {
                s += &format!("plat {} {} {} {}\n", f(p.x1), f(p.y1), f(p.x2), f(p.y2));
            }
        }
        for l in &self.ladders {
            s += &format!(
                "ladder {} {} {}{}\n",
                f(l.x),
                f(l.top),
                f(l.bot),
                if l.broken { " broken" } else { "" }
            );
        }
        for l in &self.lifts {
            s += &format!(
                "lift {} {} {} {} {} {}\n",
                f(l.x), f(l.top), f(l.bot), f(l.speed), l.cars, f(l.width)
            );
        }
        for v in &self.rivets {
            s += &format!("rivet {} {}\n", f(v.x), f(v.y));
        }
        for v in &self.hammers {
            s += &format!("hammer {} {}\n", f(v.x), f(v.y));
        }
        for v in &self.gems {
            s += &format!("gem {} {}\n", f(v.x), f(v.y));
        }
        s
    }

    /// Problems that make a level unplayable (used by the editor before saving).
    pub fn validate(&self) -> Result<(), String> {
        if self.platforms.is_empty() {
            return Err("needs at least one girder".into());
        }
        if self.floor_below(self.player.x, self.player.y, 4.0).is_none() {
            return Err("player start must be on a girder".into());
        }
        if self.goal == Goal::Rivets && self.rivets.is_empty() {
            return Err("rivet levels need at least one rivet".into());
        }
        Ok(())
    }
}

const BUILTIN: &[&str] = &[
    include_str!("../levels/01_rolling_girders.lvl"),
    include_str!("../levels/02_conveyor_works.lvl"),
    include_str!("../levels/03_lift_shaft.lvl"),
    include_str!("../levels/04_rivet_tower.lvl"),
    include_str!("../levels/05_steep_descent.lvl"),
    include_str!("../levels/06_belt_madness.lvl"),
    include_str!("../levels/07_triple_shaft.lvl"),
    include_str!("../levels/08_rivet_fortress.lvl"),
];

pub fn builtin_levels() -> Vec<Level> {
    BUILTIN
        .iter()
        .enumerate()
        .map(|(i, t)| Level::parse(t).unwrap_or_else(|e| panic!("built-in level {}: {}", i + 1, e)))
        .collect()
}
