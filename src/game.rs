//! Gameplay simulation: player physics, barrels, fireballs, springs, lifts,
//! scoring, and the attract-mode demo AI.

use crate::draw;
use crate::level::*;
use crate::sound::Sfx;
use macroquad::prelude::*;
use macroquad::rand::gen_range;

pub const GRAV: f32 = 640.0;
const WALK: f32 = 62.0;
const CLIMB: f32 = 46.0;
const JUMP_V: f32 = 200.0;
const ROLL: f32 = 95.0;
const HALF: f32 = 5.0;
const MAX_DROP: f32 = 56.0;
const HAMMER_TIME: f32 = 9.0;

#[derive(Default, Clone, Copy, Debug)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    pub jump: bool,
}

impl Input {
    pub fn keyboard() -> Input {
        Input {
            left: is_key_down(KeyCode::Left) || is_key_down(KeyCode::A),
            right: is_key_down(KeyCode::Right) || is_key_down(KeyCode::D),
            up: is_key_down(KeyCode::Up) || is_key_down(KeyCode::W),
            down: is_key_down(KeyCode::Down) || is_key_down(KeyCode::S),
            jump: is_key_pressed(KeyCode::Space)
                || is_key_pressed(KeyCode::Z)
                || is_key_pressed(KeyCode::X),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SurfKind {
    Plat(usize),
    Car(usize, u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Surf {
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
    belt: f32,
    vy: f32,
    kind: SurfKind,
}

impl Surf {
    fn y_at(&self, x: f32) -> f32 {
        let w = self.x2 - self.x1;
        if w.abs() < 0.001 {
            return self.y1;
        }
        let t = ((x - self.x1) / w).clamp(0.0, 1.0);
        self.y1 + (self.y2 - self.y1) * t
    }
    fn covers(&self, x: f32, half: f32) -> bool {
        x + half >= self.x1 && x - half <= self.x2
    }
}

fn find_ground(surfs: &[Surf], x: f32, y: f32, tol: f32) -> Option<(Surf, f32)> {
    let mut best: Option<(Surf, f32)> = None;
    for s in surfs {
        if !s.covers(x, HALF) {
            continue;
        }
        let sy = s.y_at(x);
        if (sy - y).abs() <= tol {
            if best.map_or(true, |(_, by)| (sy - y).abs() < (by - y).abs()) {
                best = Some((*s, sy));
            }
        }
    }
    best
}

fn find_landing(surfs: &[Surf], x: f32, half: f32, prev: f32, new: f32) -> Option<(Surf, f32)> {
    let mut best: Option<(Surf, f32)> = None;
    for s in surfs {
        if !s.covers(x, half) {
            continue;
        }
        let sy = s.y_at(x);
        if prev <= sy + 3.0 + s.vy.abs() * 0.05 && new >= sy {
            if best.map_or(true, |(_, by)| sy < by) {
                best = Some((*s, sy));
            }
        }
    }
    best
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PSt {
    Ground,
    Air,
    Climb,
}

#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub pos: Vec2,
    pub vel: Vec2,
    pub st: PSt,
    pub facing: f32,
    pub sup: Option<SurfKind>,
    pub apex: f32,
    pub hammer: f32,
    pub anim: f32,
    pub ladder: usize,
    step_t: f32,
}

impl Player {
    fn new(pos: Vec2) -> Player {
        Player {
            pos,
            vel: Vec2::ZERO,
            st: PSt::Ground,
            facing: 1.0,
            sup: None,
            apex: pos.y,
            hammer: 0.0,
            anim: 0.0,
            ladder: 0,
            step_t: 0.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum BSt {
    Roll(usize),
    Fall,
    Ladder(usize),
    Wild,
}

#[derive(Clone)]
struct Barrel {
    pos: Vec2,
    vel: Vec2,
    dir: f32,
    st: BSt,
    jumped: bool,
    blue: bool,
    rot: f32,
    last_ladder: Option<usize>,
    dead: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum FSt {
    Walk(usize),
    Climb(usize, bool),
    Fall,
}

#[derive(Clone)]
struct Fire {
    pos: Vec2,
    vel: Vec2,
    dir: f32,
    st: FSt,
    t: f32,
    cool: f32,
    fade: f32,
    jumped: bool,
    dead: bool,
}

#[derive(Clone)]
struct Spring {
    pos: Vec2,
    vel: Vec2,
    dropping: bool,
    squash: f32,
    jumped: bool,
}

struct Popup {
    pos: Vec2,
    text: String,
    t: f32,
}

struct Particle {
    pos: Vec2,
    vel: Vec2,
    life: f32,
    color: Color,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Intro,
    Play,
    Dying,
    Won,
    GameOver,
    /// Single-level session (editor test / attract demo) has ended.
    Done,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Campaign,
    Test,
    Demo,
}

pub struct Game {
    playlist: Vec<Level>,
    pub idx: usize,
    pub level: Level,
    pub loop_n: u32,
    pub score: u32,
    pub hiscore: u32,
    pub lives: i32,
    pub bonus: i32,
    bonus_t: f32,
    time: f32,
    clock: f32,
    pub player: Player,
    barrels: Vec<Barrel>,
    fires: Vec<Fire>,
    springs: Vec<Spring>,
    hammers: Vec<Vec2>,
    gems: Vec<Vec2>,
    rivets: Vec<Vec2>,
    popups: Vec<Popup>,
    parts: Vec<Particle>,
    barrel_t: f32,
    fire_t: f32,
    spring_t: f32,
    belt_sign: f32,
    belt_t: f32,
    boss_throw: f32,
    oil_lit: bool,
    pub phase: Phase,
    pub phase_t: f32,
    pub mode: Mode,
    pub events: Vec<Sfx>,
    extra_life: bool,
    death_reason: &'static str,
    pub levels_cleared: u32,
    won_bonus: u32,
    ai_stuck: f32,
    ai_last: Vec2,
    ai_wander: f32,
}

impl Game {
    pub fn new(playlist: Vec<Level>, start: usize, mode: Mode, hiscore: u32) -> Game {
        let level = playlist[start].clone();
        let mut g = Game {
            playlist,
            idx: start,
            level: level.clone(),
            loop_n: 0,
            score: 0,
            hiscore,
            lives: if mode == Mode::Campaign { 3 } else { 99 },
            bonus: 0,
            bonus_t: 0.0,
            time: 0.0,
            clock: 0.0,
            player: Player::new(level.player),
            barrels: vec![],
            fires: vec![],
            springs: vec![],
            hammers: vec![],
            gems: vec![],
            rivets: vec![],
            popups: vec![],
            parts: vec![],
            barrel_t: 0.0,
            fire_t: 0.0,
            spring_t: 0.0,
            belt_sign: 1.0,
            belt_t: 0.0,
            boss_throw: 0.0,
            oil_lit: false,
            phase: Phase::Intro,
            phase_t: 0.0,
            mode,
            events: vec![],
            extra_life: false,
            death_reason: "",
            levels_cleared: 0,
            won_bonus: 0,
            ai_stuck: 0.0,
            ai_last: Vec2::ZERO,
            ai_wander: 0.0,
        };
        g.reset_level(true);
        g
    }

    /// Displayed stage number (1-based, keeps counting across loops).
    pub fn stage_number(&self) -> u32 {
        self.loop_n * self.playlist.len() as u32 + self.idx as u32 + 1
    }

    fn mult(&self) -> f32 {
        1.0 + 0.15 * self.loop_n as f32
    }

    fn reset_level(&mut self, full: bool) {
        self.player = Player::new(self.level.player);
        self.barrels.clear();
        self.fires.clear();
        self.springs.clear();
        self.hammers = self.level.hammers.clone();
        self.gems = self.level.gems.clone();
        if full {
            self.rivets = self.level.rivets.clone();
        }
        self.bonus = self.level.time_bonus as i32;
        self.bonus_t = 0.0;
        self.barrel_t = 1.0;
        self.fire_t = 3.0;
        self.spring_t = 1.5;
        self.belt_sign = 1.0;
        self.belt_t = 0.0;
        self.boss_throw = 0.0;
        self.oil_lit = false;
        self.time = 0.0;
        self.phase = Phase::Intro;
        self.phase_t = 0.0;
        if self.mode == Mode::Demo {
            self.phase_t = 1.2;
        }
    }

    pub fn finished(&self) -> bool {
        (self.phase == Phase::GameOver && self.phase_t > 3.0) || self.phase == Phase::Done
    }

    fn add_score(&mut self, pts: u32, at: Vec2) {
        if self.mode == Mode::Demo {
            return;
        }
        self.score += pts;
        self.hiscore = self.hiscore.max(self.score);
        self.popups.push(Popup {
            pos: at,
            text: pts.to_string(),
            t: 1.0,
        });
        if !self.extra_life && self.score >= 10_000 && self.mode == Mode::Campaign {
            self.extra_life = true;
            self.lives += 1;
            self.popups.push(Popup {
                pos: at - vec2(0.0, 16.0),
                text: "1UP!".into(),
                t: 1.5,
            });
            self.events.push(Sfx::Pickup);
        }
    }

    fn burst(&mut self, at: Vec2, color: Color, n: usize) {
        for _ in 0..n {
            let a = gen_range(0.0, std::f32::consts::TAU);
            let s = gen_range(40.0, 150.0);
            self.parts.push(Particle {
                pos: at,
                vel: vec2(a.cos() * s, a.sin() * s - 60.0),
                life: gen_range(0.4, 0.9),
                color,
            });
        }
    }

    fn kill(&mut self, reason: &'static str) {
        if self.phase != Phase::Play {
            return;
        }
        self.phase = Phase::Dying;
        self.phase_t = 0.0;
        self.death_reason = reason;
        self.events.push(Sfx::Death);
    }

    fn surfaces(&self) -> Vec<Surf> {
        let mut v = Vec::with_capacity(self.level.platforms.len() + 8);
        for (i, p) in self.level.platforms.iter().enumerate() {
            v.push(Surf {
                x1: p.x1,
                x2: p.x2,
                y1: p.y1,
                y2: p.y2,
                belt: p.belt * self.belt_sign,
                vy: 0.0,
                kind: SurfKind::Plat(i),
            });
        }
        for (li, l) in self.level.lifts.iter().enumerate() {
            for c in 0..l.cars {
                let y = l.car_y(c, self.time);
                v.push(Surf {
                    x1: l.x - l.width / 2.0,
                    x2: l.x + l.width / 2.0,
                    y1: y,
                    y2: y,
                    belt: 0.0,
                    vy: l.speed,
                    kind: SurfKind::Car(li, c),
                });
            }
        }
        v
    }

    fn plat_surfs(&self) -> Vec<Surf> {
        self.surfaces()
            .into_iter()
            .filter(|s| matches!(s.kind, SurfKind::Plat(_)))
            .collect()
    }

    pub fn update(&mut self, dt: f32, inp: Input) {
        self.events.clear();
        self.clock += dt;
        self.phase_t += dt;
        self.boss_throw = (self.boss_throw - dt).max(0.0);
        match self.phase {
            Phase::Intro => {
                if self.phase_t > 2.0 {
                    self.phase = Phase::Play;
                    self.phase_t = 0.0;
                    if self.mode != Mode::Demo {
                        self.events.push(Sfx::Start);
                    }
                }
            }
            Phase::Play => self.update_play(dt, inp),
            Phase::Dying => {
                if self.phase_t > 2.4 {
                    match self.mode {
                        Mode::Demo => self.phase = Phase::Done,
                        Mode::Test => self.reset_level(false),
                        Mode::Campaign => {
                            self.lives -= 1;
                            if self.lives <= 0 {
                                self.phase = Phase::GameOver;
                                self.phase_t = 0.0;
                            } else {
                                self.reset_level(false);
                            }
                        }
                    }
                }
            }
            Phase::Won => {
                if self.phase_t > 3.2 {
                    match self.mode {
                        Mode::Campaign => {
                            self.idx += 1;
                            if self.idx >= self.playlist.len() {
                                self.idx = 0;
                                self.loop_n += 1;
                            }
                            self.level = self.playlist[self.idx].clone();
                            self.reset_level(true);
                        }
                        _ => self.phase = Phase::Done,
                    }
                }
            }
            Phase::GameOver | Phase::Done => {}
        }
        // cosmetic stuff keeps running in every phase
        for p in self.popups.iter_mut() {
            p.t -= dt;
            p.pos.y -= 20.0 * dt;
        }
        self.popups.retain(|p| p.t > 0.0);
        for p in self.parts.iter_mut() {
            p.life -= dt;
            p.vel.y += GRAV * 0.5 * dt;
            p.pos += p.vel * dt;
        }
        self.parts.retain(|p| p.life > 0.0);
    }

    fn update_play(&mut self, dt: f32, inp: Input) {
        self.time += dt;
        self.bonus_t += dt;
        if self.bonus_t >= 1.6 {
            self.bonus_t -= 1.6;
            self.bonus -= 100;
            if self.bonus <= 0 {
                self.bonus = 0;
                self.kill("OUT OF TIME");
            }
        }
        if self.level.belt_flip > 0.0 {
            self.belt_t += dt;
            if self.belt_t >= self.level.belt_flip {
                self.belt_t = 0.0;
                self.belt_sign = -self.belt_sign;
            }
        }
        let surfs = self.surfaces();
        self.update_player(dt, inp, &surfs);
        self.spawn_hazards(dt);
        self.update_barrels(dt);
        self.update_fires(dt);
        self.update_springs(dt);
        self.collisions();
        self.pickups();
        self.check_win();
    }

    fn ladder_up_at(&self, x: f32, y: f32) -> Option<usize> {
        self.level.ladders.iter().position(|l| {
            (x - l.x).abs() < 7.0 && y > l.climb_min() + 1.0 && y <= l.bot + 3.0
        })
    }

    fn ladder_down_at(&self, x: f32, y: f32) -> Option<usize> {
        self.level
            .ladders
            .iter()
            .position(|l| !l.broken && (x - l.x).abs() < 7.0 && (y - l.top).abs() < 4.0)
    }

    fn update_player(&mut self, dt: f32, inp: Input, surfs: &[Surf]) {
        let mut p = self.player;
        let dir = (inp.right as i32 - inp.left as i32) as f32;
        if p.hammer > 0.0 {
            p.hammer = (p.hammer - dt).max(0.0);
        }
        let mut moving = false;
        let mut kill: Option<&'static str> = None;
        match p.st {
            PSt::Ground => {
                let cur = p.sup.and_then(|k| surfs.iter().find(|s| s.kind == k).copied());
                if let Some(s) = cur {
                    if let SurfKind::Car(..) = s.kind {
                        let sy = s.y1;
                        if (sy - p.pos.y).abs() > 8.0 {
                            if s.vy < 0.0 {
                                kill = Some("CRUSHED");
                            } else {
                                p.st = PSt::Air;
                                p.vel = Vec2::ZERO;
                                p.apex = p.pos.y;
                                p.sup = None;
                            }
                        } else {
                            p.pos.y = sy;
                        }
                    }
                }
                if p.st == PSt::Ground && kill.is_none() {
                    let mut started_climb = false;
                    if p.hammer <= 0.0 {
                        if inp.up {
                            if let Some(li) = self.ladder_up_at(p.pos.x, p.pos.y) {
                                p.st = PSt::Climb;
                                p.ladder = li;
                                p.pos.x = self.level.ladders[li].x;
                                p.sup = None;
                                started_climb = true;
                            }
                        } else if inp.down {
                            if let Some(li) = self.ladder_down_at(p.pos.x, p.pos.y) {
                                p.st = PSt::Climb;
                                p.ladder = li;
                                p.pos.x = self.level.ladders[li].x;
                                p.pos.y += 1.0;
                                p.sup = None;
                                started_climb = true;
                            }
                        }
                    }
                    if !started_climb {
                        if inp.jump && p.hammer <= 0.0 {
                            p.st = PSt::Air;
                            p.vel = vec2(dir * WALK, -JUMP_V);
                            p.apex = p.pos.y;
                            p.sup = None;
                            if dir != 0.0 {
                                p.facing = dir;
                            }
                            self.events.push(Sfx::Jump);
                        } else {
                            let belt = cur.map(|s| s.belt).unwrap_or(0.0);
                            if dir != 0.0 {
                                p.facing = dir;
                                moving = true;
                            }
                            let nx = (p.pos.x + (dir * WALK + belt) * dt).clamp(6.0, W - 6.0);
                            match find_ground(surfs, nx, p.pos.y, 10.0) {
                                Some((s, sy)) => {
                                    p.pos.x = nx;
                                    p.pos.y = sy;
                                    p.sup = Some(s.kind);
                                }
                                None => {
                                    p.pos.x = nx;
                                    p.st = PSt::Air;
                                    p.vel = vec2(dir * WALK * 0.6, 0.0);
                                    p.apex = p.pos.y;
                                    p.sup = None;
                                }
                            }
                        }
                    }
                }
            }
            PSt::Climb => {
                let lad = self.level.ladders[p.ladder].clone();
                let vy = (inp.down as i32 - inp.up as i32) as f32;
                moving = vy != 0.0;
                p.pos.y += vy * CLIMB * dt;
                let minimum = lad.climb_min();
                if p.pos.y <= lad.top && !lad.broken {
                    p.pos.y = lad.top;
                    if let Some((s, sy)) = find_ground(surfs, p.pos.x, lad.top, 6.0) {
                        p.st = PSt::Ground;
                        p.pos.y = sy;
                        p.sup = Some(s.kind);
                    }
                } else if p.pos.y < minimum {
                    p.pos.y = minimum;
                }
                if p.pos.y >= lad.bot {
                    p.pos.y = lad.bot;
                    if let Some((s, sy)) = find_ground(surfs, p.pos.x, lad.bot, 6.0) {
                        p.st = PSt::Ground;
                        p.pos.y = sy;
                        p.sup = Some(s.kind);
                    }
                }
            }
            PSt::Air => {
                let prev = p.pos.y;
                p.vel.y = (p.vel.y + GRAV * dt).min(500.0);
                p.pos += p.vel * dt;
                if p.pos.x < 6.0 || p.pos.x > W - 6.0 {
                    p.pos.x = p.pos.x.clamp(6.0, W - 6.0);
                    p.vel.x = -p.vel.x * 0.5;
                }
                p.apex = p.apex.min(p.pos.y);
                if p.vel.y > 0.0 {
                    if let Some((s, sy)) = find_landing(surfs, p.pos.x, HALF, prev, p.pos.y) {
                        let drop = sy - p.apex;
                        p.pos.y = sy;
                        p.st = PSt::Ground;
                        p.sup = Some(s.kind);
                        p.vel = Vec2::ZERO;
                        if drop > MAX_DROP {
                            kill = Some("FELL TOO FAR");
                        }
                    }
                }
                if p.pos.y > H + 30.0 {
                    kill = Some("FELL");
                }
            }
        }
        if moving {
            p.anim += dt;
            p.step_t += dt;
            if p.step_t > 0.16 {
                p.step_t = 0.0;
                self.events.push(Sfx::Step);
            }
        }
        self.player = p;
        if let Some(r) = kill {
            self.kill(r);
        }
    }

    fn boss_dir(&self) -> f32 {
        if self.level.boss.x < W / 2.0 {
            1.0
        } else {
            -1.0
        }
    }

    fn spawn_hazards(&mut self, dt: f32) {
        let m = self.mult();
        if self.level.barrel_rate > 0.0 {
            self.barrel_t -= dt;
            if self.barrel_t <= 0.0 {
                self.barrel_t = self.level.barrel_rate / m * gen_range(0.7, 1.3);
                self.throw_barrel();
            }
        }
        if self.level.fire_max > 0 {
            self.fire_t -= dt;
            if self.fire_t <= 0.0 {
                self.fire_t = 6.0 / m * gen_range(0.7, 1.3);
                if (self.fires.len() as u32) < self.level.fire_max {
                    if self.level.oil.is_some() {
                        self.spawn_fire_from_oil();
                    } else {
                        self.spawn_fire_random();
                    }
                }
            }
        }
        if self.level.spring_rate > 0.0 {
            self.spring_t -= dt;
            if self.spring_t <= 0.0 {
                self.spring_t = self.level.spring_rate / m * gen_range(0.8, 1.2);
                let d = (self.level.spring_drop - self.level.boss.x).signum();
                self.springs.push(Spring {
                    pos: self.level.boss + vec2(d * 30.0, -4.0),
                    vel: vec2(d * 100.0 * m, -150.0),
                    dropping: false,
                    squash: 0.0,
                    jumped: false,
                });
                self.boss_throw = 0.4;
            }
        }
    }

    fn throw_barrel(&mut self) {
        let d = self.boss_dir();
        let bx = self.level.boss.x + d * 26.0;
        let by = self.level.boss.y;
        self.boss_throw = 0.5;
        self.events.push(Sfx::Throw);
        let wild = gen_range(0.0, 1.0) < 0.08 + 0.04 * self.loop_n as f32;
        let blue = self.level.oil.is_some() && gen_range(0.0, 1.0) < 0.2;
        if wild {
            self.barrels.push(Barrel {
                pos: vec2(self.level.boss.x, by - 30.0),
                vel: vec2(0.0, 0.0),
                dir: d,
                st: BSt::Wild,
                jumped: false,
                blue,
                rot: 0.0,
                last_ladder: None,
                dead: false,
            });
            return;
        }
        let pi = self
            .level
            .platforms
            .iter()
            .enumerate()
            .filter(|(_, p)| p.covers(bx) && (p.y_at(bx) - by).abs() < 12.0)
            .map(|(i, _)| i)
            .next();
        let (st, y) = match pi {
            Some(i) => (BSt::Roll(i), self.level.platforms[i].y_at(bx)),
            None => (BSt::Fall, by),
        };
        self.barrels.push(Barrel {
            pos: vec2(bx, y),
            vel: vec2(d * 40.0, 0.0),
            dir: d,
            st,
            jumped: false,
            blue,
            rot: 0.0,
            last_ladder: None,
            dead: false,
        });
    }

    fn spawn_fire_from_oil(&mut self) {
        if let Some(o) = self.level.oil {
            let d = if gen_range(0, 2) == 0 { -1.0 } else { 1.0 };
            self.fires.push(Fire {
                pos: o - vec2(0.0, 22.0),
                vel: vec2(d * 40.0, -170.0),
                dir: d,
                st: FSt::Fall,
                t: 1.0,
                cool: 0.0,
                fade: 0.3,
                jumped: false,
                dead: false,
            });
            self.oil_lit = true;
            self.burst(o - vec2(0.0, 24.0), ORANGE, 10);
        }
    }

    fn spawn_fire_random(&mut self) {
        let px = self.player.pos;
        let cap = self.level.captive;
        for _ in 0..20 {
            let i = gen_range(0, self.level.platforms.len());
            let p = &self.level.platforms[i];
            if p.covers(cap.x) && (p.y_at(cap.x) - cap.y).abs() < 4.0 {
                continue;
            }
            if p.x2 - p.x1 < 40.0 {
                continue;
            }
            let x = gen_range(p.x1 + 10.0, p.x2 - 10.0);
            let y = p.y_at(x);
            if (vec2(x, y) - px).length() < 160.0 || y > H - 20.0 {
                continue;
            }
            self.fires.push(Fire {
                pos: vec2(x, y),
                vel: Vec2::ZERO,
                dir: if x < px.x { 1.0 } else { -1.0 },
                st: FSt::Walk(i),
                t: 1.0,
                cool: 0.0,
                fade: 1.2,
                jumped: false,
                dead: false,
            });
            return;
        }
    }

    fn update_barrels(&mut self, dt: f32) {
        let m = self.mult();
        let surfs = self.plat_surfs();
        let mut new_fires = 0;
        let px = self.player.pos.x;
        let loop_n = self.loop_n as f32;
        let t = self.time;
        let oil = self.level.oil;
        for b in self.barrels.iter_mut() {
            match b.st {
                BSt::Roll(pi) => {
                    let pl = &self.level.platforms[pi];
                    let sl = pl.slope();
                    if sl > 0.004 {
                        b.dir = 1.0;
                    } else if sl < -0.004 {
                        b.dir = -1.0;
                    }
                    let vx = b.dir * ROLL * m + pl.belt * self.belt_sign;
                    b.pos.x += vx * dt;
                    b.rot += vx * dt / 7.0;
                    if b.pos.x < pl.x1 || b.pos.x > pl.x2 {
                        b.st = BSt::Fall;
                        b.vel = vec2(vx.signum() * 50.0, 0.0);
                    } else {
                        b.pos.y = pl.y_at(b.pos.x);
                        for (li, l) in self.level.ladders.iter().enumerate() {
                            if Some(li) != b.last_ladder
                                && (b.pos.x - l.x).abs() < 3.0
                                && (b.pos.y - l.top).abs() < 4.0
                            {
                                b.last_ladder = Some(li);
                                // smarter barrels like to drop toward the player
                                let toward = (px - l.x).abs() < 120.0;
                                let chance = 0.22 + 0.05 * loop_n + if toward { 0.15 } else { 0.0 };
                                if gen_range(0.0, 1.0) < chance {
                                    b.st = BSt::Ladder(li);
                                    b.pos.x = l.x;
                                }
                                break;
                            }
                        }
                    }
                }
                BSt::Ladder(li) => {
                    let l = &self.level.ladders[li];
                    b.pos.y += 70.0 * m * dt;
                    b.rot += dt * 3.0;
                    if b.pos.y >= l.bot {
                        b.pos.y = l.bot;
                        b.dir = -b.dir;
                        match find_ground(&surfs, b.pos.x, l.bot, 4.0) {
                            Some((s, _)) => {
                                if let SurfKind::Plat(i) = s.kind {
                                    b.st = BSt::Roll(i);
                                }
                            }
                            None => {
                                b.st = BSt::Fall;
                                b.vel = Vec2::ZERO;
                            }
                        }
                    }
                }
                BSt::Fall => {
                    let prev = b.pos.y;
                    b.vel.y = (b.vel.y + GRAV * dt).min(450.0);
                    b.pos += b.vel * dt;
                    b.rot += b.vel.x * dt / 7.0;
                    if b.vel.y > 0.0 {
                        if let Some((s, sy)) = find_landing(&surfs, b.pos.x, 0.0, prev, b.pos.y) {
                            if let SurfKind::Plat(i) = s.kind {
                                b.pos.y = sy;
                                b.st = BSt::Roll(i);
                                b.vel = Vec2::ZERO;
                                if self.level.platforms[i].slope().abs() < 0.004 {
                                    b.dir = -b.dir;
                                }
                            }
                        }
                    }
                }
                BSt::Wild => {
                    b.vel.y = 120.0 * m;
                    b.vel.x = (t * 3.0 + b.dir).sin() * 70.0;
                    b.pos += b.vel * dt;
                    b.rot += dt * 8.0;
                }
            }
            if b.pos.y > H + 20.0 || b.pos.x < -20.0 || b.pos.x > W + 20.0 {
                b.dead = true;
            }
            if let Some(o) = oil {
                if (b.pos - o).length() < 16.0 && b.st != BSt::Wild {
                    b.dead = true;
                    if b.blue || gen_range(0.0, 1.0) < 0.5 {
                        new_fires += 1;
                    }
                }
            }
        }
        self.barrels.retain(|b| !b.dead);
        for _ in 0..new_fires {
            if (self.fires.len() as u32) < self.level.fire_max {
                self.spawn_fire_from_oil();
            }
        }
    }

    fn update_fires(&mut self, dt: f32) {
        let m = self.mult();
        let surfs = self.plat_surfs();
        let pp = self.player.pos;
        for f in self.fires.iter_mut() {
            f.fade = (f.fade - dt).max(0.0);
            f.cool = (f.cool - dt).max(0.0);
            let speed = 34.0 * m;
            match f.st {
                FSt::Walk(pi) => {
                    let pl = &self.level.platforms[pi];
                    f.t -= dt;
                    if f.t <= 0.0 {
                        f.t = gen_range(0.8, 2.5);
                        f.dir = if gen_range(0.0, 1.0) < 0.6 {
                            (pp.x - f.pos.x).signum()
                        } else if gen_range(0, 2) == 0 {
                            -1.0
                        } else {
                            1.0
                        };
                        if f.dir == 0.0 {
                            f.dir = 1.0;
                        }
                    }
                    f.pos.x += f.dir * speed * dt;
                    if f.pos.x < pl.x1 + 3.0 {
                        f.pos.x = pl.x1 + 3.0;
                        f.dir = 1.0;
                    }
                    if f.pos.x > pl.x2 - 3.0 {
                        f.pos.x = pl.x2 - 3.0;
                        f.dir = -1.0;
                    }
                    f.pos.y = pl.y_at(f.pos.x);
                    if f.cool <= 0.0 {
                        for (li, l) in self.level.ladders.iter().enumerate() {
                            if (f.pos.x - l.x).abs() < 1.5 {
                                let player_above = pp.y < f.pos.y - 20.0;
                                let player_below = pp.y > f.pos.y + 20.0;
                                if (f.pos.y - l.bot).abs() < 3.0 && !l.broken {
                                    let c = if player_above { 0.6 } else { 0.2 };
                                    if gen_range(0.0, 1.0) < c {
                                        f.st = FSt::Climb(li, true);
                                        f.pos.x = l.x;
                                    }
                                } else if (f.pos.y - l.top).abs() < 3.0 && !l.broken {
                                    let c = if player_below { 0.6 } else { 0.2 };
                                    if gen_range(0.0, 1.0) < c {
                                        f.st = FSt::Climb(li, false);
                                        f.pos.x = l.x;
                                    }
                                }
                                f.cool = 0.6;
                                break;
                            }
                        }
                    }
                }
                FSt::Climb(li, up) => {
                    let l = &self.level.ladders[li];
                    let target = if up { l.top } else { l.bot };
                    f.pos.y += if up { -30.0 } else { 30.0 } * m * dt;
                    let arrived = if up { f.pos.y <= target } else { f.pos.y >= target };
                    if arrived {
                        f.pos.y = target;
                        f.cool = 0.8;
                        match find_ground(&surfs, f.pos.x, target, 4.0) {
                            Some((s, _)) => {
                                if let SurfKind::Plat(i) = s.kind {
                                    f.st = FSt::Walk(i);
                                }
                            }
                            None => f.st = FSt::Fall,
                        }
                    }
                }
                FSt::Fall => {
                    let prev = f.pos.y;
                    f.vel.y = (f.vel.y + GRAV * dt).min(400.0);
                    f.pos += f.vel * dt;
                    f.pos.x = f.pos.x.clamp(4.0, W - 4.0);
                    if f.vel.y > 0.0 {
                        if let Some((s, sy)) = find_landing(&surfs, f.pos.x, 0.0, prev, f.pos.y) {
                            if let SurfKind::Plat(i) = s.kind {
                                f.pos.y = sy;
                                f.st = FSt::Walk(i);
                                f.vel = Vec2::ZERO;
                            }
                        }
                    }
                    if f.pos.y > H + 20.0 {
                        f.dead = true;
                    }
                }
            }
        }
        self.fires.retain(|f| !f.dead);
    }

    fn update_springs(&mut self, dt: f32) {
        let surfs = self.plat_surfs();
        let drop = self.level.spring_drop;
        let mut boing = false;
        for s in self.springs.iter_mut() {
            s.squash = (s.squash - dt).max(0.0);
            if !s.dropping {
                let prev = s.pos.y;
                s.vel.y = (s.vel.y + GRAV * dt).min(400.0);
                s.pos += s.vel * dt;
                if s.vel.y > 0.0 {
                    if let Some((_, sy)) = find_landing(&surfs, s.pos.x, 0.0, prev, s.pos.y) {
                        s.pos.y = sy;
                        s.vel.y = -230.0;
                        s.squash = 0.1;
                        boing = true;
                    }
                }
                let d = s.vel.x.signum();
                if (d > 0.0 && s.pos.x >= drop) || (d < 0.0 && s.pos.x <= drop) {
                    s.dropping = true;
                    s.vel.x = 0.0;
                    s.vel.y = s.vel.y.max(0.0);
                }
            } else {
                s.vel.y = (s.vel.y + GRAV * 0.7 * dt).min(320.0);
                s.pos += s.vel * dt;
            }
        }
        if boing && self.springs.len() < 4 {
            self.events.push(Sfx::Boing);
        }
        self.springs
            .retain(|s| s.pos.y < H + 30.0 && s.pos.x > -30.0 && s.pos.x < W + 30.0);
    }

    fn body(&self) -> Rect {
        let p = self.player.pos;
        Rect::new(p.x - 5.0, p.y - 19.0, 10.0, 18.0)
    }

    fn hammer_zone(&self) -> Option<Vec2> {
        let p = &self.player;
        if p.hammer <= 0.0 {
            return None;
        }
        Some(vec2(p.pos.x + p.facing * 12.0, p.pos.y - 16.0))
    }

    fn collisions(&mut self) {
        if self.phase != Phase::Play {
            return;
        }
        let body = self.body();
        let hz = self.hammer_zone();
        let pp = self.player.pos;
        let airborne = self.player.st == PSt::Air;
        let hit = |c: Vec2, r: f32| -> bool {
            let cx = c.x.clamp(body.x, body.x + body.w);
            let cy = c.y.clamp(body.y, body.y + body.h);
            (vec2(cx, cy) - c).length() < r
        };
        let mut smashed: Vec<(Vec2, u32)> = vec![];
        let mut jumped: Vec<Vec2> = vec![];
        let mut dead: Option<&'static str> = None;
        for b in self.barrels.iter_mut() {
            let c = b.pos - vec2(0.0, 7.0);
            if let Some(h) = hz {
                if (c - h).length() < 18.0 {
                    b.dead = true;
                    smashed.push((c, if b.blue { 500 } else { 300 }));
                    continue;
                }
            }
            if hit(c, 5.5) {
                dead = Some("HIT BY A BARREL");
            } else if airborne && !b.jumped && (c.x - pp.x).abs() < 10.0 && c.y > pp.y && c.y - pp.y < 46.0 {
                b.jumped = true;
                jumped.push(c);
            }
        }
        for f in self.fires.iter_mut() {
            let c = f.pos - vec2(0.0, 7.0);
            if f.fade > 0.0 {
                continue;
            }
            if let Some(h) = hz {
                if (c - h).length() < 18.0 {
                    f.dead = true;
                    smashed.push((c, 500));
                    continue;
                }
            }
            if hit(c, 5.5) {
                dead = Some("BURNED");
            } else if airborne && !f.jumped && (c.x - pp.x).abs() < 10.0 && c.y > pp.y && c.y - pp.y < 46.0 {
                f.jumped = true;
                jumped.push(c);
            }
        }
        for s in self.springs.iter_mut() {
            let c = s.pos - vec2(0.0, 8.0);
            if hit(c, 7.0) {
                dead = Some("SPRUNG");
            } else if airborne && !s.jumped && (c.x - pp.x).abs() < 10.0 && c.y > pp.y && c.y - pp.y < 46.0 {
                s.jumped = true;
                jumped.push(c);
            }
        }
        // touching the robot is a bad idea
        let bossr = Rect::new(self.level.boss.x - 20.0, self.level.boss.y - 60.0, 40.0, 60.0);
        if bossr.overlaps(&body) {
            dead = Some("ZAPPED BY BIG BOLT");
        }
        self.barrels.retain(|b| !b.dead);
        self.fires.retain(|f| !f.dead);
        for (c, pts) in smashed {
            self.add_score(pts, c);
            self.burst(c, Color::new(1.0, 0.8, 0.3, 1.0), 14);
            self.events.push(Sfx::Smash);
        }
        for c in jumped {
            self.add_score(100, c - vec2(0.0, 10.0));
            self.events.push(Sfx::Score);
        }
        if let Some(r) = dead {
            self.kill(r);
        }
    }

    fn pickups(&mut self) {
        if self.phase != Phase::Play {
            return;
        }
        let body = self.body();
        let p = self.player;
        if p.hammer <= 0.0 {
            if let Some(i) = self
                .hammers
                .iter()
                .position(|h| Rect::new(h.x - 7.0, h.y - 36.0, 14.0, 14.0).overlaps(&body))
            {
                self.hammers.remove(i);
                self.player.hammer = HAMMER_TIME;
                self.events.push(Sfx::Pickup);
            }
        }
        if let Some(i) = self
            .gems
            .iter()
            .position(|g| Rect::new(g.x - 7.0, g.y - 22.0, 14.0, 16.0).overlaps(&body))
        {
            let g = self.gems.remove(i);
            let pts = 300 + 250 * (self.idx as u32 % 3);
            self.add_score(pts, g - vec2(0.0, 20.0));
            self.events.push(Sfx::Pickup);
        }
        if p.st == PSt::Ground {
            if let Some(i) = self
                .rivets
                .iter()
                .position(|r| (r.x - p.pos.x).abs() < 7.0 && (r.y - p.pos.y).abs() < 5.0)
            {
                let r = self.rivets.remove(i);
                self.add_score(100, r - vec2(0.0, 12.0));
                self.burst(r, YELLOW, 8);
                self.events.push(Sfx::Rivet);
            }
        }
    }

    fn check_win(&mut self) {
        if self.phase != Phase::Play {
            return;
        }
        let p = self.player;
        let won = match self.level.goal {
            Goal::Reach => {
                p.st == PSt::Ground
                    && (p.pos.x - self.level.captive.x).abs() < 40.0
                    && (p.pos.y - self.level.captive.y).abs() < 8.0
            }
            Goal::Rivets => self.rivets.is_empty(),
        };
        if won {
            self.phase = Phase::Won;
            self.phase_t = 0.0;
            self.levels_cleared += 1;
            let b = self.bonus.max(0) as u32;
            self.won_bonus = b;
            self.add_score(b, p.pos - vec2(0.0, 30.0));
            self.events.push(Sfx::Win);
            self.barrels.clear();
            self.fires.clear();
            self.springs.clear();
        }
    }

    // ------------------------------------------------------------------ AI

    /// Simple autopilot used by the attract-mode demo.
    pub fn ai_input(&mut self, dt: f32) -> Input {
        let mut inp = Input::default();
        let p = self.player;
        if self.phase != Phase::Play {
            return inp;
        }
        if (p.pos - self.ai_last).length() < 0.5 {
            self.ai_stuck += dt;
        } else {
            self.ai_stuck = 0.0;
        }
        self.ai_last = p.pos;
        match p.st {
            PSt::Climb => {
                let l = &self.level.ladders[p.ladder];
                if l.broken {
                    inp.down = true;
                } else {
                    inp.up = true;
                }
            }
            PSt::Air => {}
            PSt::Ground => {
                // dodge: jump anything coming at us on our level
                let threats = self
                    .barrels
                    .iter()
                    .map(|b| (b.pos, b.dir))
                    .chain(self.fires.iter().filter(|f| f.fade <= 0.0).map(|f| (f.pos, f.dir)));
                for (pos, dir) in threats {
                    let dx = pos.x - p.pos.x;
                    if (pos.y - p.pos.y).abs() < 10.0 && dx.abs() < 34.0 && dx.abs() > 14.0 && dx.signum() != dir.signum() {
                        inp.jump = true;
                    }
                }
                let plat = match p.sup {
                    Some(SurfKind::Plat(i)) => Some(i),
                    _ => None,
                };
                let mut target: Option<f32> = None;
                if let Some(pi) = plat {
                    let pl = &self.level.platforms[pi];
                    // rivets on this floor first
                    if self.level.goal == Goal::Rivets {
                        target = self
                            .rivets
                            .iter()
                            .filter(|r| pl.covers(r.x) && (pl.y_at(r.x) - r.y).abs() < 3.0)
                            .map(|r| r.x)
                            .min_by(|a, b| (a - p.pos.x).abs().partial_cmp(&(b - p.pos.x).abs()).unwrap());
                    }
                    if target.is_none() && self.level.goal == Goal::Reach
                        && pl.covers(self.level.captive.x)
                        && (pl.y_at(self.level.captive.x) - self.level.captive.y).abs() < 4.0
                    {
                        target = Some(self.level.captive.x);
                    }
                    if target.is_none() {
                        target = self
                            .level
                            .ladders
                            .iter()
                            .filter(|l| !l.broken && pl.covers(l.x) && (pl.y_at(l.x) - l.bot).abs() < 3.0)
                            .map(|l| l.x)
                            .min_by(|a, b| (a - p.pos.x).abs().partial_cmp(&(b - p.pos.x).abs()).unwrap());
                    }
                }
                if self.ai_stuck > 2.0 {
                    self.ai_wander = 1.0;
                    self.ai_stuck = 0.0;
                }
                if self.ai_wander > 0.0 {
                    self.ai_wander -= dt;
                    if p.facing > 0.0 {
                        inp.right = true;
                    } else {
                        inp.left = true;
                    }
                } else if let Some(tx) = target {
                    let dx = tx - p.pos.x;
                    if dx.abs() < 2.5 {
                        inp.up = true;
                    } else if dx > 0.0 {
                        inp.right = true;
                    } else {
                        inp.left = true;
                    }
                } else {
                    inp.right = true;
                }
            }
        }
        inp
    }

    // ---------------------------------------------------------------- draw

    pub fn draw(&self) {
        let t = self.clock;
        let l = &self.level;
        draw::level_static(l, t, self.belt_sign, self.time);
        for r in &self.rivets {
            draw::rivet(*r);
        }
        if let Some(o) = l.oil {
            draw::oil_drum(o, t, self.oil_lit);
        }
        for h in &self.hammers {
            draw::hammer_item(*h, t);
        }
        for g in &self.gems {
            draw::gem(*g, t);
        }
        // boss + captive
        let won = self.phase == Phase::Won;
        let mut bpos = l.boss;
        if won && l.goal == Goal::Rivets {
            bpos.y += (self.phase_t * self.phase_t * 200.0).min(H);
        }
        draw::boss(bpos, self.boss_throw, t, self.phase == Phase::Dying);
        draw::captive(l.captive, t, won);
        for b in &self.barrels {
            draw::barrel(b.pos - vec2(0.0, 7.0), b.rot, b.blue);
        }
        for f in &self.fires {
            draw::fireball(f.pos - vec2(0.0, 7.0), t + f.pos.x, f.fade);
        }
        for s in &self.springs {
            draw::spring(s.pos - vec2(0.0, 8.0), s.squash);
        }
        // player
        let p = &self.player;
        match self.phase {
            Phase::Dying | Phase::GameOver => draw::hero_dying(p.pos, self.phase_t),
            _ => {
                let flash = self.phase == Phase::Intro && (t * 8.0).sin() > 0.3;
                if !flash {
                    draw::hero(p.pos, p.facing, p.st == PSt::Climb, p.anim, p.hammer, t);
                }
            }
        }
        for pt in &self.parts {
            draw_circle(pt.pos.x, pt.pos.y, 1.6, Color { a: pt.life.min(1.0), ..pt.color });
        }
        for pp in &self.popups {
            draw::text_c(&pp.text, pp.pos.x, pp.pos.y, 14.0, Color::new(1.0, 1.0, 1.0, pp.t.min(1.0)));
        }
        self.draw_hud();
        self.draw_overlay();
    }

    fn draw_hud(&self) {
        draw_rectangle(0.0, 0.0, W, 44.0, Color::new(0.0, 0.0, 0.0, 0.85));
        match self.mode {
            Mode::Demo => {
                draw::text("DEMO", 10.0, 18.0, 16.0, draw::DIM);
            }
            _ => {
                draw::text("SCORE", 10.0, 16.0, 13.0, draw::HUD);
                draw::text(&format!("{:06}", self.score), 10.0, 34.0, 18.0, WHITE);
                draw::text("HIGH", 110.0, 16.0, 13.0, draw::HUD);
                draw::text(&format!("{:06}", self.hiscore), 110.0, 34.0, 18.0, WHITE);
            }
        }
        draw::text_c(
            &format!("L={:02}  {}", self.stage_number(), self.level.name.to_uppercase()),
            W / 2.0 + 30.0,
            16.0,
            13.0,
            draw::HUD,
        );
        if self.mode == Mode::Campaign {
            for i in 0..(self.lives - 1).clamp(0, 6) {
                let x = 220.0 + i as f32 * 14.0;
                draw_rectangle(x, 26.0, 9.0, 4.0, Color::new(1.0, 0.9, 0.1, 1.0));
                draw_circle(x + 4.5, 32.0, 3.5, Color::new(1.0, 0.8, 0.62, 1.0));
            }
        } else if self.mode == Mode::Test {
            draw::text("TEST PLAY - ESC TO EDITOR", 210.0, 36.0, 12.0, draw::DIM);
        }
        // bonus box
        let bx = W - 96.0;
        draw_rectangle_lines(bx, 4.0, 88.0, 36.0, 2.0, Color::new(0.3, 0.6, 1.0, 1.0));
        draw::text("BONUS", bx + 22.0, 16.0, 12.0, Color::new(0.5, 0.8, 1.0, 1.0));
        let col = if self.bonus <= 1000 && (self.clock * 4.0).fract() < 0.5 { RED } else { WHITE };
        draw::text_c(&format!("{}", self.bonus.max(0)), bx + 44.0, 35.0, 17.0, col);
        if self.level.goal == Goal::Rivets {
            draw::text(&format!("RIVETS {}", self.rivets.len()), 340.0, 36.0, 12.0, YELLOW);
        }
        if self.player.hammer > 0.0 {
            draw::text(&format!("HAMMER {:.0}", self.player.hammer.ceil()), 340.0, 36.0, 12.0, Color::new(0.8, 0.8, 0.9, 1.0));
        }
    }

    fn draw_overlay(&self) {
        match self.phase {
            Phase::Intro if self.mode != Mode::Demo => {
                draw::panel(110.0, 270.0, 340.0, 90.0);
                draw::text_c(&format!("STAGE {}", self.stage_number()), W / 2.0, 302.0, 24.0, draw::HUD);
                draw::text_c(&self.level.name.to_uppercase(), W / 2.0, 326.0, 16.0, WHITE);
                let hint = match self.level.goal {
                    Goal::Reach => "CLIMB TO THE TOP AND SAVE PIXEL!",
                    Goal::Rivets => "PULL EVERY YELLOW RIVET!",
                };
                draw::text_c(hint, W / 2.0, 348.0, 13.0, draw::DIM);
            }
            Phase::Dying if self.phase_t > 1.0 && self.mode != Mode::Demo => {
                draw::text_c(self.death_reason, W / 2.0, 330.0, 20.0, RED);
            }
            Phase::Won => {
                draw::panel(130.0, 280.0, 300.0, 70.0);
                let msg = if self.level.goal == Goal::Rivets { "TOWER TOPPLED!" } else { "PIXEL IS SAFE!" };
                draw::text_c(msg, W / 2.0, 310.0, 24.0, draw::HUD);
                draw::text_c(&format!("BONUS {}", self.won_bonus), W / 2.0, 334.0, 14.0, WHITE);
            }
            Phase::GameOver => {
                draw::panel(140.0, 280.0, 280.0, 70.0);
                draw::text_c("GAME OVER", W / 2.0, 322.0, 30.0, RED);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn calm(mut l: Level) -> Level {
        l.barrel_rate = 0.0;
        l.fire_max = 0;
        l.spring_rate = 0.0;
        l.time_bonus = 20000;
        l
    }

    fn run_ai(l: Level, secs: f32) -> (Phase, &'static str, Vec2) {
        let mut g = Game::new(vec![l], 0, Mode::Test, 0);
        g.mode = Mode::Demo;
        let mut t = 0.0;
        while t < secs {
            let inp = g.ai_input(DT);
            g.update(DT, inp);
            if matches!(g.phase, Phase::Won | Phase::Dying | Phase::Done) {
                break;
            }
            t += DT;
        }
        (g.phase, g.death_reason, g.player.pos)
    }

    #[test]
    fn all_builtin_levels_parse_and_round_trip() {
        for l in builtin_levels() {
            let again = Level::parse(&l.to_text()).unwrap();
            assert_eq!(again.platforms.len(), l.platforms.len());
            assert_eq!(again.ladders.len(), l.ladders.len());
            for ld in &l.ladders {
                // every ladder end must sit on a girder
                assert!(l.nearest_surface(ld.x, ld.top, 0.5).is_some(), "{}: ladder top at x={}", l.name, ld.x);
                assert!(l.nearest_surface(ld.x, ld.bot, 0.5).is_some(), "{}: ladder bot at x={}", l.name, ld.x);
            }
            l.validate().unwrap();
        }
    }

    #[test]
    fn ladder_levels_are_completable() {
        let lv = builtin_levels();
        for i in [0usize, 1, 3, 4, 5, 7] {
            let (ph, why, pos) = run_ai(calm(lv[i].clone()), 240.0);
            assert_eq!(ph, Phase::Won, "{} not completed ({} at {:?})", lv[i].name, why, pos);
        }
    }

    /// Scripted run through a lift level: wait for cars, hop across.
    fn lift_script(l: Level, route: &[(f32, f32)]) -> Phase {
        // route: list of (target_x, wait_for_surface_y) - walk to x once the
        // player is standing at the given height.
        let mut g = Game::new(vec![calm(l)], 0, Mode::Test, 0);
        g.mode = Mode::Demo;
        let mut step = 0;
        let mut commit: Option<SurfKind> = None;
        let mut start_sup: Option<Option<SurfKind>> = None;
        for _ in 0..(60 * 300) {
            let mut inp = Input::default();
            if g.phase == Phase::Play && step < route.len() {
                let (tx, req) = route[step];
                let p = g.player;
                if start_sup.is_none() && p.st == PSt::Ground {
                    start_sup = Some(p.sup);
                }
                let waiting = req > 0.0 && (p.pos.y - req).abs() > 3.0 && p.st == PSt::Ground
                    && commit != p.sup && start_sup == Some(p.sup);
                if p.st == PSt::Climb {
                    inp.up = true;
                } else if p.st == PSt::Ground {
                    let dx = tx - p.pos.x;
                    if dx.abs() < 2.0 {
                        step += 1;
                        start_sup = None;
                    } else {
                        // only step off when the next surface is lined up
                        let next = g.surfaces();
                        let cur = next.iter().find(|s| Some(s.kind) == p.sup).copied();
                        let edge = cur.map(|s| if dx > 0.0 { s.x2 + 8.0 } else { s.x1 - 8.0 }).unwrap_or(p.pos.x);
                        let near_edge = (edge - p.pos.x).abs() < 16.0;
                        let ok = !near_edge || find_ground(&next, edge, p.pos.y, 3.0).is_some();
                        if ok && near_edge && !waiting {
                            commit = p.sup;
                        }
                        if (waiting && !near_edge) || (!waiting && (ok || (commit.is_some() && commit == p.sup))) {
                            if dx > 0.0 { inp.right = true } else { inp.left = true }
                        }
                    }
                    // climb ladders when a route point says so (y < 0)
                    if req < 0.0 && dx.abs() < 2.0 {
                        inp.up = true;
                    }
                }
            } else if step >= route.len() && g.player.st == PSt::Climb {
                inp.up = true;
            }
            g.update(DT, inp);
            if matches!(g.phase, Phase::Won | Phase::Dying) {
                if g.phase == Phase::Dying {
                    eprintln!("died: {} at {:?} step {}", g.death_reason, g.player.pos, step);
                }
                return g.phase;
            }
        }
        eprintln!("timeout at {:?} step {}", g.player.pos, step);
        g.phase
    }

    #[test]
    fn lift_shaft_is_completable() {
        let l = builtin_levels()[2].clone();
        // ladder up, onto lift A, onto island, lift B, right ledges, ladders up, to the pup
        let route = [
            (60.0, -1.0),
            (135.0, 0.0),
            (170.0, 500.0),
            (250.0, 400.0),
            (330.0, 400.0),
            (440.0, 540.0),
            (440.0, -1.0),
            (520.0, -1.0),
            (500.0, -1.0),
            (455.0, -1.0),
            (320.0, -1.0),
            (260.0, 0.0),
        ];
        assert_eq!(lift_script(l, &route), Phase::Won);
    }

    #[test]
    fn triple_shaft_is_completable() {
        let l = builtin_levels()[6].clone();
        let route = [
            (500.0, -1.0),
            (425.0, 0.0),
            (390.0, 500.0),
            (320.0, 420.0),
            (250.0, 420.0),
            (180.0, 460.0),
            (110.0, 460.0),
            (40.0, 400.0),
            (30.0, -1.0),
            (60.0, -1.0),
            (220.0, -1.0),
            (280.0, 0.0),
        ];
        assert_eq!(lift_script(l, &route), Phase::Won);
    }

    #[test]
    #[ignore]
    fn hazard_stats() {
        let lv = builtin_levels();
        for i in [0usize, 1, 3, 4, 5, 7] {
            let mut wins = 0;
            let mut reasons = std::collections::HashMap::new();
            let mut tsum = 0.0;
            for _ in 0..40 {
                let mut g = Game::new(vec![lv[i].clone()], 0, Mode::Test, 0);
                g.mode = Mode::Demo;
                let mut t = 0.0;
                let mut maxb = 0;
                while t < 200.0 {
                    let inp = g.ai_input(DT);
                    g.update(DT, inp);
                    maxb = maxb.max(g.barrels.len() + g.fires.len());
                    if matches!(g.phase, Phase::Won | Phase::Dying) { break; }
                    t += DT;
                }
                tsum += t;
                if g.phase == Phase::Won { wins += 1; } else { *reasons.entry(g.death_reason).or_insert(0) += 1; }
            }
            eprintln!("{:16} wins {}/40 avg {:.0}s {:?}", lv[i].name, wins, tsum / 40.0, reasons);
        }
    }
}
