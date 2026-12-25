//! 店の配置。厨房と客席の寸法、レーンの道筋、歩ける範囲。
//!
//! 厨房は z が正の側、客席は負の側。間に、1m 離した2枚の壁がある。
//! つながっているのはレーンの口4つだけ。1つずつ箱で仕切り、両側に扉があり、2枚が同時には開かない。

use bevy::prelude::*;
use sim_core::{COUNTER, LANES, PLACES, PLAYERS, SPOTS, TABLE};

// ---- 厨房 ----
pub const X0: f32 = -3.0;
pub const X1: f32 = 3.2;
pub const Z1: f32 = 3.4;
pub const CEIL: f32 = 2.6;
/// 作業台の高さと奥行き
pub const COUNTER_Y: f32 = 0.85;
pub const COUNTER_Z: f32 = 1.04;
/// 作業台の右の端。ここから右の壁までは、客席への扉の前の通路
pub const COUNTER_X1: f32 = 1.86;

/// ロボットのターンテーブルの中心（上の面）
pub const ROBOT: Vec3 = Vec3::new(-1.90, 0.985, 0.57);
const TABLE_R: f32 = 0.125;
/// ターンテーブルの、`i` 番目のシャリの場所（台が回っていないとき、台の中心から）
pub fn table_slot(i: usize) -> (Vec3, f32) {
    let a = i as f32 / TABLE as f32 * std::f32::consts::TAU;
    (Vec3::new(a.sin() * TABLE_R, 0.0, a.cos() * TABLE_R), a)
}

/// 皿を積む3か所。ロボットとケースの間の、皿1枚分のすき間に、手前から奥へ並べる。手前から減る
pub const STACKS: [Vec3; 3] =
    [Vec3::new(-1.57, COUNTER_Y, 0.66), Vec3::new(-1.57, COUNTER_Y, 0.49), Vec3::new(-1.57, COUNTER_Y, 0.32)];

/// ネタケース。左どなりのロボットとの間は、皿1枚分だけ空ける
pub const CASE_X: (f32, f32) = (-1.46, 0.16);
pub const CASE_MID: f32 = (CASE_X.0 + CASE_X.1) / 2.0;
pub const TIERS: [f32; 3] = [0.96, 1.27, 1.58];
pub const PAN_TILT: f32 = 0.30;
/// ケースの奥行きと、棚の板のまん中
pub const CASE_DEEP: f32 = 0.50;
pub const SHELF_Z: f32 = 0.27;
/// バットの、長いほうと短いほう。長いほうを奥へ向けて置く
pub const TRAY: Vec2 = Vec2::new(0.350, 0.250);
/// ケースの `place` 番目の場所に置いたバットの、底の中心。どのネタが入るかは世界が決める
pub fn pan(place: usize) -> Transform {
    const COLS: usize = PLACES / TIERS.len();
    let col = place % COLS;
    Transform::from_xyz(CASE_MID + (col as f32 - (COLS as f32 - 1.0) / 2.0) * 0.262, TIERS[2 - place / COLS] + 0.045, SHELF_Z)
        .with_rotation(Quat::from_rotation_x(PAN_TILT) * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2))
}

/// 皿の置き場。作業台の手前いっぱいに、3列で並ぶ。番号は手前の列から、まん中から外へ向かって付ける
pub fn spot(i: usize) -> Vec3 {
    const COLS: usize = SPOTS / 3;
    let (n, row) = (i % COLS, i / COLS);
    let side = if n % 2 == 0 { 1.0 } else { -1.0 };
    let col = side * (n as f32 / 2.0 + 0.25).floor() + side * 0.5;
    Vec3::new(-0.36 + col * 0.206, COUNTER_Y, COUNTER_Z - 0.105 - row as f32 * 0.178)
}

/// ゴミ箱。作業するときの立ち位置の、すぐ後ろの床。振り向けば手が届く
pub const BIN: Vec3 = Vec3::new(-0.36, 0.0, 2.16);
/// 口の、ふちまでの半分の大きさと高さ
pub const BIN_HALF: Vec2 = Vec2::new(0.206, 0.149);
pub const BIN_TOP: f32 = 0.612;

