//! 厨房の動かない形。寸法は layout.rs、目標の写真は docs/ref/kitchen.webp。
//! 写真のロボットは実在の製品なので、形はまねず、働き（ホッパー、回る台）だけを同じにする。

use crate::layout::*;
use crate::look::{Batch, Look, Mat, TUBE, TUBES, down_light};
use crate::shape::{Rgb, WHITE};
use crate::signs::Sign;
use bevy::prelude::*;
use sim_core::{LANES, Neta};

const BLACK: Rgb = [0.012, 0.012, 0.013];
const DARK: Rgb = [0.05, 0.05, 0.055];
const PALE: Rgb = [0.74, 0.74, 0.72];
/// ロボットの色
const TEAL: Rgb = [0.025, 0.16, 0.17];

/// 厨房だけの物。客席にいる間は隠す
#[derive(Component)]
pub struct Inside(pub Room);

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn spawn(mut commands: Commands, look: Res<Look>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut b = Batch::default();
    shell(&mut b);
    counter(&mut b);
    cabinets(&mut b);
    case(&mut b);
    robot(&mut b);
    monitor_arm(&mut b);
    lanes(&mut b);
    small(&mut b);
    island(&mut b);
    commands.spawn((Name::new("厨房"), Inside(Room::Kitchen), Transform::default(), Visibility::default())).with_children(
        |p| {
            b.spawn(p, &look, &mut meshes);
            for (i, t) in TUBES.iter().enumerate() {
                let c = Color::linear_rgb(0.98, 1.0, 0.97);
                p.spawn(down_light(v(t.0, CEIL - 0.06, t.1), 17_000.0, c, i < 3));
            }
            // ネタケースの中の灯り
            for x in [CASE_MID - 0.42, CASE_MID + 0.42] {
                p.spawn((
                    PointLight { intensity: 900.0, range: 1.4, radius: 0.05, color: Color::linear_rgb(1.0, 0.98, 0.93), ..default() },
                    Transform::from_xyz(x, 1.86, 0.36),
                ));
            }
        },
    );
    // 壁の間の、レーンの箱。どちらの部屋からも、扉が開いた一瞬だけ中が見える
    let mut b = Batch::default();
    ducts(&mut b);
    commands.spawn((Name::new("レーンの箱"), Transform::default(), Visibility::default())).with_children(|p| b.spawn(p, &look, &mut meshes));
}

