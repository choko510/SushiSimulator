//! 世界（sim_core）を見た目に写す。ここから世界は書き換えない。

use crate::kitchen::Inside;
use crate::layout::{self, *};
use crate::look::{Look, Mat};
use crate::shape::{self, DISH_STEP, DISH_TOP, Geo, rnd};
use crate::sim::{Game, Me};
use bevy::{light::NotShadowCaster, prelude::*};
use sim_core::{Case, Dish, HOLD, Hand, KAN, LANES, Neta, PAN, SPOTS, STACK, TABLE, TRAVEL};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Resource)]
pub struct Shapes {
    shari: Vec<Handle<Mesh>>,
    neta: [Handle<Mesh>; Neta::N],
    slice: [Handle<Mesh>; Neta::N],
    dish: Handle<Mesh>,
}

/// 皿がどこのものか
#[derive(Clone, Copy, PartialEq)]
enum From {
    Spot(usize),
    Lane(usize),
    Hand,
}
#[derive(Component)]
struct DishView {
    of: From,
    kan: [Entity; KAN],
    neta: [Entity; KAN],
}
/// 数で出したり消したりする物。`数 > 番号` のとき見える
#[derive(Component, Clone, Copy)]
enum Count {
    Table(usize),
    Slice(usize, u16),
    /// ネタのバット。いつも見える
    Tray(usize),
    Stack(u16),
    HeldShari(u8),
    HeldNeta(u8),
}
#[derive(Component)]
struct Disc;
#[derive(Component)]
struct Flap(usize, usize);
/// 手に持った物の親。カメラの子
#[derive(Component)]
pub struct Held;

pub struct ShowPlugin;
impl Plugin for ShowPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, (shapes, spawn).chain())
            .add_systems(Update, (counts, arrange, dishes, disc, flaps).in_set(crate::Step::Show));
    }
}

fn shapes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(Shapes {
        shari: (0..4).map(|i| meshes.add(shape::shari(i))).collect(),
        neta: Neta::ALL.map(|n| meshes.add(shape::neta(n, false))),
        slice: Neta::ALL.map(|n| meshes.add(shape::neta(n, true))),
        dish: meshes.add(shape::dish()),
    });
}

/// 皿と、その上の2貫。中身は `dishes` が毎コマ合わせる
fn spawn_dish(p: &mut ChildSpawnerCommands, s: &Shapes, look: &Look, of: From, at: Transform, shadow: bool) {
    let mut kan = vec![];
    let mut top = vec![];
    let mut e = p.spawn((Mesh3d(s.dish.clone()), MeshMaterial3d(look.mat(Mat::Gloss)), at, Visibility::Hidden));
    e.with_children(|p| {
        for i in 0..KAN {
            let t = Transform::from_xyz(0.004 * (i as f32 - 0.5), DISH_TOP, (i as f32 - 0.5) * 0.040)
                .with_rotation(Quat::from_rotation_y(0.22));
            let mut a = p.spawn((Mesh3d(s.shari[i].clone()), MeshMaterial3d(look.rice.clone()), t, Visibility::Inherited));
            let mut parts = vec![a.id()];
            if !shadow {
                a.insert(NotShadowCaster);
            }
            let mut b = p.spawn((Mesh3d(s.neta[0].clone()), MeshMaterial3d(look.fish.clone()), t, Visibility::Inherited));
            if !shadow {
                b.insert(NotShadowCaster);
            }
            parts.push(b.id());
            kan.push(parts[0]);
            top.push(parts[1]);
        }
    });
    e.insert(DishView { of, kan: [kan[0], kan[1]], neta: [top[0], top[1]] });
    if !shadow {
        e.insert(NotShadowCaster);
    }
}

