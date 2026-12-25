//! 遊ぶ人。歩く、見る、手を伸ばす相手を選ぶ。
//!
//! 狙いの正確さは問わない。見ているあたりで、今できることのある物を大まかに選ぶ。

use crate::Step;
use crate::kitchen::Inside;
use crate::layout::{self, *};
use crate::look::{Look, camera};
use crate::shape::frame;
use crate::show::Held;
use crate::sim::{Game, Me};
use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    app::RunFixedMainLoopSystems,
    input::mouse::AccumulatedMouseMotion,
    light::NotShadowCaster,
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use serde::Deserialize;
use sim_core::{Act, Case, LANES, Neta, SPOTS, World as Sim, guide::What};

/// 手触りの数字。assets/feel.ron で変えられる
#[derive(Resource, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Feel {
    /// マウスを1動かしたときの角度（度）。加速はしない
    pub sensitivity: f32,
    /// 縦の視野角（度）
    pub fov: f32,
    /// 歩く速さ（m/秒）
    pub speed: f32,
    /// 手の届く距離（m）
    pub reach: f32,
    /// 視線から外れていても選べる広さ（物の大きさの何倍か）
    pub loose: f32,
}
impl Default for Feel {
    fn default() -> Self {
        Self { sensitivity: 0.07, fov: 58.0, speed: 2.4, reach: 1.7, loose: 2.2 }
    }
}
impl Feel {
    pub fn load(assets: &std::path::Path) -> Self {
        let Ok(text) = std::fs::read_to_string(assets.join("feel.ron")) else { return Self::default() };
        ron::from_str(&text).unwrap_or_else(|e| {
            eprintln!("feel.ron が読めないので、はじめの値を使います：{e}");
            Self::default()
        })
    }
}

#[derive(Component)]
pub struct Player {
    pub id: u8,
    pub pos: Vec3,
    before: Vec3,
    speed: Vec3,
    pub yaw: f32,
    pub pitch: f32,
}
/// 画面に映すカメラ
#[derive(Component)]
pub struct Eye;

/// 押している向き。刻みの中で使う
#[derive(Resource, Default)]
struct Wish(Vec2);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thing {
    Use(What),
    /// ネタケースの空いた場所。バットを動かしている間だけ選べる
    Place(u8),
    /// 従業員用の扉
    Door,
}
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub thing: Thing,
    pub at: Vec3,
    /// 選びやすさに使う、おおよその半径
    r: f32,
    /// 囲む枠の、向きと半分の大きさ
    rot: Quat,
    half: Vec2,
}
/// いま選んでいる物
#[derive(Resource, Default)]
pub struct Aim(pub Option<Target>);
/// 場所を変えている途中のネタ。次に選んだ場所へ動く
#[derive(Resource, Default)]
pub struct Moving(pub Option<Neta>);
/// 囲む枠。false は選んでいる物、true は場所を変えている途中のネタ
#[derive(Component)]
struct Mark(bool);

/// 部屋を移るときの暗転。0 → 1（真っ暗）→ 2
#[derive(Resource, Default)]
pub struct Fade {
    pub t: Option<f32>,
}
impl Fade {
    pub fn dark(&self) -> f32 {
        self.t.map_or(0.0, |t| 1.0 - (t - 1.0).abs())
    }
}
/// 撮影用に、両方の部屋を見せる
#[derive(Resource, Default)]
pub struct Peek(pub bool);

