//! 自動で遊ぶ（`--bot 皿の数`）。中の関数は呼ばず、キーとマウスの状態だけを書き込む。
//! `--replay` の終わりの確かめも、ここで行う。

use crate::Args;
use crate::layout::{Room, room};
use crate::player::{Aim, Feel, Moving, Player, Thing, targets};
use crate::sim::{Game, Me, Replay};
use bevy::{input::InputSystems, input::mouse::AccumulatedMouseMotion, prelude::*};
use sim_core::{HZ, Neta, World, guide, guide::What};
use std::path::Path;

pub struct BotPlugin;
impl Plugin for BotPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, speed).add_systems(PreUpdate, play.after(InputSystems)).add_systems(Update, finish.after(crate::Step::Show));
    }
}
pub struct ReplayPlugin;
impl Plugin for ReplayPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (speed, begin)).add_systems(Update, compare.after(crate::Step::Show));
    }
}

fn speed(args: Res<Args>, mut time: ResMut<Time<Virtual>>) {
    time.set_relative_speed(args.speed);
    time.set_max_delta(std::time::Duration::from_secs_f32(0.25 * args.speed.max(1.0)));
}

#[derive(Default)]
struct Mood {
    /// 次に押してよい時刻
    rest: f32,
    visited: bool,
}
/// 押すもの
#[derive(Clone, Copy)]
enum Push {
    Use,
    Fill,
    Move,
}

/// はじめに、バットを2回動かす。1回目は入れ替え、2回目は空いた場所へ。このあとの仕事は、新しい並びで行う
fn tidy(w: &World) -> Option<(Neta, Thing)> {
    let first = World::new(0);
    if w.place(Neta::Maguro) == first.place(Neta::Maguro) {
        Some((Neta::Maguro, Thing::Use(What::Pan(Neta::Tamago))))
    } else {
        w.case[0].is_none().then_some((Neta::Ebi, Thing::Place(0)))
    }
}

const KEYS: [KeyCode; 4] = [KeyCode::KeyW, KeyCode::KeyS, KeyCode::KeyA, KeyCode::KeyD];

fn play(
    g: Res<Game>,
    me: Res<Me>,
    aim: Res<Aim>,
    feel: Res<Feel>,
    args: Res<Args>,
    fade: Res<crate::player::Fade>,
    moving: Res<Moving>,
    time: Res<Time>,
    players: Query<&Player>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    mut motion: ResMut<AccumulatedMouseMotion>,
    mut mood: Local<Mood>,
) {
    for b in [MouseButton::Left, MouseButton::Right] {
        if mouse.pressed(b) {
            mouse.release(b);
        }
    }
    if keys.pressed(KeyCode::KeyF) {
        keys.release(KeyCode::KeyF);
    }
    let mut hold = |want: [bool; 4]| {
        for (k, on) in KEYS.into_iter().zip(want) {
            if on != keys.pressed(k) {
                if on { keys.press(k) } else { keys.release(k) }
            }
        }
    };
    motion.delta = Vec2::ZERO;
    let Some(p) = players.iter().find(|p| p.id == me.0) else { return };
    if fade.t.is_some() {
        hold([false; 4]);
        return;
    }
    let here = room(p.pos.z);
    // 最後に客席へ出て、戻ってくる
    let done = g.world.served >= args.bot.unwrap_or(1);
    mood.visited |= here == Room::Hall;
    let goal = if here == Room::Hall || done && !mood.visited {
        Some((Thing::Door, Push::Use))
    } else if let Some((neta, to)) = tidy(&g.world) {
        Some(if moving.0.is_none() { (Thing::Use(What::Pan(neta)), Push::Move) } else { (to, Push::Use) })
    } else {
        guide::next(&g.world, me.0).map(|s| (Thing::Use(s.what), if s.fill { Push::Fill } else { Push::Use }))
    };
    let Some((thing, push)) = goal else {
        hold([false; 4]);
        return;
    };
    let Some(t) = targets(here, &g.world).into_iter().find(|t| t.thing == thing) else { return };
    // 顔を向ける。1秒に約340度まで
    let d = t.at - (p.pos + Vec3::Y * crate::layout::EYE);
    let (yaw, pitch) = ((-d.x).atan2(-d.z), d.y.atan2(d.xz().length()));
    let wrap = |a: f32| (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let off = Vec2::new(wrap(yaw - p.yaw), pitch - p.pitch);
    let top = 6.0 * time.delta_secs();
    motion.delta = -off.clamp_length_max(top) / feel.sensitivity.to_radians();
    // 遠ければ歩く。今の向きから見た、進む向きのキーを押す
    let near = feel.reach * 0.75;
    let far = d.length() > near;
    let go = Quat::from_rotation_y(-p.yaw) * d.with_y(0.0).normalize_or_zero();
    hold([far && go.z < -0.38, far && go.z > 0.38, far && go.x < -0.38, far && go.x > 0.38]);
    let now = time.elapsed_secs();
    if aim.0.is_some_and(|a| a.thing == thing) && off.length() < 0.12 && now > mood.rest && !g.waiting() {
        match push {
            Push::Use => mouse.press(MouseButton::Left),
            Push::Fill => mouse.press(MouseButton::Right),
            Push::Move => keys.press(KeyCode::KeyF),
        }
        mood.rest = now + 0.22;
    }
}

fn finish(g: Res<Game>, args: Res<Args>, players: Query<&Player>, me: Res<Me>, mut been: Local<bool>, mut exit: MessageWriter<AppExit>) {
    let w = &g.world;
    let hall = players.iter().any(|p| p.id == me.0 && room(p.pos.z) == Room::Hall);
    *been |= hall;
    let want = args.bot.unwrap_or(1);
    let late = w.tick > HZ * (120 + 60 * want);
    if !(w.served >= want && *been && !hall) && !late {
        return;
    }
    let sum = w.audit();
    println!(
        "ボット：{}刻み（{}秒） {}皿 違い{} 帰った客{} 売上{}円 客席へ{} バット{} 総量{:?} 照合値 {:016x}",
        w.tick,
        w.tick / HZ,
        w.served,
        w.wrong,
        w.left,
        w.flow.earned,
        if *been { "行って戻った" } else { "行けなかった" },
        if tidy(w).is_none() { "動かした" } else { "そのまま" },
        sum,
        w.checksum()
    );
    if let Some(path) = &args.record {
        match Replay::of(&g).save(Path::new(path)) {
            Ok(()) => println!("記録 {path}"),
            Err(e) => error!("{e}"),
        }
    }
    exit.write(if late || sum.is_err() { AppExit::error() } else { AppExit::Success });
}

fn begin(args: Res<Args>, mut g: ResMut<Game>, mut exit: MessageWriter<AppExit>) {
    let Some(path) = &args.replay else { return };
    match Replay::load(Path::new(path)) {
        Ok(r) => g.play(r),
        Err(e) => {
            eprintln!("{path}：{e}");
            exit.write(AppExit::error());
        }
    }
}

fn compare(g: Res<Game>, mut exit: MessageWriter<AppExit>) {
    let Some(r) = g.replay.as_ref().filter(|r| g.world.tick >= r.ticks) else { return };
    let now = g.world.checksum();
    let same = now == r.end;
    println!("再生：{}刻み 命令{}個 照合値 {now:016x} {}", r.ticks, r.cmds.len(), if same { "記録と一致" } else { "記録と違う" });
    exit.write(if same { AppExit::Success } else { AppExit::error() });
}