/// 床、天井、壁。壁は目地で割ったステンレスの板
fn shell(b: &mut Batch) {
    let (w, d) = (X1 - X0, Z1);
    let mid = (X0 + X1) / 2.0;
    b.on(Mat::KitchenFloor).cuboid(v(mid, -0.05, d / 2.0), v(w, 0.1, d), 0.0, WHITE);
    b.on(Mat::Matte).cuboid(v(mid, CEIL + 0.05, d / 2.0), v(w, 0.1, d), 0.0, PALE);
    for r in wall_pieces((X0, X1), (0.0, CEIL)) {
        let c = r.center();
        b.on(Mat::Steel).cuboid(v(c.x, c.y, -WALL / 2.0), v(r.width(), r.height(), WALL), 0.0, WHITE);
    }
    b.on(Mat::Steel).cuboid(v(X0 - 0.03, CEIL / 2.0, d / 2.0), v(0.06, CEIL, d), 0.0, WHITE);
    b.on(Mat::Steel).cuboid(v(X1 + 0.03, CEIL / 2.0, d / 2.0), v(0.06, CEIL, d), 0.0, WHITE);
    b.on(Mat::Steel).cuboid(v(mid, CEIL / 2.0, d + 0.03), v(w, CEIL, 0.06), 0.0, WHITE);
    // 板の目地
    for x in [-2.0, -1.0, 1.55] {
        b.on(Mat::Matte).cuboid(v(x, CEIL / 2.0, 0.0), v(0.004, CEIL, 0.002), 0.0, DARK);
    }
    for z in [1.15, 2.3] {
        for x in [X0, X1] {
            b.on(Mat::Matte).cuboid(v(x, CEIL / 2.0, z), v(0.002, CEIL, 0.004), 0.0, DARK);
        }
    }
    // 床と壁の境の、立ち上がりのタイル
    let skirt = [0.30, 0.25, 0.19];
    b.on(Mat::Gloss).cuboid(v(X1 - 0.006, 0.05, d / 2.0), v(0.012, 0.10, d), 0.003, skirt);
    b.on(Mat::Gloss).cuboid(v(X0 + 0.006, 0.05, d / 2.0), v(0.012, 0.10, d), 0.003, skirt);
    for (x0, x1) in [(COUNTER_X1, DOOR_X - 0.47), (DOOR_X + 0.47, X1)] {
        b.on(Mat::Gloss).cuboid(v((x0 + x1) / 2.0, 0.05, 0.006), v(x1 - x0, 0.10, 0.012), 0.003, skirt);
    }
    // 天井の蛍光灯
    for (x, z) in TUBES {
        b.on(Mat::Matte).cuboid(v(x, CEIL - 0.02, z), v(TUBE.x * 2.0 + 0.08, 0.04, TUBE.y * 2.0 + 0.08), 0.01, PALE);
        for s in [-1.0, 1.0] {
            b.on(Mat::Lamp).cuboid(v(x, CEIL - 0.045, z + s * 0.055), v(TUBE.x * 2.0, 0.03, 0.05), 0.012, WHITE);
        }
    }
    // 床の排水の格子
    b.on(Mat::Matte).cuboid(v(0.4, 0.001, 1.62), v(1.6, 0.004, 0.16), 0.0, BLACK);
    for i in 0..66 {
        b.on(Mat::Steel).cuboid(v(-0.39 + i as f32 * 0.0243, 0.004, 1.62), v(0.009, 0.006, 0.16), 0.001, WHITE);
    }
    // 客席への扉。開いても客席は見えないので、開く絵はない
    let (at, _, _) = door(Room::Kitchen);
    b.on(Mat::Matte).cuboid(at - Vec3::Z * 0.02, v(0.94, 2.08, 0.05), 0.004, DARK);
    b.on(Mat::Steel).cuboid(at, v(0.88, 2.03, 0.05), 0.006, WHITE);
    b.on(Mat::Steel).rod(at + v(-0.36, -0.12, 0.06), at + v(-0.36, 0.18, 0.06), 0.010, WHITE);
    for y in [-0.12, 0.18] {
        b.on(Mat::Steel).rod(at + v(-0.36, y, 0.02), at + v(-0.36, y, 0.06), 0.008, WHITE);
    }
    front(b, Mat::Sign, at + v(0.0, 0.48, 0.027), Vec2::new(0.20, 0.05), Sign::ToHall);
}