/// 手を伸ばせる物の一覧。ネタの場所は、ケースの並びで変わる
pub fn targets(r: Room, w: &Sim) -> Vec<Target> {
    let flat = |thing, at: Vec3, r: f32, half: Vec2| Target { thing, at, r, rot: Quat::IDENTITY, half };
    let stand = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
    let (d, _, _) = door(r);
    let turn = if r == Room::Kitchen { Quat::IDENTITY } else { Quat::from_rotation_y(std::f32::consts::PI) };
    let out = turn * Vec3::Z * 0.05;
    let mut v = vec![Target { thing: Thing::Door, at: d + out, r: 0.45, rot: turn * stand, half: Vec2::new(0.47, 1.0) }];
    if r == Room::Hall {
        return v;
    }
    let mut put = |t: Target| v.push(t);
    let using = Thing::Use;
    let mid = STACKS.iter().sum::<Vec3>() / 3.0;
    put(flat(using(What::Stack), mid + Vec3::new(0.0, 0.08, 0.0), 0.17, Vec2::new(0.085, 0.255)));
    put(flat(using(What::Table), ROBOT + Vec3::Y * 0.012, 0.15, Vec2::splat(0.18)));
    let hopper = Vec3::new(ROBOT.x, 1.55, 0.25);
    put(Target { rot: stand, at: hopper + Vec3::Z * 0.22, ..flat(using(What::Hopper), hopper, 0.20, Vec2::new(0.27, 0.13)) });
    for (i, n) in w.case.into_iter().enumerate() {
        let thing = n.map_or(Thing::Place(i as u8), |n| using(What::Pan(n)));
        let p = pan(i);
        put(Target { rot: p.rotation, ..flat(thing, p.translation + p.rotation * Vec3::Y * 0.045, 0.13, Vec2::new(0.178, 0.14)) });
    }
    for i in 0..SPOTS {
        put(flat(using(What::Spot(i as u8)), spot(i) + Vec3::Y * 0.012, 0.085, Vec2::splat(0.084)));
    }
    let m = monitor();
    for i in 0..sim_core::ORDERS {
        let y = MONITOR_HALF.y * (1.0 - 2.0 * (HEAD + ROW * (i as f32 + 0.5)));
        let at = m.transform_point(Vec3::new(0.0, y, 0.006));
        let half = Vec2::new(MONITOR_HALF.x * 0.98, MONITOR_HALF.y * ROW * 0.92);
        put(Target { rot: m.rotation * stand, ..flat(using(What::Row(i as u8)), at, 0.05, half) });
    }
    for i in 0..LANES {
        put(flat(using(What::Lane(i as u8)), lane(i) + Vec3::Y * 0.02, 0.12, Vec2::new(0.10, 0.10)));
    }
    put(flat(using(What::Bin), BIN + Vec3::Y * (BIN_TOP + 0.012), 0.19, BIN_HALF + 0.008));
    v
}

pub struct PlayerPlugin;
impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Wish>()
            .init_resource::<Aim>()
            .init_resource::<Fade>()
            .init_resource::<Moving>()
            .init_resource::<Peek>()
            .add_systems(PreStartup, spawn.after(crate::look::setup))
            .add_systems(Startup, spawn_mark)
            .add_systems(RunFixedMainLoop, read_keys.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop))
            .add_systems(FixedUpdate, step)
            .add_systems(Update, (cursor, turn, pass, aim, click).chain().in_set(Step::Input))
            .add_systems(Update, (mark, rooms).in_set(Step::Show));
    }
}

fn spawn(mut commands: Commands, look: Res<Look>, me: Res<Me>, feel: Res<Feel>) {
    let pos = start(me.0);
    commands.spawn((Name::new("自分"), Player { id: me.0, pos, before: pos, speed: Vec3::ZERO, yaw: 0.05, pitch: -0.22 }));
    commands
        .spawn((Eye, camera(&look, feel.fov), Transform::from_translation(pos + Vec3::Y * EYE)))
        .with_children(|p| {
            p.spawn((Held, Transform::default(), Visibility::default()));
        });
}

fn spawn_mark(mut commands: Commands, look: Res<Look>) {
    for moving in [false, true] {
        let m = (Mesh3d::default(), MeshMaterial3d(look.mark.clone()), Transform::default(), Visibility::Hidden);
        commands.spawn((Mark(moving), m, NotShadowCaster));
    }
}

fn read_keys(keys: Res<ButtonInput<KeyCode>>, mut wish: ResMut<Wish>) {
    let axis = |a, b, c, d| (keys.any_pressed([a, b]) as i32 - keys.any_pressed([c, d]) as i32) as f32;
    use KeyCode::*;
    wish.0 = Vec2::new(axis(KeyD, ArrowRight, KeyA, ArrowLeft), axis(KeyS, ArrowDown, KeyW, ArrowUp)).normalize_or_zero();
}

fn step(wish: Res<Wish>, time: Res<Time>, feel: Res<Feel>, me: Res<Me>, fade: Res<Fade>, mut q: Query<&mut Player>) {
    let dt = time.delta_secs();
    for mut p in &mut q {
        p.before = p.pos;
        if p.id != me.0 || fade.t.is_some() {
            continue;
        }
        let want = Quat::from_rotation_y(p.yaw) * Vec3::new(wish.0.x, 0.0, wish.0.y) * feel.speed;
        // 歩き出しと止まりは、すばやく、しかし急ではなく
        let k = 1.0 - (-dt * 16.0).exp();
        p.speed = p.speed + (want - p.speed) * k;
        p.pos = walk(p.pos + p.speed * dt);
    }
}

fn cursor(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    args: Res<crate::Args>,
    mut q: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
) {
    if args.auto() {
        return;
    }
    for (w, mut c) in &mut q {
        let locked = c.grab_mode != CursorGrabMode::None;
        let want = if keys.just_pressed(KeyCode::Escape) || !w.focused {
            false
        } else {
            locked || mouse.just_pressed(MouseButton::Left)
        };
        if want != locked {
            c.grab_mode = if want { CursorGrabMode::Locked } else { CursorGrabMode::None };
            c.visible = !want;
        }
    }
}
/// マウスで遊んでいる最中か
fn playing(args: &crate::Args, q: &Query<&CursorOptions, With<PrimaryWindow>>) -> bool {
    args.auto() || q.iter().any(|c| c.grab_mode != CursorGrabMode::None)
}