/// 注文のタブレット。中心と、画面の半分の大きさ。ケースの右の横板から腕で出す。
/// 下の辺が目の高さにあり、後ろのレーンの口を隠さない
pub const MONITOR: Vec3 = Vec3::new(0.37, 1.68, 0.56);
pub const MONITOR_HALF: Vec2 = Vec2::new(0.195, 0.13);
/// 画面を向ける相手。作業台に付いて立ったときの目
const READER: Vec3 = Vec3::new(-0.20, EYE, COUNTER_Z + BODY + 0.08);
pub fn monitor() -> Transform {
    // 画面は +z を向いているので、裏へ向かって looking_at する
    Transform::from_translation(MONITOR).looking_at(MONITOR * 2.0 - READER, Vec3::Y)
}
/// モニターの見出しの割合と、注文1行の割合
pub const HEAD: f32 = 0.20;
pub const ROW: f32 = 0.20;

// ---- レーン ----
/// 皿の乗る面の高さ
pub const LANE_Y: [f32; 2] = [1.06, 1.34];
/// ボックス席の側、カウンター席の側。ネタケースのすぐ右
pub const LANE_MID: f32 = 0.75;
pub const LANE_X: [f32; 2] = [LANE_MID - 0.18, LANE_MID + 0.18];
/// 口の大きさ
pub const MOUTH: Vec2 = Vec2::new(0.24, 0.17);
/// 厨房の中で、皿を置くところ
pub const DROP_Z: f32 = 0.22;
/// 2枚の壁の、客席側の面
pub const HALL_Z: f32 = -1.06;
pub const WALL: f32 = 0.06;
/// 口の扉がある所。1枚目は厨房の壁の裏、2枚目は客席の壁の表
pub const FLAPS: [f32; 2] = [-0.07, HALL_Z - 0.012];
/// 扉が開くのは、皿の中心がこれより近い間だけ
pub const FLAP_NEAR: f32 = 0.24;

pub fn lane(i: usize) -> Vec3 {
    Vec3::new(LANE_X[i % 2], LANE_Y[i / 2], DROP_Z)
}

/// 発送からの進み（0〜1）で、皿のある所。最後に席のほうへ寄る
pub fn ride(lane_no: usize, seat: u8, t: f32) -> Vec3 {
    let from = lane(lane_no);
    let end = seat_z(seat);
    let k = (t / 0.92).clamp(0.0, 1.0);
    // 動き出しと止まるところだけ、ゆっくり
    let e = 0.12;
    let v = 1.0 / (1.0 - e);
    let s = if k < e {
        v * k * k / (2.0 * e)
    } else if k > 1.0 - e {
        1.0 - v * (1.0 - k).powi(2) / (2.0 * e)
    } else {
        v * (k - e / 2.0)
    };
    let side = if seat <= COUNTER { 0.05 } else { -0.05 };
    let slide = ((t - 0.90) / 0.10).clamp(0.0, 1.0);
    Vec3::new(from.x + side * slide * slide * (3.0 - 2.0 * slide), from.y, from.z + (end - from.z) * s)
}
/// 皿がここにあるときの、扉の開き（0〜1）
pub fn flap_open(flap: usize, dish_z: f32) -> f32 {
    ((1.0 - (dish_z - FLAPS[flap]).abs() / FLAP_NEAR) * 3.0).clamp(0.0, 1.0)
}

// ---- 客席 ----
/// レーンはまっすぐ客席へ抜けるので、客席は丸ごとレーンに付いて動く。
/// 客席の x は、レーンのまん中が 2.08 にあるつもりの数に、これを足して書く
pub const HALL_DX: f32 = LANE_MID - 2.08;
pub const HALL_LO: Vec3 = Vec3::new(HALL_DX - 5.6, 0.0, -12.4);
pub const HALL_HI: Vec3 = Vec3::new(HALL_DX + 5.2, 2.8, HALL_Z);
/// 皿の通る台（レーンの島）
pub const SPINE_X: (f32, f32) = (HALL_DX + 1.66, HALL_DX + 2.50);
pub const SPINE_END: f32 = -10.9;
pub const BOOTH: f32 = 1.5;
pub const STOOL: f32 = 0.86;
/// 席のまん中
pub fn seat_z(seat: u8) -> f32 {
    if seat <= COUNTER {
        HALL_Z - 0.85 - (seat as f32 - 1.0) * STOOL
    } else {
        HALL_Z - 0.95 - (seat as f32 - COUNTER as f32 - 1.0) * BOOTH
    }
}

