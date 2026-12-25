//! 客席の動かない形。寸法は layout.rs、目標の写真は docs/ref/hall1〜4.jpg。
//! レーンの島が厨房の壁からまっすぐ伸び、右がカウンター席、左がボックス席。左の窓ぎわにもう1列ある。

use crate::kitchen::Inside;
use crate::layout::*;
use crate::look::{Batch, Look, Mat, down_light};
use crate::shape::{DISH_STEP, Rgb, WHITE, rnd};
use crate::signs::Sign;
use bevy::prelude::*;
use sim_core::{COUNTER, SEATS};

const ASH: Rgb = [0.72, 0.62, 0.48];
const OAK: Rgb = [0.52, 0.31, 0.12];
const TOP: Rgb = [0.78, 0.76, 0.71];
const NAVY: Rgb = [0.012, 0.020, 0.055];
const LIME: Rgb = [0.40, 0.44, 0.035];
const GRAY: Rgb = [0.17, 0.165, 0.165];
const PAINT: Rgb = [0.70, 0.68, 0.64];
const BLACK: Rgb = [0.012, 0.012, 0.013];

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

pub fn spawn(mut commands: Commands, look: Res<Look>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut b = Batch::default();
    shell(&mut b);
    spine(&mut b);
    for seat in 1..=COUNTER {
        stool(&mut b, seat);
    }
    for seat in COUNTER + 1..=SEATS {
        booth(&mut b, SPINE_X.0, -1.0, seat_z(seat), seat, seat == SEATS);
    }
    // 窓ぎわの列。レーンは通っていない飾り
    for i in 0..6 {
        booth(&mut b, HALL_LO.x, 1.0, -2.85 - i as f32 * BOOTH, 21 + i as u8, i == 5);
    }
    // 格子の間仕切り
    for i in [2, 4] {
        lattice(&mut b, HALL_DX + 0.95, seat_z(COUNTER + 1 + i) + BOOTH / 2.0);
    }
    lattice(&mut b, HALL_DX - 4.85, -2.85 - 1.5 * BOOTH);
    commands.spawn((Name::new("客席"), Inside(Room::Hall), Transform::default(), Visibility::default())).with_children(|p| {
        b.spawn(p, &look, &mut meshes);
        let warm = Color::linear_rgb(1.0, 0.86, 0.68);
        for (i, (x, z)) in [(-2.2, -2.8), (-2.2, -6.0), (-2.2, -9.2), (3.2, -2.8), (3.2, -6.0), (3.2, -9.2)].into_iter().enumerate() {
            p.spawn(down_light(v(HALL_DX + x, HALL_HI.y - 0.05, z), 19_000.0, warm, i % 3 != 2));
        }
        // 窓からの昼の光
        for z in [-3.6, -6.6, -9.4] {
            p.spawn((
                PointLight { intensity: 26_000.0, range: 6.0, radius: 0.3, color: Color::linear_rgb(0.84, 0.94, 1.0), ..default() },
                Transform::from_xyz(HALL_LO.x + 0.35, 1.95, z),
            ));
        }
    });
}