fn spawn(
    mut commands: Commands,
    look: Res<Look>,
    s: Res<Shapes>,
    mut meshes: ResMut<Assets<Mesh>>,
    held: Query<Entity, With<Held>>,
) {
    let (rice, fish) = (look.rice.clone(), look.fish.clone());
    commands.spawn((Name::new("厨房の動く物"), Inside(Room::Kitchen), Transform::default(), Visibility::default())).with_children(|p| {
        // 回る台とシャリ
        let mut g = Geo::default();
        let profile = [(0.0, -0.014), (0.166, -0.014), (0.168, -0.011), (0.168, -0.003), (0.165, 0.0), (0.0, 0.0)];
        g.lathe(Vec3::ZERO, &profile, 64, [0.16, 0.36, 0.52]);
        g.lathe(Vec3::ZERO, &[(0.0, 0.0), (0.022, 0.0), (0.020, 0.016), (0.0, 0.018)], 24, [0.55, 0.56, 0.56]);
        p.spawn((Mesh3d(meshes.add(g.mesh())), MeshMaterial3d(look.mat(Mat::Gloss)), Transform::from_translation(ROBOT), Disc))
            .with_children(|p| {
                for i in 0..TABLE {
                    let (at, a) = table_slot(i);
                    let t = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(a + FRAC_PI_2));
                    p.spawn((Mesh3d(s.shari[i % 4].clone()), MeshMaterial3d(rice.clone()), t, Count::Table(i)));
                }
            });
        let mut g = Geo::default();
        crate::kitchen::tray(&mut g);
        let tray = meshes.add(g.mesh());
        for k in 0..Neta::N {
            p.spawn((Mesh3d(tray.clone()), MeshMaterial3d(look.mat(Mat::Steel)), pan(k), Count::Tray(k)));
        }
        // バットの切り身。少しずつ重ねて並べる
        for (k, slice) in s.slice.iter().enumerate() {
            for n in 0..PAN {
                p.spawn((Mesh3d(slice.clone()), MeshMaterial3d(fish.clone()), slice_at(k, k, n), Count::Slice(k, n)));
            }
        }
        // 積んだ皿。手前の山から減る
        let tall = STACK.div_ceil(STACKS.len() as u16);
        for n in 0..STACK {
            let (pile, up) = ((n / tall) as usize, n % tall);
            let r = |i| rnd(n as i32, i, 6) - 0.5;
            let at = STACKS[2 - pile] + Vec3::new(r(0) * 0.003, up as f32 * DISH_STEP, r(1) * 0.003);
            p.spawn((Mesh3d(s.dish.clone()), MeshMaterial3d(look.mat(Mat::Gloss)), Transform::from_translation(at), Count::Stack(n)));
        }
        for i in 0..SPOTS {
            spawn_dish(p, &s, &look, From::Spot(i), Transform::from_translation(spot(i)), true);
        }
    });
    // レーンの皿と扉は、どちらの部屋からも見える
    commands.spawn((Name::new("レーンの動く物"), Transform::default(), Visibility::default())).with_children(|p| {
        for i in 0..LANES {
            spawn_dish(p, &s, &look, From::Lane(i), Transform::from_translation(lane(i)), true);
            // 上の辺で吊った、ゴムの短冊
            for (f, z) in FLAPS.into_iter().enumerate() {
                let r = layout::flap(i);
                let mut g = Geo::default();
                let n = 5;
                for k in 0..n {
                    let w = r.width() / n as f32;
                    // すき間ができないよう、短冊は少し重ねる
                    let c = Vec3::new(-r.width() / 2.0 + (k as f32 + 0.5) * w, -r.height() / 2.0, (k % 2) as f32 * 0.002);
                    g.cuboid(c, Vec3::new(w + 0.006, r.height(), 0.003), 0.001, [0.022, 0.022, 0.024]);
                }
                let at = Transform::from_xyz(r.center().x, r.max.y, z);
                p.spawn((Mesh3d(meshes.add(g.mesh())), MeshMaterial3d(look.mat(Mat::Matte)), at, Flap(f, i)));
            }
        }
    });
    for h in &held {
        commands.entity(h).with_children(|p| {
            let at = Transform::from_xyz(0.15, -0.155, -0.40).with_rotation(Quat::from_euler(EulerRot::YXZ, -0.25, 0.42, 0.0));
            spawn_dish(p, &s, &look, From::Hand, at, false);
            for i in 0..HOLD {
                let at = at * Transform::from_xyz(0.0, 0.02, (i as f32 - 0.5) * 0.038);
                p.spawn((Mesh3d(s.shari[i as usize].clone()), MeshMaterial3d(rice.clone()), at, Count::HeldShari(i), NotShadowCaster));
                let at = at * Transform::from_xyz(0.0, i as f32 * 0.004, 0.0);
                p.spawn((Mesh3d(s.slice[0].clone()), MeshMaterial3d(fish.clone()), at, Count::HeldNeta(i), NotShadowCaster));
            }
        });
    }
}

/// ケースの `place` 番目にあるネタ `k` の、`n` 枚目の切り身の場所
fn slice_at(place: usize, k: usize, n: u16) -> Transform {
    // 下の段に半分、その上に少しずらして残り。上の段から減る
    let half = PAN / 2;
    let (col, row, up) = ((n % half) / 2, n % 2, (n / half) as f32);
    let r = |i| rnd(k as i32 * 100 + n as i32, i, 5) - 0.5;
    let at = Vec3::new((col as f32 - 3.5 + up * 0.12) * 0.0395, 0.012 + up * 0.013, (row as f32 - 0.5) * 0.122 + r(0) * 0.006);
    // 奥の1枚に寄りかからせ、広い面を手前へ向ける
    let turn = Quat::from_rotation_z(-0.36) * Quat::from_rotation_y(FRAC_PI_2 + r(1) * 0.12);
    pan(place) * Transform::from_translation(at).with_rotation(turn)
}