/// 視点は、60Hz の刻みを待たずに毎コマ回す
fn turn(
    motion: Res<AccumulatedMouseMotion>,
    feel: Res<Feel>,
    me: Res<Me>,
    args: Res<crate::Args>,
    windows: Query<&CursorOptions, With<PrimaryWindow>>,
    fixed: Res<Time<Fixed>>,
    mut q: Query<&mut Player>,
    mut eye: Query<&mut Transform, With<Eye>>,
) {
    if args.staged() {
        return; // 撮影と計測では、カメラを直接動かす
    }
    let on = playing(&args, &windows);
    for mut p in q.iter_mut().filter(|p| p.id == me.0) {
        if on && motion.delta != Vec2::ZERO {
            let k = feel.sensitivity.to_radians();
            p.yaw = (p.yaw - motion.delta.x * k).rem_euclid(std::f32::consts::TAU);
            p.pitch = (p.pitch - motion.delta.y * k).clamp(-1.45, 1.45);
        }
        for mut t in &mut eye {
            t.translation = p.before.lerp(p.pos, fixed.overstep_fraction()) + Vec3::Y * EYE;
            t.rotation = Quat::from_euler(EulerRot::YXZ, p.yaw, p.pitch, 0.0);
        }
    }
}

/// 扉を通る。真っ暗になったところで、となりの部屋へ移す
fn pass(mut fade: ResMut<Fade>, me: Res<Me>, time: Res<Time>, mut q: Query<&mut Player>, mut taa: Query<&mut TemporalAntiAliasing>) {
    let Some(t) = fade.t else { return };
    let next = t + time.delta_secs() * 4.5;
    if t < 1.0 && next >= 1.0 {
        for mut p in q.iter_mut().filter(|p| p.id == me.0) {
            let to = if room(p.pos.z) == Room::Kitchen { Room::Hall } else { Room::Kitchen };
            let (_, at, yaw) = door(to);
            (p.pos, p.before, p.speed, p.yaw, p.pitch) = (at, at, Vec3::ZERO, yaw, -0.08);
        }
        for mut t in &mut taa {
            t.reset = true;
        }
    }
    fade.t = (next < 2.0).then_some(next);
}

/// 見ているあたりの物から、今できることのあるものを優先して選ぶ
fn aim(
    g: Res<Game>,
    me: Res<Me>,
    feel: Res<Feel>,
    hud: Query<&Visibility, With<crate::ui::Hud>>,
    fade: Res<Fade>,
    moving: Res<Moving>,
    eye: Query<&Transform, With<Eye>>,
    mut aim: ResMut<Aim>,
    mut list: Local<Option<(Room, Case, Vec<Target>)>>,
) {
    // 撮影で字を隠している間は、選んでいる印も出さない
    let shown = hud.iter().any(|v| *v != Visibility::Hidden);
    let Some(e) = eye.iter().next().filter(|_| shown && fade.t.is_none()) else {
        aim.0 = None;
        return;
    };
    let here = room(e.translation.z);
    if list.as_ref().is_none_or(|l| (l.0, l.1) != (here, g.world.case)) {
        *list = Some((here, g.world.case, targets(here, &g.world)));
    }
    let Some((_, _, list)) = &*list else { return };
    let score = |t: &Target| {
        let d = t.at - e.translation;
        let far = d.length();
        if far > feel.reach + t.r {
            return None;
        }
        let miss = d.angle_between(*e.forward()) / (t.r / far).atan();
        let able = match t.thing {
            // バットを動かしている間は、ケースの中だけを選ぶ
            Thing::Use(What::Pan(_)) | Thing::Place(_) if moving.0.is_some() => true,
            _ if moving.0.is_some() => return None,
            Thing::Place(_) => return None,
            Thing::Door => true,
            Thing::Use(w) => {
                let can = |a: Option<sim_core::Act>| a.is_some_and(|a| g.world.can(me.0, a).is_ok());
                can(w.act(&g.world)) || miss < 1.0 && can(w.fill())
            }
        };
        let s = if able { miss * 0.55 } else { miss };
        (miss < if able { feel.loose } else { 1.0 }).then_some(s)
    };
    aim.0 = list.iter().filter_map(|t| Some((score(t)?, t))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|b| *b.1);
}