/// 流しと作業台
fn counter(b: &mut Batch) {
    let (t, y) = (0.04, COUNTER_Y - 0.02);
    let (sx0, sx1, sz0, sz1) = (-2.90, -2.38, 0.16, 0.62);
    let g = b.on(Mat::Steel);
    let mut top = |x0: f32, x1: f32, z0: f32, z1: f32| {
        g.cuboid(v((x0 + x1) / 2.0, y, (z0 + z1) / 2.0), v(x1 - x0, t, z1 - z0), 0.006, WHITE);
    };
    top(X0, sx0, 0.0, COUNTER_Z);
    top(sx0, sx1, 0.0, sz0);
    top(sx0, sx1, sz1, COUNTER_Z);
    top(sx1, 0.985, 0.0, COUNTER_Z);
    top(0.99, COUNTER_X1, 0.0, COUNTER_Z);
    // 流しの内側
    let (mx, mz, deep) = ((sx0 + sx1) / 2.0, (sz0 + sz1) / 2.0, 0.22);
    g.cuboid(v(mx, y - deep, mz), v(sx1 - sx0, 0.01, sz1 - sz0), 0.0, WHITE);
    for (x, s) in [(sx0, -1.0), (sx1, 1.0)] {
        g.cuboid(v(x + s * 0.004, y - deep / 2.0, mz), v(0.008, deep, sz1 - sz0), 0.0, WHITE);
    }
    for (z, s) in [(sz0, -1.0), (sz1, 1.0)] {
        g.cuboid(v(mx, y - deep / 2.0, z + s * 0.004), v(sx1 - sx0, deep, 0.008), 0.0, WHITE);
    }
    // 蛇口
    g.rod(v(mx, COUNTER_Y, 0.09), v(mx, COUNTER_Y + 0.30, 0.09), 0.013, WHITE);
    g.rod(v(mx, COUNTER_Y + 0.30, 0.09), v(mx, COUNTER_Y + 0.33, 0.30), 0.011, WHITE);
    g.rod(v(mx, COUNTER_Y + 0.33, 0.30), v(mx, COUNTER_Y + 0.28, 0.31), 0.012, WHITE);
    g.rod(v(mx + 0.07, COUNTER_Y, 0.09), v(mx + 0.07, COUNTER_Y + 0.06, 0.09), 0.012, WHITE);
    // 奥の立ち上がり
    let (mid, long) = ((X0 + COUNTER_X1) / 2.0, COUNTER_X1 - X0);
    g.cuboid(v(mid, COUNTER_Y + 0.04, 0.008), v(long, 0.08, 0.016), 0.004, WHITE);

    // 下の箱、けこみ
    b.on(Mat::Matte).cuboid(v(mid - 0.01, 0.46, COUNTER_Z / 2.0), v(long - 0.02, 0.68, COUNTER_Z - 0.10), 0.0, DARK);
    // 通路の側の横板
    b.on(Mat::Steel).cuboid(v(COUNTER_X1 - 0.016, 0.46, COUNTER_Z / 2.0 - 0.014), v(0.02, 0.69, COUNTER_Z - 0.03), 0.004, WHITE);
    b.on(Mat::Matte).cuboid(v(mid - 0.05, 0.06, COUNTER_Z / 2.0 - 0.06), v(long - 0.10, 0.12, COUNTER_Z - 0.18), 0.0, BLACK);
    let front = COUNTER_Z - 0.043;
    // 冷蔵庫の扉と、横の機械の格子
    for (x0, x1, cold) in [(-2.98, -2.30, false), (-2.29, -1.42, false), (-0.92, -0.10, true), (-0.09, 0.73, true), (1.24, 1.83, false)] {
        let (x, w) = ((x0 + x1) / 2.0, x1 - x0 - 0.008);
        b.on(Mat::Steel).cuboid(v(x, 0.46, front), v(w, 0.66, 0.03), 0.006, WHITE);
        if cold {
            b.on(Mat::Matte).cuboid(v(x, 0.735, front + 0.012), v(w * 0.42, 0.045, 0.012), 0.004, BLACK);
            b.on(Mat::Steel).cuboid(v(x, 0.757, front + 0.022), v(w * 0.46, 0.014, 0.024), 0.006, WHITE);
        } else {
            b.on(Mat::Matte).cuboid(v(x + w * 0.42, 0.48, front + 0.0155), v(0.018, 0.13, 0.002), 0.0, BLACK);
        }
    }
    for x in [-1.17, 0.98] {
        b.on(Mat::Matte).cuboid(v(x, 0.46, front - 0.004), v(0.47, 0.66, 0.02), 0.004, [0.10, 0.10, 0.105]);
        for i in 0..13 {
            let at = v(x, 0.19 + i as f32 * 0.028, front + 0.008);
            b.on(Mat::Matte).cuboid(at, v(0.40, 0.012, 0.012), 0.003, BLACK);
        }
        b.on(Mat::Gloss).cuboid(v(x, 0.68, front + 0.006), v(0.30, 0.09, 0.012), 0.004, BLACK);
        for (i, on) in [true, true, false].into_iter().enumerate() {
            let at = v(x - 0.05 + i as f32 * 0.03, 0.69, front + 0.013);
            b.on(if on { Mat::Cool } else { Mat::Matte }).cuboid(at, v(0.012, 0.018, 0.002), 0.0, DARK);
        }
    }
    for x in [-2.9, -1.4, 1.2, COUNTER_X1 - 0.06] {
        b.on(Mat::Steel).rod(v(x, 0.0, COUNTER_Z - 0.10), v(x, 0.13, COUNTER_Z - 0.10), 0.018, WHITE);
    }
}