fn shell(b: &mut Batch) {
    let (lo, hi) = (HALL_LO, HALL_HI);
    let (s, c) = (hi - lo, (lo + hi) / 2.0);
    b.on(Mat::HallFloor).cuboid(v(c.x, -0.05, c.z), v(s.x, 0.1, s.z), 0.0, WHITE);
    b.on(Mat::Matte).cuboid(v(c.x, hi.y + 0.05, c.z), v(s.x, 0.1, s.z), 0.0, PAINT);
    // 厨房との壁。口のほかは、すき間なくふさぐ
    for r in wall_pieces((lo.x, hi.x), (0.0, hi.y)) {
        let k = r.center();
        b.on(Mat::Matte).cuboid(v(k.x, k.y, HALL_Z + WALL / 2.0), v(r.width(), r.height(), WALL), 0.0, PAINT);
    }
    // 腰の高さまでの木の板。レーンの島と扉は避ける
    for (x0, x1) in [(lo.x, HALL_DX - 3.9), (HALL_DX - 2.9, SPINE_X.0), (SPINE_X.1, hi.x)] {
        b.on(Mat::Wood).cuboid(v((x0 + x1) / 2.0, 0.55, HALL_Z - 0.01), v(x1 - x0, 1.10, 0.02), 0.003, ASH);
        b.on(Mat::Wood).cuboid(v((x0 + x1) / 2.0, 1.115, HALL_Z - 0.018), v(x1 - x0, 0.03, 0.036), 0.006, ASH);
    }
    b.on(Mat::Matte).cuboid(v(hi.x + 0.03, c.y, c.z), v(0.06, s.y, s.z), 0.0, PAINT);
    b.on(Mat::Wood).cuboid(v(hi.x - 0.01, 0.55, c.z), v(0.02, 1.10, s.z), 0.0, ASH);
    b.on(Mat::Matte).cuboid(v(c.x, c.y, lo.z - 0.03), v(s.x, s.y, 0.06), 0.0, PAINT);
    // 奥の壁の、木の棚
    b.on(Mat::Wood).cuboid(v(HALL_DX - 0.2, 1.4, lo.z + 0.16), v(2.4, 2.8, 0.32), 0.004, OAK);
    for x in [HALL_DX - 0.8, HALL_DX + 0.4] {
        b.on(Mat::Wood).cuboid(v(x, 1.35, lo.z + 0.325), v(1.19, 1.25, 0.018), 0.004, OAK);
        b.on(Mat::Wood).cuboid(v(x, 0.36, lo.z + 0.325), v(1.19, 0.68, 0.018), 0.004, OAK);
    }
    // 窓の側の壁
    let (y0, y1) = (1.38, 2.36);
    b.on(Mat::Matte).cuboid(v(lo.x - 0.03, y0 / 2.0, c.z), v(0.06, y0, s.z), 0.0, PAINT);
    b.on(Mat::Matte).cuboid(v(lo.x - 0.03, (y1 + hi.y) / 2.0, c.z), v(0.06, hi.y - y1, s.z), 0.0, PAINT);
    b.on(Mat::Day).cuboid(v(lo.x - 0.07, (y0 + y1) / 2.0, c.z), v(0.02, y1 - y0, s.z), 0.0, WHITE);
    for y in [y0, 1.98, y1] {
        b.on(Mat::Matte).cuboid(v(lo.x - 0.01, y, c.z), v(0.07, 0.05, s.z), 0.004, BLACK);
    }
    for i in 0..=7 {
        let z = lo.z + s.z * i as f32 / 7.0;
        b.on(Mat::Matte).cuboid(v(lo.x - 0.01, (y0 + y1) / 2.0, z), v(0.07, y1 - y0, 0.055), 0.004, BLACK);
    }
    // 天井の埋め込みの灯りと、空調
    for i in 0..6 {
        for j in 0..6 {
            let at = v(HALL_DX - 4.7 + i as f32 * 1.85, hi.y, -2.0 - j as f32 * 1.75);
            b.on(Mat::Matte).lathe(at - Vec3::Y * 0.006, &[(0.052, 0.0), (0.072, 0.0), (0.074, 0.006)], 28, [0.8, 0.8, 0.78]);
            b.on(Mat::Warm).lathe(at - Vec3::Y * 0.004, &[(0.0, 0.0), (0.054, 0.0)], 28, WHITE);
        }
    }
    for (x, z) in [(-2.4, -4.4), (3.3, -7.8)] {
        let at = v(HALL_DX + x, hi.y - 0.015, z);
        b.on(Mat::Gloss).cuboid(at, v(0.84, 0.03, 0.84), 0.010, PAINT);
        for i in 0..7 {
            b.on(Mat::Matte).cuboid(at + v(0.0, -0.016, -0.18 + i as f32 * 0.06), v(0.42, 0.004, 0.022), 0.0, GRAY);
        }
        for (dx, dz, w, d) in [(0.34, 0.0, 0.05, 0.56), (-0.34, 0.0, 0.05, 0.56), (0.0, 0.34, 0.56, 0.05), (0.0, -0.34, 0.56, 0.05)] {
            b.on(Mat::Matte).cuboid(at + v(dx, -0.016, dz), v(w, 0.004, d), 0.0, GRAY);
        }
    }
    // 従業員用の扉
    let (at, _, _) = door(Room::Hall);
    b.on(Mat::Wood).cuboid(at + Vec3::Z * 0.012, v(1.0, 2.10, 0.04), 0.005, OAK);
    b.on(Mat::Matte).cuboid(at - Vec3::Z * 0.006, v(0.88, 2.02, 0.04), 0.005, [0.45, 0.42, 0.36]);
    b.on(Mat::Steel).rod(at + v(0.35, -0.10, -0.07), at + v(0.35, 0.14, -0.07), 0.011, WHITE);
    back(b, Mat::Sign, at + v(0.0, 0.42, -0.0275), Vec2::new(0.19, 0.0475), Sign::Staff);
    back(b, Mat::Sign, v(HALL_DX + 4.4, 2.32, HALL_Z - 0.012), Vec2::new(0.18, 0.06), Sign::Exit);
}
/// 客席の側（-z）を向いた札
fn back(b: &mut Batch, m: Mat, c: Vec3, h: Vec2, s: Sign) {
    let p = |x: f32, y: f32| c + v(-x * h.x, y * h.y, 0.0);
    b.on(m).sheet([p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)], s.uv(), WHITE);
}
/// 好きな向きの札。`right` は見る人から見た右
fn plate(b: &mut Batch, m: Mat, c: Vec3, right: Vec3, up: Vec3, s: Sign) {
    b.on(m).sheet([c - right - up, c + right - up, c + right + up, c - right + up], s.uv(), WHITE);
}