fn click(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    args: Res<crate::Args>,
    windows: Query<&CursorOptions, With<PrimaryWindow>>,
    aim: Res<Aim>,
    me: Res<Me>,
    mut was: Local<bool>,
    mut fade: ResMut<Fade>,
    mut moving: ResMut<Moving>,
    mut g: ResMut<Game>,
) {
    // 窓を選び直すための1回目のクリックでは、何もしない
    let on = playing(&args, &windows);
    let ready = std::mem::replace(&mut *was, on);
    if !on || !ready {
        // マウスを放したら、途中の入れ替えはやめる
        moving.0 = None;
        return;
    }
    let main = mouse.just_pressed(MouseButton::Left) || keys.just_pressed(KeyCode::KeyE);
    let fill = mouse.just_pressed(MouseButton::Right) || keys.just_pressed(KeyCode::KeyR);
    let shift = keys.just_pressed(KeyCode::KeyF);
    if let Some(a) = moving.0 {
        if main || fill || shift {
            // 右クリック、元の場所、ケースの外なら、やめるだけ
            moving.0 = None;
            let place = match aim.0.map(|t| t.thing).filter(|_| !fill) {
                Some(Thing::Place(p)) => Some(p),
                Some(Thing::Use(What::Pan(b))) if a != b => Some(g.world.place(b) as u8),
                _ => None,
            };
            if let Some(place) = place {
                g.push(me.0, Act::Move { neta: a, place });
            }
        }
        return;
    }
    let Some(t) = aim.0 else { return };
    match t.thing {
        Thing::Use(What::Pan(n)) if shift => moving.0 = Some(n),
        Thing::Door if main => fade.t = Some(0.0),
        Thing::Use(w) if main || fill => {
            if let Some(act) = if fill { w.fill() } else { w.act(&g.world) } {
                g.push(me.0, act);
            }
        }
        _ => {}
    }
}

fn mark(
    aim: Res<Aim>,
    moving: Res<Moving>,
    g: Res<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut old: Local<[Option<Thing>; 2]>,
    mut q: Query<(&Mark, &mut Transform, &mut Visibility, &mut Mesh3d)>,
) {
    let from = moving.0.map(|n| Thing::Use(What::Pan(n)));
    let from = from.and_then(|f| targets(Room::Kitchen, &g.world).into_iter().find(|t| t.thing == f));
    for (m, mut at, mut vis, mut mesh) in &mut q {
        let t = if m.0 { from } else { aim.0 };
        vis.set_if_neq(if t.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let Some(t) = t else { continue };
        let old = &mut old[m.0 as usize];
        if *old != Some(t.thing) {
            *old = Some(t.thing);
            mesh.0 = meshes.add(frame(t.half));
        }
        *at = Transform::from_translation(t.at).with_rotation(t.rot);
    }
}

/// いる部屋だけを見せる。壁で隔てているので、もう片方は描かなくてよい
fn rooms(
    look: Res<Look>,
    peek: Res<Peek>,
    eye: Query<&Transform, With<Eye>>,
    mut env: Query<&mut GeneratedEnvironmentMapLight>,
    mut q: Query<(&Inside, &mut Visibility)>,
) {
    let Some(e) = eye.iter().next() else { return };
    let here = layout::room(e.translation.z);
    for (i, mut v) in &mut q {
        v.set_if_neq(if i.0 == here || peek.0 { Visibility::Inherited } else { Visibility::Hidden });
    }
    let want = if here == Room::Kitchen { &look.kitchen_env } else { &look.hall_env };
    for mut m in &mut env {
        if m.environment_map != *want {
            m.environment_map = want.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ネタを選ぶ場所はケースの並びに付いて動く() {
        let mut w = Sim::new(1);
        let at = |w: &Sim, t| targets(Room::Kitchen, w).iter().find(|x| x.thing == t).map(|t| t.at);
        let (a, b) = (Thing::Use(What::Pan(Neta::Maguro)), Thing::Use(What::Pan(Neta::Tamago)));
        let go = |w: &mut Sim, place| {
            let act = Act::Move { neta: Neta::Maguro, place };
            w.step(&mut vec![sim_core::Cmd { tick: 0, player: 0, seq: 0, act }]);
        };
        let (at_a, at_b, free) = (at(&w, a), at(&w, b), at(&w, Thing::Place(0)));
        assert!(at_a.is_some() && at_b.is_some() && free.is_some());
        let place = w.place(Neta::Tamago) as u8;
        go(&mut w, place);
        assert_eq!((at(&w, a), at(&w, b)), (at_b, at_a));
        // 空いた場所へ動かすと、元の場所が空く
        go(&mut w, 0);
        assert_eq!((at(&w, a), at(&w, Thing::Place(0)), at(&w, Thing::Place(place))), (free, None, at_b));
    }
}