/// 上の吊り戸棚
fn cabinets(b: &mut Batch) {
    let (y, h, z) = (2.24, 0.54, 0.40);
    b.on(Mat::Matte).cuboid(v(-1.0, y, z / 2.0), v(3.96, h - 0.02, z - 0.02), 0.0, DARK);
    for i in 0..4 {
        let x = -2.49 + i as f32 * 0.993;
        b.on(Mat::Steel).cuboid(v(x, y + 0.01, z), v(0.985, h - 0.07, 0.022), 0.004, WHITE);
        let side = if i % 2 == 0 { 0.42 } else { -0.42 };
        b.on(Mat::Matte).cuboid(v(x + side, y, z + 0.0115), v(0.035, 0.15, 0.002), 0.0, BLACK);
        b.on(Mat::Steel).cuboid(v(x + side, y, z + 0.012), v(0.012, 0.12, 0.006), 0.002, WHITE);
    }
    b.on(Mat::Steel).cuboid(v(-1.0, y - h / 2.0 + 0.012, z / 2.0 + 0.012), v(3.98, 0.03, z + 0.022), 0.005, WHITE);
    b.on(Mat::Steel).cuboid(v(-1.0, y + h / 2.0, z / 2.0 + 0.012), v(3.98, 0.03, z + 0.022), 0.005, WHITE);
    b.on(Mat::Steel).cuboid(v(0.985, y, z / 2.0), v(0.014, h, z + 0.02), 0.003, WHITE);
}

/// 3段のネタケース。バットの中の切り身は show.rs が置く
fn case(b: &mut Batch) {
    let (x0, x1) = CASE_X;
    let (mx, w, top, deep) = ((x0 + x1) / 2.0, x1 - x0, 1.96, 0.42);
    for x in [x0, x1] {
        b.on(Mat::Steel).cuboid(v(x, (COUNTER_Y + top) / 2.0, deep / 2.0), v(0.025, top - COUNTER_Y, deep), 0.004, WHITE);
    }
    b.on(Mat::Steel).cuboid(v(mx, (COUNTER_Y + top) / 2.0, 0.012), v(w, top - COUNTER_Y, 0.02), 0.0, WHITE);
    b.on(Mat::Steel).cuboid(v(mx, top - 0.055, deep / 2.0 + 0.012), v(w + 0.03, 0.11, deep + 0.024), 0.008, WHITE);
    b.on(Mat::Lamp).cuboid(v(mx, top - 0.115, deep - 0.035), v(w - 0.10, 0.012, 0.022), 0.004, WHITE);
    b.on(Mat::Matte).cuboid(v(x1 - 0.16, top - 0.05, deep + 0.0245), v(0.13, 0.05, 0.002), 0.0, PALE);
    for y in TIERS {
        b.move_to(Transform::from_xyz(mx, y + 0.028, 0.235).with_rotation(Quat::from_rotation_x(PAN_TILT)));
        b.on(Mat::Steel).cuboid(Vec3::ZERO, v(w - 0.03, 0.008, 0.33), 0.002, WHITE);
        b.on(Mat::Steel).cuboid(v(0.0, -0.010, 0.166), v(w - 0.03, 0.036, 0.010), 0.003, WHITE);
    }
    for k in 0..Neta::N {
        for half in 0..2 {
            b.move_to(pan(k, half));
            tray(b, Vec2::new(0.350, 0.270), 0.038);
        }
    }
    b.move_to(Transform::IDENTITY);
}

/// ステンレスのバット。原点は底の中心
fn tray(b: &mut Batch, size: Vec2, deep: f32) {
    let g = b.on(Mat::Steel);
    let (w, d) = (size.x, size.y);
    g.cuboid(v(0.0, -0.002, 0.0), v(w - 0.02, 0.004, d - 0.02), 0.002, WHITE);
    for s in [-1.0, 1.0] {
        g.cuboid(v(s * (w / 2.0 - 0.008), deep / 2.0, 0.0), v(0.004, deep, d - 0.02), 0.001, WHITE);
        g.cuboid(v(0.0, deep / 2.0, s * (d / 2.0 - 0.008)), v(w - 0.02, deep, 0.004), 0.001, WHITE);
        g.cuboid(v(s * (w / 2.0 - 0.003), deep, 0.0), v(0.014, 0.004, d), 0.002, WHITE);
        g.cuboid(v(0.0, deep, s * (d / 2.0 - 0.003)), v(w, 0.004, 0.014), 0.002, WHITE);
    }
}