// ---- 人 ----
pub const EYE: f32 = 1.56;
pub const BODY: f32 = 0.24;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Room {
    Kitchen,
    Hall,
}
/// 部屋の箱（小さいほうの角と、大きいほうの角）
pub fn room_box(r: Room) -> (Vec3, Vec3) {
    match r {
        Room::Kitchen => (Vec3::new(X0, 0.0, 0.0), Vec3::new(X1, CEIL, Z1)),
        Room::Hall => (HALL_LO, HALL_HI),
    }
}
pub fn room(z: f32) -> Room {
    if z > HALL_Z / 2.0 { Room::Kitchen } else { Room::Hall }
}
/// 従業員用の扉。2枚の壁の同じ所にある。通路のまん中で、客席側ではカウンター席の後ろの通路に出る
pub const DOOR_X: f32 = (COUNTER_X1 + X1) / 2.0;
/// 部屋ごとの、扉のまん中と、出てきたときに立つ所と向き
pub fn door(r: Room) -> (Vec3, Vec3, f32) {
    match r {
        Room::Kitchen => (Vec3::new(DOOR_X, 1.02, 0.03), Vec3::new(DOOR_X, 0.0, 0.80), 2.1),
        Room::Hall => (Vec3::new(DOOR_X, 1.02, HALL_Z - 0.03), Vec3::new(DOOR_X, 0.0, HALL_Z - 0.80), 0.20),
    }
}
pub fn start(player: u8) -> Vec3 {
    Vec3::new((player as usize % PLAYERS) as f32 * 0.6 - 0.4, 0.0, 1.6)
}

/// 歩けない所（x の幅、z の幅）
const KITCHEN_BLOCKS: [(Vec2, Vec2); 3] = [
    (Vec2::new(X0, COUNTER_X1), Vec2::new(0.0, COUNTER_Z)),
    (Vec2::new(0.9, X1), Vec2::new(2.45, Z1)),
    (Vec2::new(BIN.x - BIN_HALF.x, BIN.x + BIN_HALF.x), Vec2::new(BIN.z - BIN_HALF.y, BIN.z + BIN_HALF.y)),
];
const HALL_BLOCKS: [(Vec2, Vec2); 4] = [
    // 奥の壁の棚
    (Vec2::new(HALL_DX - 1.4, HALL_DX + 1.0), Vec2::new(HALL_LO.z, HALL_LO.z + 0.34)),
    (Vec2::new(HALL_DX + 0.22, SPINE_X.0), Vec2::new(-10.95, HALL_Z)),
    (Vec2::new(SPINE_X.0, HALL_DX + 3.45), Vec2::new(SPINE_END, HALL_Z)),
    (Vec2::new(HALL_LO.x, HALL_DX - 4.05), Vec2::new(-11.3, -2.0)),
];
/// 壁と家具に沿って滑らせる
pub fn walk(p: Vec3) -> Vec3 {
    let (lo, hi, blocks): (_, _, &[(Vec2, Vec2)]) = match room(p.z) {
        Room::Kitchen => (Vec2::new(X0, 0.0), Vec2::new(X1, Z1), &KITCHEN_BLOCKS),
        Room::Hall => (HALL_LO.xz(), HALL_HI.xz(), &HALL_BLOCKS),
    };
    let mut q = p.xz().clamp(lo + BODY, hi - BODY);
    for (x, z) in blocks {
        let (a, b) = (Vec2::new(x.x, z.x) - BODY, Vec2::new(x.y, z.y) + BODY);
        if q.cmpgt(a).all() && q.cmplt(b).all() {
            // いちばん浅い向きへ押し戻す。ただし、部屋の外へは出さない
            let outs = [(q.x - a.x, Vec2::new(a.x, q.y)), (b.x - q.x, Vec2::new(b.x, q.y)), (q.y - a.y, Vec2::new(q.x, a.y)), (b.y - q.y, Vec2::new(q.x, b.y))];
            let ok = |v: Vec2| v.cmpge(lo + BODY - 1e-4).all() && v.cmple(hi - BODY + 1e-4).all();
            if let Some(o) = outs.into_iter().filter(|o| ok(o.1)).min_by(|a, b| a.0.total_cmp(&b.0)) {
                q = o.1;
            }
        }
    }
    Vec3::new(q.x, p.y, q.y)
}