/// ケースの並びが変わったら、バットと切り身を新しい場所へ移す
fn arrange(g: Res<Game>, mut old: Local<Option<Case>>, mut q: Query<(&Count, &mut Transform)>) {
    if old.replace(g.world.case) == Some(g.world.case) {
        return;
    }
    for (c, mut t) in &mut q {
        match *c {
            Count::Slice(k, n) => *t = slice_at(g.world.place(Neta::ALL[k]), k, n),
            Count::Tray(k) => *t = pan(g.world.place(Neta::ALL[k])),
            _ => {}
        }
    }
}

fn see(on: bool) -> Visibility {
    if on { Visibility::Inherited } else { Visibility::Hidden }
}

fn counts(g: Res<Game>, me: Res<Me>, s: Res<Shapes>, mut q: Query<(&Count, &mut Visibility, &mut Mesh3d)>) {
    let w = &g.world;
    let hand = w.hands[me.0 as usize];
    for (c, mut vis, mut mesh) in &mut q {
        let on = match *c {
            Count::Table(i) => w.table[i],
            Count::Slice(k, n) => w.pans[k] > n,
            Count::Tray(_) => true,
            Count::Stack(n) => w.stack > n,
            Count::HeldShari(i) => matches!(hand, Hand::Shari(n) if n > i),
            Count::HeldNeta(i) => {
                if let Hand::Neta(k, _) = hand {
                    mesh.set_if_neq(Mesh3d(s.slice[k as usize].clone()));
                }
                matches!(hand, Hand::Neta(_, n) if n > i)
            }
        };
        vis.set_if_neq(see(on));
    }
}

/// レーンを走る皿の、発送からの進み（0〜1）。刻みの間を補う
fn progress(g: &Game, from: u32, over: f32) -> f32 {
    let over = if g.frozen { 0.0 } else { over };
    (((g.world.tick - from) as f32 - 1.0 + over) / TRAVEL as f32).clamp(0.0, 1.0)
}

fn dishes(
    g: Res<Game>,
    me: Res<Me>,
    s: Res<Shapes>,
    fixed: Res<Time<Fixed>>,
    mut views: Query<(&DishView, &mut Visibility, &mut Transform)>,
    mut parts: Query<(&mut Visibility, &mut Mesh3d), Without<DishView>>,
) {
    let w = &g.world;
    for (v, mut vis, mut at) in &mut views {
        let dish: Option<Dish> = match v.of {
            From::Spot(i) => w.spots[i],
            From::Lane(i) => w.lanes[i].map(|r| {
                at.translation = ride(i, r.seat, progress(&g, r.from, fixed.overstep_fraction()));
                r.dish
            }),
            From::Hand => match w.hands[me.0 as usize] {
                Hand::Dish(d) => Some(d),
                _ => None,
            },
        };
        vis.set_if_neq(see(dish.is_some()));
        let Some(d) = dish else { continue };
        for i in 0..KAN {
            if let Ok((mut vis, _)) = parts.get_mut(v.kan[i]) {
                vis.set_if_neq(see(d.kan[i].is_some()));
            }
            if let Ok((mut vis, mut mesh)) = parts.get_mut(v.neta[i]) {
                let n = d.kan[i].and_then(|k| k.0);
                vis.set_if_neq(see(n.is_some()));
                if let Some(n) = n {
                    mesh.set_if_neq(Mesh3d(s.neta[n as usize].clone()));
                }
            }
        }
    }
}

/// 次にできるシャリの場所が、にぎる頭の下に来るように台を回す
fn disc(g: Res<Game>, time: Res<Time>, mut turn: Local<f32>, mut q: Query<&mut Transform, With<Disc>>) {
    let Some(free) = g.world.table.iter().position(|s| !s) else { return };
    let want = PI - table_slot(free).1;
    let d = (want - *turn + PI).rem_euclid(TAU) - PI;
    *turn += d * (1.0 - (-time.delta_secs() * 9.0).exp());
    for mut t in &mut q {
        t.rotation = Quat::from_rotation_y(*turn);
    }
}

fn flaps(g: Res<Game>, fixed: Res<Time<Fixed>>, mut q: Query<(&Flap, &mut Transform)>) {
    for (f, mut t) in &mut q {
        let z = g.world.lanes[f.1].map(|r| ride(f.1, r.seat, progress(&g, r.from, fixed.overstep_fraction())).z);
        let open = z.map_or(0.0, |z| flap_open(f.0, z));
        t.set_if_neq(t.with_rotation(Quat::from_rotation_x(open * 1.35)));
    }
}