/// シャリのロボット。回る台とシャリは show.rs
fn robot(b: &mut Batch) {
    let x = ROBOT.x;
    // 台座。回る台を囲む丸い縁
    b.on(Mat::Gloss).cuboid(v(x, 0.905, 0.34), v(0.46, 0.09, 0.46), 0.028, PALE);
    let rim = [(0.0, 0.0), (0.185, 0.0), (0.200, 0.012), (0.200, 0.070), (0.190, 0.082), (0.176, 0.082), (0.172, 0.076), (0.0, 0.076)];
    b.on(Mat::Gloss).lathe(v(x, 0.865, ROBOT.z), &rim, 56, PALE);
    // 胴と、張り出した頭
    b.on(Mat::Gloss).cuboid(v(x, 1.17, 0.235), v(0.42, 0.50, 0.33), 0.035, PALE);
    b.on(Mat::Gloss).cuboid(v(x, 1.285, 0.375), v(0.35, 0.225, 0.27), 0.045, TEAL);
    b.on(Mat::Steel).rod(v(x, 1.10, 0.455), v(x, 1.18, 0.455), 0.040, WHITE);
    b.on(Mat::Matte).cuboid(v(x, 1.093, 0.455), v(0.066, 0.018, 0.040), 0.006, PALE);
    // 操作の画面
    b.on(Mat::Gloss).cuboid(v(x - 0.035, 1.305, 0.511), v(0.17, 0.105, 0.012), 0.005, BLACK);
    b.on(Mat::Cool).cuboid(v(x - 0.035, 1.305, 0.5175), v(0.145, 0.082, 0.002), 0.0, WHITE);
    b.on(Mat::Gloss).lathe(v(x + 0.115, 1.22, 0.49), &[(0.0, 0.0), (0.016, 0.0), (0.016, 0.03), (0.0, 0.03)], 24, [0.55, 0.02, 0.02]);
    // ホッパー。上が広い器とふた
    b.on(Mat::Gloss).taper(v(x, 1.42, 0.25), Vec2::new(0.24, 0.20), Vec2::new(0.50, 0.38), 0.20, PALE);
    b.on(Mat::Gloss).cuboid(v(x, 1.633, 0.25), v(0.53, 0.030, 0.41), 0.012, PALE);
    b.on(Mat::Gloss).cuboid(v(x, 1.655, 0.25), v(0.16, 0.022, 0.035), 0.009, PALE);
    let (c, h) = (v(x, 1.522, 0.402), Vec2::new(0.11, 0.0275));
    let lean = 0.045 * 0.55;
    b.on(Mat::Sign).sheet(
        [c + v(-h.x, -h.y, -lean / 2.0), c + v(h.x, -h.y, -lean / 2.0), c + v(h.x, h.y, lean / 2.0), c + v(-h.x, h.y, lean / 2.0)],
        Sign::Rice.uv(),
        WHITE,
    );
}

/// タブレットの枠と、ケースの横板から出る腕。画面は ui.rs
fn monitor_arm(b: &mut Batch) {
    b.move_to(monitor());
    let h = MONITOR_HALF;
    b.on(Mat::Gloss).cuboid(v(0.0, 0.0, -0.016), v(h.x * 2.0 + 0.036, h.y * 2.0 + 0.036, 0.030), 0.012, BLACK);
    b.move_to(Transform::IDENTITY);
    let side = v(CASE_X.1 + 0.0125, MONITOR.y, 0.20);
    let (back, elbow) = (monitor().transform_point(-Vec3::Z * 0.03), side + v(0.115, 0.0, 0.05));
    let g = b.on(Mat::Matte);
    g.cuboid(side + Vec3::X * 0.005, v(0.010, 0.12, 0.09), 0.003, BLACK);
    g.rod(side, elbow, 0.013, BLACK);
    g.rod(elbow - Vec3::Y * 0.022, elbow + Vec3::Y * 0.022, 0.019, BLACK);
    g.rod(elbow, back, 0.013, BLACK);
}