/// レーンの島。2段の皿の道が、左右に1本ずつ
fn spine(b: &mut Batch) {
    let (x0, x1) = SPINE_X;
    let (cx, w) = ((x0 + x1) / 2.0, x1 - x0);
    let (z, d) = ((HALL_Z + SPINE_END) / 2.0, HALL_Z - SPINE_END);
    b.on(Mat::Wood).cuboid(v(cx, 0.50, z), v(w - 0.02, 1.0, d), 0.003, ASH);
    b.on(Mat::Matte).cuboid(v(cx, 0.04, z), v(w, 0.08, d + 0.01), 0.0, GRAY);
    // 段の板と、皿の道
    for y in LANE_Y {
        b.on(Mat::Wood).cuboid(v(cx, y - 0.032, z), v(w, 0.036, d), 0.005, ASH);
        for x in LANE_X {
            b.on(Mat::Gloss).cuboid(v(x, y - 0.008, z), v(0.170, 0.016, d), 0.003, [0.66, 0.67, 0.66]);
        }
        // まん中の、うしろから光る曇りガラス
        b.on(Mat::Lamp).cuboid(v(cx, y + 0.198, z), v(0.05, 0.012, d - 0.06), 0.003, WHITE);
        b.on(Mat::Frost).cuboid(v(cx, y + 0.10, z), v(0.012, 0.20, d - 0.04), 0.0, WHITE);
    }
    // 上の棚。湯のみとおしぼりが並ぶ
    b.on(Mat::Wood).cuboid(v(cx, 1.575, z), v(w + 0.04, 0.055, d), 0.008, ASH);
    let n = 7;
    for i in 0..=n {
        let pz = HALL_Z - 0.03 - (d - 0.06) * i as f32 / n as f32;
        b.on(Mat::Wood).cuboid(v(cx, 1.30, pz), v(0.07, 0.56, 0.05), 0.004, ASH);
    }
    b.on(Mat::Wood).cuboid(v(cx, 0.80, SPINE_END - 0.02), v(w + 0.04, 1.60, 0.04), 0.006, ASH);
    plate(b, Mat::Sign, v(cx, 1.20, SPINE_END - 0.042), Vec3::NEG_X * 0.26, Vec3::Y * 0.065, Sign::Range);
    for seat in COUNTER + 1..=SEATS {
        cups(b, v(cx, 1.603, seat_z(seat) + 0.10), seat as i32);
    }
}

/// 伏せた湯のみの山と、はし箱
fn cups(b: &mut Batch, at: Vec3, seed: i32) {
    b.on(Mat::Wood).cuboid(at + Vec3::Y * 0.006, v(0.32, 0.012, 0.50), 0.004, ASH);
    let cup = [(0.0, 0.0), (0.036, 0.0), (0.038, 0.004), (0.037, 0.022), (0.0365, 0.030), (0.034, 0.070), (0.030, 0.078), (0.020, 0.080), (0.020, 0.084), (0.0, 0.084)];
    for i in 0..4 {
        for j in 0..6 {
            for k in 0..2 {
                if k == 1 && rnd(seed, i * 7 + j, 2) < 0.25 {
                    continue;
                }
                let p = at + v(-0.117 + i as f32 * 0.078, 0.012 + k as f32 * 0.085, -0.20 + j as f32 * 0.080);
                b.on(Mat::Gloss).lathe_tint(p, &cup, 14, |s, _| if s == 3 { [0.55, 0.60, 0.66] } else { [0.012, 0.045, 0.13] });
            }
        }
    }
}