/// 壁の、口を抜いた残り。左下と右上の並び
pub fn wall_pieces(x: (f32, f32), y: (f32, f32)) -> Vec<Rect> {
    let mut xs = vec![x.0, x.1];
    let mut ys = vec![y.0, y.1];
    let holes: Vec<Rect> = (0..LANES).map(mouth).collect();
    for h in &holes {
        xs.extend([h.min.x, h.max.x]);
        ys.extend([h.min.y, h.max.y]);
    }
    for v in [&mut xs, &mut ys] {
        v.sort_by(f32::total_cmp);
        v.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    }
    let cells = ys.windows(2).flat_map(|b| xs.windows(2).map(move |a| Rect::new(a[0], b[0], a[1], b[1])));
    cells.filter(|c| !holes.iter().any(|h| h.contains(c.center()))).collect()
}
/// 口の形（x と y）
pub fn mouth(lane_no: usize) -> Rect {
    let c = lane(lane_no);
    Rect::new(c.x - MOUTH.x / 2.0, c.y - 0.012, c.x + MOUTH.x / 2.0, c.y - 0.012 + MOUTH.y)
}
/// 閉じた扉が隠す範囲。口より一回り大きい
pub fn flap(lane_no: usize) -> Rect {
    mouth(lane_no).inflate(0.014)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{SEATS, lane_serves};

    /// 2枚の壁と扉を通り抜けて、`a` から `b` が見えるか。`dish` は、そのとき走っている皿のレーンと z
    fn sees(a: Vec3, b: Vec3, dish: Option<(usize, f32)>) -> bool {
        let at = |z: f32| (a + (b - a) * ((z - a.z) / (b.z - a.z))).xy();
        // どちらの壁も、口のどれかを通らないと抜けられない。壁の厚みの両面で確かめる
        let through = |z0: f32, z1: f32| (0..LANES).find(|l| mouth(*l).contains(at(z0)) && mouth(*l).contains(at(z1)));
        let (Some(k), Some(h)) = (through(0.0, -WALL), through(HALL_Z + WALL, HALL_Z)) else { return false };
        // 壁の間は、レーンごとに仕切った箱。となりのレーンへは抜けられない（kitchen.rs の ducts）
        if k != h {
            return false;
        }
        let open = |f: usize, l: usize| dish.is_some_and(|(d, z)| d == l && flap_open(f, z) > 0.0);
        let shut = |f: usize, l: usize| !open(f, l) && flap(l).contains(at(FLAPS[f]));
        !shut(0, k) && !shut(1, h)
    }

    #[test]
    fn 客席から厨房は見えない() {
        let mut lines = 0;
        for lane_no in 0..LANES {
            for seat in (1..=SEATS).filter(|s| lane_serves(lane_no as u8, *s)) {
                for step in 0..=60 {
                    let dish = Some((lane_no, ride(lane_no, seat, step as f32 / 60.0).z));
                    // 口をのぞき込む線を、口の中の点と、客席の中の目の位置から作る
                    for l in 0..LANES {
                        let m = mouth(l);
                        for i in 0..25 {
                            let hole = m.min + m.size() * Vec2::new((i % 5) as f32 + 0.5, (i / 5) as f32 + 0.5) / 5.0;
                            for eye in [Vec3::new(LANE_MID, 1.2, -1.3), Vec3::new(LANE_X[0], 1.12, -1.6), Vec3::new(LANE_X[1], 1.45, -4.0), Vec3::new(HALL_DX, 1.56, -3.0)] {
                                let dir = hole.extend(HALL_Z) - eye;
                                let far = eye + dir * ((1.0 - eye.z) / dir.z);
                                lines += 1;
                                assert!(!sees(eye, far, dish), "レーン{lane_no} 席{seat} 進み{step}/60 {eye} → {far}");
                            }
                        }
                    }
                }
            }
        }
        assert!(lines > 100_000);
        // 確かめ方が働いていること：扉がどちらも開いていれば、まっすぐ見通せる
        let (a, b) = (Vec3::new(LANE_X[0], 1.12, -2.0), Vec3::new(LANE_X[0], 1.12, 1.0));
        assert!(!sees(a, b, None));
        assert!(mouth(0).contains(a.xy()) && mouth(0).contains(b.xy()));
    }

    #[test]
    fn 二枚の扉は同時に開かない() {
        for z in (-1200..300).map(|z| z as f32 / 1000.0) {
            assert!(flap_open(0, z) == 0.0 || flap_open(1, z) == 0.0, "z = {z}");
        }
        assert_eq!((flap_open(0, FLAPS[0]), flap_open(1, FLAPS[1])), (1.0, 1.0), "皿が通るときは開く");
    }

    #[test]
    fn 歩いても壁を抜けず客席へも直接は行けない() {
        for i in 0..4000 {
            let r = |k| crate::shape::rnd(i, k, 1);
            let p = Vec3::new(r(0) * 8.0 - 4.0, 0.0, r(1) * 4.5 - 0.5);
            let q = walk(p);
            assert_eq!(room(q.z), Room::Kitchen);
            assert!(q.z >= BODY - 1e-3 && (walk(q) - q).length() < 1e-3, "{p} → {q}");
            // 作業台の上には乗らない
            assert!(q.z >= COUNTER_Z + BODY - 1e-3 || q.x >= COUNTER_X1 + BODY - 1e-3, "{p} → {q}");
        }
    }

    #[test]
    fn 扉まで歩いて行け客席を回れる() {
        // 立っている所から、10cm ずつ歩いて行ける所を全部たどる
        let reach = |from: Vec3| {
            let key = |p: Vec3| ((p.x * 10.0).round() as i32, (p.z * 10.0).round() as i32);
            let (mut seen, mut next) = (std::collections::BTreeSet::from([key(from)]), vec![from]);
            while let Some(p) = next.pop() {
                for d in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                    let q = walk(p + d * 0.1);
                    if seen.insert(key(q)) {
                        next.push(q);
                    }
                }
            }
            move |to: Vec3| {
                let (x, z) = key(to);
                (-1..=1).any(|i| (-1..=1).any(|j| seen.contains(&(x + i, z + j))))
            }
        };
        for r in [Room::Kitchen, Room::Hall] {
            let (_, at, _) = door(r);
            assert!((walk(at) - at).length() < 1e-3 && room(at.z) == r, "扉から出て立つ所 {at}");
        }
        let kitchen = reach(start(0));
        assert!(kitchen(door(Room::Kitchen).1) && kitchen(Vec3::new(ROBOT.x, 0.0, COUNTER_Z + BODY)));
        let hall = reach(door(Room::Hall).1);
        for seat in 1..=SEATS {
            // カウンター席は椅子の後ろ、ボックス席は机の横の通路
            let x = if seat <= COUNTER { HALL_DX + 3.8 } else { HALL_DX - 0.3 };
            assert!(hall(Vec3::new(x, 0.0, seat_z(seat))), "席 {seat}");
        }
    }

    #[test]
    fn バットは棚に収まりとなりと重ならない() {
        for i in 0..PLACES {
            let p = pan(i);
            for (x, z) in [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)] {
                let c = p.transform_point(Vec3::new(TRAY.x * x, 0.0, TRAY.y * z));
                assert!(c.x > CASE_X.0 + 0.0125 && c.x < CASE_X.1 - 0.0125 && c.z > 0.022 && c.z < CASE_DEEP, "場所 {i} {c}");
            }
            for j in 0..i {
                let d = p.translation - pan(j).translation;
                assert!(d.x.abs() > TRAY.y || d.y.abs() > 0.15, "場所 {i} と {j}");
            }
        }
    }

    #[test]
    fn 皿の置き場は何にも重ならない() {
        let r = crate::shape::DISH_R;
        let spots: Vec<Vec3> = (0..SPOTS).map(spot).collect();
        for (i, a) in spots.iter().enumerate() {
            for (j, b) in spots.iter().enumerate().skip(i + 1) {
                assert!(a.distance(*b) > r * 2.0 + 0.02, "置き場 {i} と {j}");
            }
            for s in STACKS {
                assert!(a.distance(s) > r * 2.0 + 0.02, "置き場 {i} と皿の山");
            }
            assert!(a.xz().distance(ROBOT.xz()) > r + 0.200, "置き場 {i} とロボット");
            // 作業台の手前のふちと、ケースの間に収まる
            assert!(a.z + r < COUNTER_Z && a.z - r > CASE_DEEP, "置き場 {i} {a}");
        }
        for s in STACKS {
            // 左はロボットの胴（中心から 0.23）、右はケースの横板
            assert!(s.x - r > ROBOT.x + 0.23 + 0.01 && s.x + r < CASE_X.0 - 0.0125 - 0.01, "皿の山 {s}");
            assert!(s.xz().distance(ROBOT.xz()) > r + 0.200);
        }
    }

    #[test]
    fn ゴミ箱は振り向けば届き通り道をふさがない() {
        // 作業台に付いて立ったときの目から、ゴミ箱の口まで
        let stand = walk(Vec3::new(BIN.x, 0.0, COUNTER_Z));
        let far = (BIN + Vec3::Y * BIN_TOP).distance(stand + Vec3::Y * EYE);
        assert!(far < crate::player::Feel::default().reach * 0.9, "{far}m");
        // 作業台とゴミ箱の間に、人が横切れる幅がある
        assert!(BIN.z - BIN_HALF.y - BODY - stand.z > 0.45);
        // ゴミ箱の中には立てない
        assert!((walk(BIN) - BIN).length() > BODY);
    }

    #[test]
    fn タブレットは作業場を向きレーンを隠さない() {
        let m = monitor();
        let face = m.rotation * Vec3::Z;
        let left = (0..SPOTS).map(|i| spot(i).x).fold(f32::MAX, f32::min);
        // 皿の置き場のどこで働いていても、画面が読める。手も届く（左端の列だけは、10cm ほど右へ寄る）
        for i in 0..SPOTS {
            let eye = Vec3::new(spot(i).x, EYE, COUNTER_Z + BODY);
            let to = eye - MONITOR;
            assert!(to.normalize().dot(face) > 0.6, "置き場 {i}");
            let step = if spot(i).x < left + 0.01 { 0.12 } else { 0.0 };
            assert!(to.length() < crate::player::Feel::default().reach + step, "置き場 {i} {}m", to.length());
        }
        let corner = |x: f32, y: f32| m.transform_point((MONITOR_HALF + 0.018).extend(-0.031) * Vec3::new(x, y, 1.0));
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let c = corner(x, y);
            assert!(c.x > CASE_X.1 + 0.0125, "ケースに食い込む {c}");
        }
        // レーンの前に立ったとき、どの口も画面に隠れない
        let eye = Vec3::new(LANE_MID, EYE, COUNTER_Z + BODY);
        for l in 0..LANES {
            let r = mouth(l);
            for p in [r.min, r.max, Vec2::new(r.min.x, r.max.y), Vec2::new(r.max.x, r.min.y)] {
                let d = p.extend(0.0) - eye;
                let hit = m.compute_affine().inverse().transform_point3(eye + d * ((MONITOR - eye).dot(face) / d.dot(face)));
                assert!(hit.xy().abs().cmpgt(MONITOR_HALF + 0.018).any(), "レーン {l}");
            }
            // 口と受け台は、ケースと重ならない
            assert!(r.min.x - 0.014 > CASE_X.1 + 0.0125);
        }
    }

    #[test]
    fn 皿は席の前で止まる() {
        for seat in 1..=SEATS {
            let l = (0..LANES).find(|l| lane_serves(*l as u8, seat)).unwrap();
            assert!((ride(l, seat, 0.0) - lane(l)).length() < 1e-4);
            assert!((ride(l, seat, 1.0).z - seat_z(seat)).abs() < 1e-4);
            assert!(seat_z(seat) > SPINE_END);
        }
    }
}