/// レーンの台、口の枠、札
fn lanes(b: &mut Batch) {
    for i in 0..LANES {
        let c = lane(i);
        let z1 = 0.37;
        b.on(Mat::Matte).cuboid(v(c.x, c.y - 0.012, z1 / 2.0 - 0.02), v(0.165, 0.024, z1 + 0.02), 0.004, BLACK);
        for s in [-1.0, 1.0] {
            let at = v(c.x + s * 0.094, c.y - 0.010, z1 / 2.0);
            b.on(Mat::Steel).cuboid(at, v(0.018, 0.040, z1), 0.005, WHITE);
            b.on(Mat::Steel).rod(v(c.x + s * 0.085, c.y - 0.03, 0.02), v(c.x + s * 0.085, c.y - 0.055, 0.0), 0.006, WHITE);
        }
        b.on(Mat::Steel).cuboid(v(c.x, c.y - 0.012, z1), v(0.206, 0.040, 0.018), 0.005, WHITE);
        // 口のふち
        let m = mouth(i);
        for (x, w) in [(m.min.x - 0.007, 0.014), (m.max.x + 0.007, 0.014)] {
            b.on(Mat::Steel).cuboid(v(x, m.center().y, 0.004), v(w, m.height() + 0.028, 0.012), 0.003, WHITE);
        }
        b.on(Mat::Steel).cuboid(v(c.x, m.max.y + 0.007, 0.004), v(m.width(), 0.014, 0.012), 0.003, WHITE);
        let (s, h) = (v(c.x, m.max.y + 0.042, 0.012), Vec2::new(0.112, 0.028));
        front(b, Mat::Sign, s, h, Sign::Goal(i % 2));
    }
    let at = v(LANE_MID, 1.76, 0.045);
    b.on(Mat::Matte).cuboid(at - Vec3::Z * 0.024, v(0.70, 0.19, 0.045), 0.006, PALE);
    front(b, Mat::SignLit, at, Vec2::new(0.335, 0.08375), Sign::Main);
}
/// 正面（+z）を向いた札
fn front(b: &mut Batch, m: Mat, c: Vec3, h: Vec2, s: Sign) {
    let p = |x: f32, y: f32| c + v(x * h.x, y * h.y, 0.0);
    b.on(m).sheet([p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)], s.uv(), WHITE);
}

/// 壁の間の箱。となりのレーンへ、光も視線も抜けない
fn ducts(b: &mut Batch) {
    let (z0, z1) = (HALL_Z + WALL, -WALL);
    let (z, d) = ((z0 + z1) / 2.0, z1 - z0);
    let g = b.on(Mat::Matte);
    for i in 0..LANES {
        let m = mouth(i).inflate(0.02);
        let c = m.center();
        for s in [-1.0, 1.0] {
            g.cuboid(v(c.x + s * (m.width() / 2.0 + 0.004), c.y, z), v(0.008, m.height() + 0.016, d), 0.0, BLACK);
            g.cuboid(v(c.x, c.y + s * (m.height() / 2.0 + 0.004), z), v(m.width(), 0.008, d), 0.0, BLACK);
        }
        g.cuboid(v(c.x, lane(i).y - 0.004, z), v(0.165, 0.008, d + WALL * 2.0), 0.0, BLACK);
    }
}

/// 台の上の小物と、後ろのゴミ箱
fn small(b: &mut Batch) {
    bin(b);
    // 手袋の箱と、白いふたの保存容器
    b.on(Mat::Gloss).cuboid(v(1.72, COUNTER_Y + 0.045, 0.24), v(0.12, 0.09, 0.24), 0.004, [0.10, 0.28, 0.42]);
    for (i, x) in [1.46, 1.46].into_iter().enumerate() {
        let y = COUNTER_Y + 0.045 + i as f32 * 0.098;
        b.on(Mat::Gloss).cuboid(v(x, y, 0.20), v(0.20, 0.08, 0.15), 0.012, [0.62, 0.66, 0.64]);
        b.on(Mat::Gloss).cuboid(v(x, y + 0.044, 0.20), v(0.208, 0.012, 0.158), 0.005, PALE);
    }
    // たたんだ布巾
    b.on(Mat::Matte).cuboid(v(1.42, COUNTER_Y + 0.008, 0.76), v(0.16, 0.016, 0.10), 0.007, [0.55, 0.62, 0.66]);
    b.on(Mat::Matte).cuboid(v(1.42, COUNTER_Y + 0.020, 0.76), v(0.155, 0.010, 0.096), 0.005, PALE);
}