/// 卓上の物。`out` は、レーンから客のほうへの向き（x の符号）
fn table_set(b: &mut Batch, at: Vec3, out: f32) {
    let bottle = [(0.0, 0.0), (0.024, 0.0), (0.025, 0.004), (0.025, 0.075), (0.012, 0.095), (0.012, 0.118), (0.0, 0.118)];
    for (i, c) in [[0.10, 0.02, 0.01], [0.02, 0.012, 0.01], [0.60, 0.55, 0.42]].into_iter().enumerate() {
        let p = at + v(out * 0.06, 0.0, 0.10 + i as f32 * 0.058);
        b.on(Mat::Gloss).lathe_tint(p, &bottle, 20, |s, _| if s >= 4 { [0.75, 0.74, 0.70] } else { c });
    }
    // ガリの箱と、はし箱
    b.on(Mat::Wood).cuboid(at + v(out * 0.20, 0.035, 0.20), v(0.12, 0.07, 0.11), 0.004, ASH);
    b.on(Mat::Gloss).cuboid(at + v(out * 0.20, 0.073, 0.20), v(0.10, 0.006, 0.09), 0.002, [0.62, 0.62, 0.58]);
    b.on(Mat::Wood).cuboid(at + v(out * 0.16, 0.03, 0.02), v(0.25, 0.06, 0.085), 0.004, ASH);
    b.on(Mat::Matte).cuboid(at + v(out * 0.16, 0.0605, 0.02), v(0.22, 0.002, 0.055), 0.0, GRAY);
}
/// 注文の画面。`face` のほうを向く
fn tablet(b: &mut Batch, at: Vec3, face: Vec3) {
    let r = Quat::from_rotation_arc(Vec3::Z, face.normalize()) * Quat::from_rotation_x(-0.35);
    b.move_to(Transform::from_translation(at + Vec3::Y * 0.105).with_rotation(r));
    b.on(Mat::Gloss).cuboid(Vec3::ZERO, v(0.27, 0.19, 0.014), 0.007, [0.70, 0.71, 0.71]);
    plate(b, Mat::SignLit, v(0.0, 0.0, 0.0075), Vec3::X * 0.122, Vec3::Y * 0.084, Sign::Tablet);
    b.on(Mat::Matte).cuboid(v(0.0, -0.08, -0.05), v(0.08, 0.02, 0.10), 0.004, GRAY);
    b.move_to(Transform::IDENTITY);
}

/// カウンター席1つ
fn stool(b: &mut Batch, seat: u8) {
    let (z, x0, x1) = (seat_z(seat), SPINE_X.1, HALL_DX + 3.02);
    let y = 0.72;
    b.on(Mat::Wood).cuboid(v((x0 + x1) / 2.0, y - 0.02, z), v(x1 - x0, 0.04, STOOL), 0.0, TOP);
    b.on(Mat::Gloss).cuboid(v(x1 + 0.004, y - 0.02, z), v(0.012, 0.044, STOOL), 0.004, TOP);
    // となりとの、曇った仕切り
    let side = z + STOOL / 2.0;
    b.on(Mat::Frost).cuboid(v(HALL_DX + 2.76, y + 0.19, side), v(0.44, 0.38, 0.008), 0.002, WHITE);
    plate(b, Mat::Sign, v(HALL_DX + 2.93, y + 0.32, side - 0.006), Vec3::NEG_X * 0.042, Vec3::Y * 0.042, Sign::Seat(seat));
    plate(b, Mat::Sign, v(x1 + 0.011, y - 0.02, z), Vec3::NEG_Z * 0.018, Vec3::Y * 0.018, Sign::Seat(seat));
    tablet(b, v(HALL_DX + 2.60, y, z - 0.20), v(1.0, 0.0, 0.25));
    table_set(b, v(HALL_DX + 2.53, y, z + 0.02), 1.0);
    // 椅子
    let (x, w, d) = (HALL_DX + 3.27, 0.40, 0.40);
    b.on(Mat::Vinyl).cuboid(v(x, 0.44, z), v(w - 0.02, 0.05, d - 0.02), 0.020, [0.16, 0.27, 0.31]);
    b.on(Mat::Wood).cuboid(v(x, 0.405, z), v(w, 0.035, d), 0.008, ASH);
    for sz in [-1.0, 1.0] {
        let lz = z + sz * (d / 2.0 - 0.022);
        b.on(Mat::Wood).cuboid(v(x - w / 2.0 + 0.022, 0.20, lz), v(0.034, 0.40, 0.034), 0.007, ASH);
        b.on(Mat::Wood).cuboid(v(x + w / 2.0 - 0.018, 0.40, lz), v(0.034, 0.80, 0.034), 0.007, ASH);
        b.on(Mat::Wood).cuboid(v(x, 0.17, lz), v(w - 0.05, 0.028, 0.020), 0.005, ASH);
    }
    for i in 0..4 {
        let at = v(x + w / 2.0 - 0.016, 0.55 + i as f32 * 0.072, z);
        b.on(Mat::Wood).cuboid(at, v(0.018, 0.040, d - 0.05), 0.006, ASH);
    }
}