/// ゴミ箱。口へ向かって少し広がる、白い角丸の箱。内側のふちに黒い持ち手、外側に袋の引っ掛け
fn bin(b: &mut Batch) {
    const SHELL: Rgb = [0.80, 0.80, 0.79];
    let h = |x: f32, z: f32| Vec2::new(x, z);
    let shell = [
        (h(0.0, 0.0), 0.0, 0.004),
        (h(0.150, 0.100), 0.045, 0.004),
        (h(0.158, 0.108), 0.050, 0.0),
        (h(0.166, 0.115), 0.054, 0.012),
        (h(0.189, 0.133), 0.058, 0.578),
        (h(0.204, 0.147), 0.070, 0.584),
        (BIN_HALF, 0.072, 0.602),
        (h(0.203, 0.146), 0.069, BIN_TOP),
        (h(0.187, 0.130), 0.056, BIN_TOP),
        (h(0.184, 0.128), 0.054, 0.560),
        (h(0.162, 0.111), 0.050, 0.020),
        (h(0.0, 0.0), 0.0, 0.016),
    ];
    b.on(Mat::Gloss).loft(BIN, &shell, SHELL);
    // 持ち手。ふちの内側に寝かせた黒い輪で、左右の軸の所だけ切れている
    let grip = [
        (h(0.1865, 0.1295), 0.055, 0.590),
        (h(0.1865, 0.1295), 0.055, BIN_TOP + 0.004),
        (h(0.176, 0.119), 0.046, BIN_TOP + 0.004),
        (h(0.175, 0.118), 0.045, 0.590),
    ];
    b.on(Mat::Gloss).loft(BIN, &grip, BLACK);
    for s in [-1.0, 1.0] {
        let at = BIN + v(s * 0.181, BIN_TOP - 0.004, 0.0);
        b.on(Mat::Gloss).cuboid(at, v(0.016, 0.022, 0.030), 0.004, SHELL);
        // 引っ掛け。短い棒と、2本の足
        let out = BIN + v(0.0, 0.545, s * 0.141);
        b.on(Mat::Gloss).cuboid(out, v(0.092, 0.020, 0.020), 0.004, SHELL);
        for x in [-0.040, 0.040] {
            b.on(Mat::Gloss).cuboid(out + v(x, -0.018, 0.0), v(0.007, 0.040, 0.020), 0.002, SHELL);
        }
    }
}

/// 手前の台
fn island(b: &mut Batch) {
    let (x0, x1, z0, z1) = (0.9, X1, 2.45, Z1);
    let c = v((x0 + x1) / 2.0, 0.0, (z0 + z1) / 2.0);
    let s = v(x1 - x0, 0.0, z1 - z0);
    b.on(Mat::Steel).cuboid(c + Vec3::Y * 0.83, s + Vec3::Y * 0.04, 0.006, WHITE);
    b.on(Mat::Steel).cuboid(c + Vec3::Y * 0.25, s * 0.96 + Vec3::Y * 0.025, 0.004, WHITE);
    for x in [x0 + 0.05, x1 - 0.05] {
        for z in [z0 + 0.05, z1 - 0.05] {
            b.on(Mat::Steel).rod(v(x, 0.0, z), v(x, 0.82, z), 0.020, WHITE);
        }
    }
    // 発泡の箱と、重ねた番重
    b.on(Mat::Matte).cuboid(v(1.35, 0.39, 2.95), v(0.55, 0.25, 0.40), 0.02, PALE);
    for i in 0..3 {
        let at = v(2.35, 0.33 + i as f32 * 0.125, 2.93);
        b.on(Mat::Gloss).cuboid(at, v(0.62, 0.115, 0.42), 0.012, [0.05, 0.20, 0.42]);
    }
}