/// ボックス席1つ。`wall` はレーンか窓の側の x、`out` は通路へ向かう x の符号
fn booth(b: &mut Batch, wall: f32, out: f32, z: f32, number: u8, last: bool) {
    let x = |d: f32| wall + out * d;
    let len = 1.40;
    // 机
    let y = 0.72;
    b.on(Mat::Wood).cuboid(v(x(0.64), y - 0.025, z), v(1.28, 0.05, 0.70), 0.008, TOP);
    b.on(Mat::Matte).cuboid(v(x(1.10), 0.34, z), v(0.09, 0.67, 0.09), 0.006, NAVY);
    b.on(Mat::Matte).cuboid(v(x(1.10), 0.015, z), v(0.34, 0.03, 0.42), 0.008, NAVY);
    plate(b, Mat::Sign, v(x(1.2815), y - 0.025, z - 0.18), Vec3::NEG_Z * out * 0.02, Vec3::Y * 0.02, Sign::Seat(number));
    tablet(b, v(x(0.13), y, z - 0.10), v(out, 0.0, 0.12));
    table_set(b, v(x(0.06), y, z + 0.02), out);
    // 食べ終わった皿が積んである机もある
    if rnd(number as i32, 0, 8) < 0.45 {
        let n = 3 + (rnd(number as i32, 1, 8) * 7.0) as i32;
        let r = crate::shape::DISH_R;
        for i in 0..n {
            let at = v(x(0.80), y + i as f32 * DISH_STEP, z + 0.17);
            let edge = [(0.0, 0.0), (0.041, 0.0), (r * 0.8, 0.0068), (r, 0.0172), (r * 0.95, 0.0172), (r * 0.7, 0.0085), (0.0, 0.0085)];
            b.on(Mat::Gloss).lathe(at, &edge, 32, [0.78, 0.77, 0.74]);
        }
    }
    // 向かい合う長椅子。片側が若草色、もう片側が灰色
    for (s, c) in [(1.0, LIME), (-1.0, GRAY)] {
        let mid = x(len / 2.0);
        b.on(Mat::Wood).cuboid(v(mid, 0.19, z + s * 0.555), v(len, 0.38, 0.33), 0.004, ASH);
        b.on(Mat::Matte).cuboid(v(mid, 0.03, z + s * 0.545), v(len + 0.004, 0.06, 0.335), 0.0, GRAY);
        b.on(Mat::Vinyl).cuboid(v(mid, 0.425, z + s * 0.535), v(len - 0.01, 0.10, 0.37), 0.028, c);
        b.on(Mat::Vinyl).cuboid(v(mid, 0.79, z + s * 0.685), v(len - 0.03, 0.66, 0.075), 0.026, c);
    }
    // 背中合わせの板。通路の側の面に番号
    let mut board = |z: f32, n: Option<u8>| {
        b.on(Mat::Wood).cuboid(v(x(len / 2.0 + 0.01), 0.60, z), v(len + 0.02, 1.20, 0.050), 0.004, ASH);
        if let Some(n) = n {
            let at = v(x(len - 0.13), 1.135, z + 0.0265);
            plate(b, Mat::Sign, at, Vec3::X * 0.05, Vec3::Y * 0.05, Sign::Seat(n));
            let at = v(x(len - 0.13), 1.135, z - 0.0265);
            plate(b, Mat::Sign, at, Vec3::NEG_X * 0.05, Vec3::Y * 0.05, Sign::Seat(n));
        }
    };
    board(z + BOOTH / 2.0, Some(number));
    if last {
        board(z - BOOTH / 2.0, None);
    }
}

/// 天井から下がる、木の格子の間仕切り
fn lattice(b: &mut Batch, x: f32, z: f32) {
    let (w, y0, y1) = (1.40, 1.20, 2.62);
    b.on(Mat::Matte).cuboid(v(x, (y1 + HALL_HI.y) / 2.0, z), v(w + 0.08, HALL_HI.y - y1, 0.26), 0.004, NAVY);
    let n = 15;
    for i in 0..n {
        let px = x - w / 2.0 + 0.03 + (w - 0.06) * i as f32 / (n - 1) as f32;
        b.on(Mat::Wood).cuboid(v(px, (y0 + y1) / 2.0, z), v(0.032, y1 - y0, 0.075), 0.004, ASH);
    }
    b.on(Mat::Warm).cuboid(v(x, y1 - 0.004, z + 0.085), v(w - 0.05, 0.008, 0.016), 0.0, WHITE);
    b.on(Mat::Warm).cuboid(v(x, y1 - 0.004, z - 0.085), v(w - 0.05, 0.008, 0.016), 0.0, WHITE);
}
