//! 形を作る道具。角を丸めた箱、回して作る形、寿司。
//! M4 で Blender のモデルに替えるまでの仮の形だが、寸法は実物に合わせてある（単位は m）。

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use sim_core::{Neta, hash3};
use std::f32::consts::{FRAC_PI_4, TAU};

pub type Rgb = [f32; 3];
pub const WHITE: Rgb = [1.0, 1.0, 1.0];

/// 0〜1 の乱数。見た目だけに使う
pub fn rnd(a: i32, b: i32, c: i32) -> f32 {
    (hash3(a, b, c, 77) >> 8) as f32 / (1u32 << 24) as f32
}

/// 頂点をためておき、最後に1つのメッシュにする
#[derive(Default, Clone)]
pub struct Geo {
    pos: Vec<[f32; 3]>,
    nor: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    col: Vec<[f32; 4]>,
    tan: Vec<[f32; 4]>,
    idx: Vec<u32>,
    /// これから足す形に掛ける、位置と向き
    pub at: Transform,
}

impl Geo {
    fn point(&mut self, p: Vec3, n: Vec3, t: Vec3, uv: Vec2, c: Rgb) {
        self.pos.push(self.at.transform_point(p).into());
        self.nor.push((self.at.rotation * n).into());
        self.tan.push((self.at.rotation * t).extend(1.0).into());
        self.uv.push(uv.into());
        self.col.push([c[0], c[1], c[2], 1.0]);
    }

    /// 格子の点を、三角形でつなぐ
    fn grid(&mut self, start: usize, nu: usize, nv: usize) {
        let s = start as u32;
        for j in 0..nv as u32 - 1 {
            for i in 0..nu as u32 - 1 {
                let a = s + j * nu as u32 + i;
                let (b, d) = (a + 1, a + nu as u32);
                self.idx.extend([a, b, d + 1, a, d + 1, d]);
            }
        }
    }

    /// 角を丸めた箱。`r` が 0 なら角のまま。絵の向きは、面の長いほうにそろえる
    pub fn cuboid(&mut self, center: Vec3, size: Vec3, r: f32, c: Rgb) -> &mut Self {
        let h = size / 2.0;
        let r = r.min(h.min_element());
        let line = |h: f32| -> Vec<f32> {
            if r <= 0.0 {
                return vec![-h, h];
            }
            let half = (0..=3).map(|k| -h + r * (1.0 - (FRAC_PI_4 * (1.0 - k as f32 / 3.0)).tan()));
            let mut v: Vec<f32> = half.collect();
            v.extend(v.clone().iter().rev().map(|x| -x));
            v
        };
        for (n, u, v) in [
            (Vec3::X, Vec3::NEG_Z, Vec3::Y),
            (Vec3::NEG_X, Vec3::Z, Vec3::Y),
            (Vec3::Y, Vec3::X, Vec3::NEG_Z),
            (Vec3::NEG_Y, Vec3::X, Vec3::Z),
            (Vec3::Z, Vec3::X, Vec3::Y),
            (Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y),
        ] {
            let (hu, hv) = (h.dot(u.abs()), h.dot(v.abs()));
            let (lu, lv) = (line(hu), line(hv));
            let start = self.pos.len();
            for y in &lv {
                for x in &lu {
                    let p = n * h.dot(n.abs()) + u * *x + v * *y;
                    let inner = p.clamp(-(h - r), h - r);
                    let d = if r > 0.0 { (p - inner).normalize_or(n) } else { n };
                    let q = inner + d * r + center;
                    let uv = Vec2::new(*x + center.dot(u), *y + center.dot(v));
                    if hu >= hv { self.point(q, d, u, uv, c) } else { self.point(q, d, v, uv.yx(), c) }
                }
            }
            self.grid(start, lu.len(), lv.len());
        }
        self
    }

    /// 底と上で大きさの違う、四角い筒（ホッパー、足）。ふたと底も付く
    pub fn taper(&mut self, base: Vec3, low: Vec2, high: Vec2, height: f32, c: Rgb) -> &mut Self {
        let ring = |s: Vec2, y: f32| {
            [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)]
                .map(|(x, z)| base + Vec3::new(x * s.x / 2.0, y, z * s.y / 2.0))
        };
        let (a, b) = (ring(low, 0.0), ring(high, height));
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad([a[i], a[j], b[j], b[i]], c);
        }
        self.quad([b[0], b[1], b[2], b[3]], c);
        self.quad([a[3], a[2], a[1], a[0]], c)
    }

    /// 4点の面。左下から、表から見て反時計回り。絵は面の全体に1枚
    pub fn quad(&mut self, p: [Vec3; 4], c: Rgb) -> &mut Self {
        self.sheet(p, Rect::new(0.0, 0.0, 1.0, 1.0), c)
    }
    /// 絵の一部（`uv`、左上が0）を貼った面
    pub fn sheet(&mut self, p: [Vec3; 4], uv: Rect, c: Rgb) -> &mut Self {
        let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or(Vec3::Y);
        let t = (p[1] - p[0]).normalize_or(Vec3::X);
        let start = self.pos.len() as u32;
        let (lo, hi) = (uv.min, uv.max);
        let corners = [Vec2::new(lo.x, hi.y), hi, Vec2::new(hi.x, lo.y), lo];
        for (p, uv) in p.into_iter().zip(corners) {
            self.point(p, n, t, uv, c);
        }
        self.idx.extend([0, 1, 2, 0, 2, 3].map(|i| i + start));
        self
    }

    /// 断面（半径、高さ）を回して作る形。底の中心から、外、上、の順に並べる
    pub fn lathe(&mut self, at: Vec3, profile: &[(f32, f32)], segs: usize, c: Rgb) -> &mut Self {
        self.lathe_tint(at, profile, segs, |_, _| c)
    }
    /// `tint(段, 角度)` で色を変えられる
    pub fn lathe_tint(
        &mut self,
        at: Vec3,
        profile: &[(f32, f32)],
        segs: usize,
        tint: impl Fn(usize, f32) -> Rgb,
    ) -> &mut Self {
        let v: Vec<Vec2> = profile.iter().map(|p| Vec2::new(p.0, p.1)).collect();
        let out = |i: usize| {
            let d = (v[i + 1] - v[i]).normalize_or(Vec2::Y);
            Vec2::new(d.y, -d.x)
        };
        for k in 0..v.len() - 1 {
            // ゆるい角はなめらかに、きつい角は折り目を残す
            let own = out(k);
            let blend = |o: Option<Vec2>| o.filter(|o| o.dot(own) > 0.6).map_or(own, |o| (o + own).normalize());
            let n0 = blend(k.checked_sub(1).map(out));
            let n1 = blend((k + 2 < v.len()).then(|| out(k + 1)));
            let start = self.pos.len();
            for i in 0..=segs {
                let a = i as f32 / segs as f32 * TAU;
                let (s, co) = a.sin_cos();
                for (p, n) in [(v[k], n0), (v[k + 1], n1)] {
                    let q = at + Vec3::new(p.x * co, p.y, p.x * s);
                    let uv = Vec2::new(a * 0.1, p.x + p.y);
                    self.point(q, Vec3::new(n.x * co, n.y, n.x * s), Vec3::new(-s, 0.0, co), uv, tint(k, a));
                }
            }
            self.grid(start, 2, segs + 1);
        }
        self
    }

    /// 角の丸い四角を、高さを変えて重ねた形（ゴミ箱など）。断面は（半分の大きさ、角の丸み、高さ）。
    /// `lathe` と同じく、底の中心から、外、上、内側の順に並べる
    pub fn loft(&mut self, at: Vec3, rings: &[(Vec2, f32, f32)], c: Rgb) -> &mut Self {
        const ARC: usize = 6;
        // 輪の上の点と、外向き。角ごとに円弧を描き、間はまっすぐつながる
        let ring = |(h, r, y): (Vec2, f32, f32)| -> Vec<(Vec3, Vec2)> {
            let r = r.min(h.min_element());
            let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
            let mut v: Vec<(Vec3, Vec2)> = vec![];
            for (k, (sx, sz)) in corners.into_iter().enumerate() {
                for i in 0..=ARC {
                    let d = Vec2::from_angle((k as f32 + i as f32 / ARC as f32) * TAU / 4.0);
                    let p = Vec2::new(sx, sz) * (h - r) + d * r;
                    v.push((Vec3::new(p.x, y, p.y), d));
                }
            }
            v.push(v[0]);
            v
        };
        let out = |i: usize| {
            let (a, b) = (rings[i], rings[i + 1]);
            let d = Vec2::new(b.0.x - a.0.x, b.2 - a.2).normalize_or(Vec2::Y);
            Vec2::new(d.y, -d.x)
        };
        for k in 0..rings.len() - 1 {
            let own = out(k);
            let blend = |o: Option<Vec2>| o.filter(|o| o.dot(own) > 0.6).map_or(own, |o| (o + own).normalize());
            let n0 = blend(k.checked_sub(1).map(out));
            let n1 = blend((k + 2 < rings.len()).then(|| out(k + 1)));
            let (low, high) = (ring(rings[k]), ring(rings[k + 1]));
            let start = self.pos.len();
            for (a, b) in low.iter().zip(&high) {
                for ((p, d), n) in [(a, n0), (b, n1)] {
                    let t = Vec3::new(-d.y, 0.0, d.x);
                    self.point(at + *p, Vec3::new(d.x * n.x, n.y, d.y * n.x), t, Vec2::new(p.x + p.z, p.y), c);
                }
            }
            self.grid(start, 2, low.len());
        }
        self
    }

    /// 横向きの丸棒（手すり、取っ手）
    pub fn rod(&mut self, a: Vec3, b: Vec3, r: f32, c: Rgb) -> &mut Self {
        let old = self.at;
        let d = b - a;
        self.at = old * Transform::from_translation(a).with_rotation(Quat::from_rotation_arc(Vec3::Y, d.normalize_or(Vec3::Y)));
        self.lathe(Vec3::ZERO, &[(0.0, 0.0), (r, 0.0), (r, d.length()), (0.0, d.length())], 12, c);
        self.at = old;
        self
    }

    /// 楕円の玉
    fn ball(&mut self, at: Vec3, rot: Quat, r: Vec3, (nu, nv): (usize, usize), c: Rgb) {
        let start = self.pos.len();
        for j in 0..=nv {
            let (sv, cv) = (j as f32 / nv as f32 * TAU / 2.0).sin_cos();
            for i in 0..=nu {
                let (su, cu) = (i as f32 / nu as f32 * TAU).sin_cos();
                let d = Vec3::new(cu * sv, -cv, -su * sv);
                let t = Vec3::new(-su, 0.0, -cu);
                self.point(at + rot * (d * r), rot * (d / r).normalize(), rot * t, Vec2::ZERO, c);
            }
        }
        self.grid(start, nu + 1, nv + 1);
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.pos)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.nor)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uv)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.col)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, self.tan)
            .with_inserted_indices(Indices::U32(self.idx))
    }
}

/// シャリの大きさ
pub const SHARI: Vec3 = Vec3::new(0.050, 0.021, 0.025);

/// シャリ1貫。原点は底の中心、長いほうが x。粒を輪郭に出す
pub fn shari(seed: i32) -> Mesh {
    let mut g = Geo::default();
    let h = SHARI / 2.0;
    let mid = Vec3::Y * h.y;
    // 角の丸い、ふくらんだ形の表面
    let skin = |d: Vec3| {
        let q = (d / h).abs();
        d / (q.x.powf(2.7) + q.y.powf(2.7) + q.z.powf(2.7)).powf(1.0 / 2.7)
    };
    let start = g.pos.len();
    let (nu, nv) = (20, 10);
    for j in 0..=nv {
        let (sv, cv) = (j as f32 / nv as f32 * TAU / 2.0).sin_cos();
        for i in 0..=nu {
            let (su, cu) = (i as f32 / nu as f32 * TAU).sin_cos();
            let d = Vec3::new(cu * sv, -cv, -su * sv);
            g.point(mid + skin(d * h) * 0.93, d, Vec3::X, Vec2::ZERO, [0.78, 0.765, 0.70]);
        }
    }
    g.grid(start, nu + 1, nv + 1);
    for i in 0..260 {
        let r = |k| rnd(seed, i, k);
        // 面積にほぼ均等に散らす
        let y = r(0) * 2.0 - 1.0;
        let (s, c) = (r(1) * TAU).sin_cos();
        let w = (1.0 - y * y).sqrt();
        let d = Vec3::new(w * c, y, w * s);
        let p = skin(d * h);
        let n = (p / (h * h)).normalize();
        let turn = Quat::from_axis_angle(n, r(2) * TAU);
        let lay = turn * Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_z((r(3) - 0.5) * 0.5);
        let tone = 0.80 + r(4) * 0.14;
        g.ball(mid + p * 0.96, lay, Vec3::new(0.0031, 0.00125, 0.0014), (7, 4), [tone, tone * 0.985, tone * 0.93]);
    }
    g.mesh()
}

fn step(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}
/// なめらかなむら（0〜1）
fn soft(x: f32, y: f32, seed: i32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (tx, ty) = (step(0.0, 1.0, x - ix), step(0.0, 1.0, y - iy));
    let r = |a: i32, b: i32| rnd(ix as i32 + a, iy as i32 + b, seed);
    let top = r(0, 0) + (r(1, 0) - r(0, 0)) * tx;
    let low = r(0, 1) + (r(1, 1) - r(0, 1)) * tx;
    top + (low - top) * ty
}

const NORI: Rgb = [0.006, 0.010, 0.007];

/// ネタ1枚。原点はシャリの底の中心。`flat` は、バットに並んでいるときの平らな形
pub fn neta(kind: Neta, flat: bool) -> Mesh {
    let mut g = Geo::default();
    if kind.gunkan() {
        gunkan(&mut g, kind, flat);
        return g.mesh();
    }
    let (len, wide, thick) = match kind {
        Neta::Tamago => (0.066, 0.030, 0.013),
        Neta::Ebi => (0.076, 0.031, 0.0075),
        Neta::Ika => (0.070, 0.029, 0.0055),
        Neta::Tako => (0.066, 0.032, 0.0055),
        Neta::Unagi => (0.078, 0.032, 0.0085),
        _ => (0.078, 0.031, 0.0072),
    };
    let droop = match kind {
        _ if flat => 0.0,
        Neta::Tamago => 0.001,
        Neta::Unagi => 0.009,
        _ => 0.013,
    };
    let seed = kind as i32 * 10;
    let base = if flat { thick * 0.5 } else { SHARI.y + thick * 0.35 };
    let (nu, nv) = if flat { (56, 14) } else { (128, 32) };
    // 上の面と下の面。`side` は 1 か -1
    let place = |u: f32, v: f32, side: f32| {
        let (edge, tip) = match kind {
            Neta::Tamago => (12.0, 24.0),
            Neta::Tako => (5.0, 3.0),
            Neta::Unagi => (6.0, 12.0),
            _ => (4.0, 7.0),
        };
        let full = ((1.0 - v.abs().powf(edge)).max(0.0) * (1.0 - u.abs().powf(tip)).max(0.0)).sqrt();
        let shape = match kind {
            // 尾へ向かって細くなり、尾びれで開く
            Neta::Ebi => 1.0 - 0.50 * step(0.2, 0.80, u) + 0.38 * step(0.80, 1.0, u),
            Neta::Tamago | Neta::Unagi => 1.0,
            // 切り口の波
            Neta::Tako => 0.94 + 0.06 * (u * 19.0 + v.signum()).sin() - 0.22 * u * u,
            _ => 1.0 - 0.10 * u - 0.10 * u * u,
        };
        let skew = if matches!(kind, Neta::Tamago | Neta::Ebi | Neta::Unagi) { 0.0 } else { v * 0.005 };
        // シャリの丸みに沿って、両はじが垂れる
        let y = base - droop * u.abs().powf(2.6) - if flat { 0.0 } else { 0.0026 * v * v };
        let wave = (soft(u * 5.0 + 9.0, v * 2.0 + 9.0, seed) - 0.5) * 0.0011;
        let bump = wave
            + match kind {
                Neta::Ebi => 0.0008 * (u * 26.0).sin() - 0.0014 * (1.0 - step(0.0, 0.10, v.abs())),
                // 包丁の切れ目
                Neta::Ika => -0.0009 * ((u * 21.0 + v * 2.5).sin() * 0.5 + 0.5).powf(10.0),
                Neta::Unagi => 0.0007 * (v * 17.0 + (u * 4.0).sin()).sin(),
                Neta::Tako => 0.0010 * (soft(u * 16.0, v * 7.0, seed + 1) - 0.5),
                Neta::Tamago => -wave * 0.6,
                _ => 0.00022 * (fibre(u, v) * TAU).sin(),
            };
        Vec3::new(u * len / 2.0 + skew, y + side * (thick / 2.0 * full) + bump * side.max(0.0), v * wide / 2.0 * shape)
    };
    for side in [1.0, -1.0] {
        let start = g.pos.len();
        for j in 0..=nv {
            // ふちに点を寄せて、丸みを出す
            let v = ((j as f32 / nv as f32 - 0.5) * TAU / 2.0).sin() * side;
            for i in 0..=nu {
                let u = ((i as f32 / nu as f32 - 0.5) * 2.0).clamp(-1.0, 1.0);
                // 両はじだけ、点を寄せる
                let u = u * (1.0 - 0.02 * (1.0 - u.abs()));
                let e = 0.005;
                let du = place((u + e).min(1.0), v, side) - place((u - e).max(-1.0), v, side);
                let dv = place(u, (v + e).min(1.0), side) - place(u, (v - e).max(-1.0), side);
                let n = (dv.cross(du) * side).normalize_or(Vec3::Y * side);
                // 上の面は v が増える向きと -z がそろうように、裏返して並べる
                g.point(place(u, v, side), n, Vec3::X, Vec2::new(u, v), flesh(kind, u, v, side));
            }
        }
        // 上は z の小さいほうへ向かう並びが表。どちらの面も同じ順でつなげるよう、v の向きを逆にしてある
        let s = start as u32;
        let w = nu as u32 + 1;
        for j in 0..nv as u32 {
            for i in 0..nu as u32 {
                let a = s + j * w + i;
                let (b, d) = (a + 1, a + w);
                g.idx.extend([a, d + 1, b, a, d, d + 1]);
            }
        }
    }
    if flat {
        return g.mesh();
    }
    let top = SHARI.y + thick * 0.88;
    if matches!(kind, Neta::Tamago | Neta::Unagi) {
        // のりの帯
        g.cuboid(Vec3::new(0.0, top + 0.0004, 0.0), Vec3::new(0.010, 0.0009, wide + 0.002), 0.0003, NORI);
        for z in [-1.0, 1.0] {
            let c = Vec3::new(0.0, top / 2.0, z * (wide / 2.0 + 0.0008));
            g.cuboid(c, Vec3::new(0.010, top, 0.0009), 0.0003, NORI);
        }
    }
    if kind == Neta::Aji {
        // おろししょうがと、小口ねぎ
        for i in 0..22 {
            let r = |k| rnd(i, k, 61) - 0.5;
            let at = Vec3::new(r(0) * 0.011, top + 0.0012 + (r(1) + 0.5) * 0.0026, r(2) * 0.009);
            g.ball(at, Quat::from_rotation_y(r(3) * TAU), Vec3::new(0.0021, 0.0013, 0.0017), (8, 5), [0.80, 0.62, 0.22]);
        }
        for i in 0..13 {
            let r = |k| rnd(i, k, 62) - 0.5;
            let at = Vec3::new(r(0) * 0.017, top + 0.0030 + (r(1) + 0.5) * 0.0022, r(2) * 0.012);
            onion(&mut g, at, Quat::from_euler(EulerRot::XYZ, r(3) * 2.0, r(4) * 6.0, r(5) * 2.0));
        }
    }
    g.mesh()
}

/// 小口切りのねぎ1つ。原点は輪のまん中
fn onion(g: &mut Geo, at: Vec3, turn: Quat) {
    let old = std::mem::replace(&mut g.at, Transform::from_translation(at).with_rotation(turn));
    let ring = [(0.0011, -0.0007), (0.0019, -0.0007), (0.0020, 0.0), (0.0019, 0.0007), (0.0011, 0.0007), (0.0011, -0.0007)];
    g.lathe_tint(Vec3::ZERO, &ring, 9, |k, _| if k == 1 || k == 2 { [0.07, 0.27, 0.025] } else { [0.34, 0.55, 0.13] });
    g.at = old;
}

/// 軍艦。のりの壁の中に、いくらやネギトロを盛る。バットの中では、1すくいの山
fn gunkan(g: &mut Geo, kind: Neta, flat: bool) {
    let (a, b) = (0.0275, 0.0135);
    let high = SHARI.y + 0.0085;
    if !flat {
        // のりの壁。外側と内側と、上のふち
        let ring = |g: &mut Geo, grow: f32, y: f32, out: f32| {
            for i in 0..=64 {
                let t = i as f32 / 64.0 * TAU;
                let (s, c) = t.sin_cos();
                let sq = |v: f32| v.signum() * v.abs().powf(0.72);
                let wob = 1.0 + (soft(t * 3.0, y * 200.0, 71) - 0.5) * 0.03;
                let n = Vec3::new(c / a, 0.0, s / b).normalize() * out;
                let lip = if y > high * 0.9 { (soft(t * 4.0, 0.0, 72) - 0.5) * 0.0012 } else { 0.0 };
                let tone = 0.7 + soft(t * 14.0, y * 900.0, 73) * 0.9;
                let p = Vec3::new(sq(c) * (a + grow) * wob, y + lip, sq(s) * (b + grow) * wob);
                g.point(p, n, Vec3::X, Vec2::new(t, y), NORI.map(|v| v * tone));
            }
        };
        let walls = [(0.0010, 0.0, high, 1.0), (0.0004, high, SHARI.y * 0.6, -1.0)];
        for (grow, y0, y1, out) in walls {
            let start = g.pos.len();
            for k in 0..=8 {
                ring(g, grow, y0 + (y1 - y0) * k as f32 / 8.0, out);
            }
            let s = start as u32;
            for j in 0..8u32 {
                for i in 0..64u32 {
                    let p = s + j * 65 + i;
                    let (q, r) = (p + 1, p + 65);
                    g.idx.extend([p, r + 1, q, p, r, r + 1]);
                }
            }
        }
    }
    // 盛る所。平らなときは、小さい山にする
    let (la, lb, y0) = if flat { (0.019, 0.013, 0.0) } else { (a * 0.94, b * 0.92, high - 0.0045) };
    let dome = |x: f32, z: f32| {
        let d = ((x / la).powi(2) + (z / lb).powi(2)).min(1.0);
        y0 + (if flat { 0.008 } else { 0.0062 }) * (1.0 - d * d).sqrt()
    };
    if kind == Neta::Ikura {
        let r = 0.0029;
        // 蜂の巣の並びを、少しくずす。下の段にも置いて、すき間を埋める
        for (layer, sink) in [(0, 0.0), (1, 0.0034)] {
            for i in -8..=8i32 {
                for j in -5..=5i32 {
                    let k = i * 31 + j * 7 + layer * 501;
                    let jit = |n| (rnd(k, n, 81) - 0.5) * 0.0016;
                    let x = (i as f32 + (j.rem_euclid(2) as f32) * 0.5 + layer as f32 * 0.5) * r * 1.86 + jit(0);
                    let z = (j as f32 + layer as f32 * 0.4) * r * 1.62 + jit(1);
                    if (x / la).powi(2) + (z / lb).powi(2) > 0.98 {
                        continue;
                    }
                    let at = Vec3::new(x, (dome(x, z) - sink + jit(2)).max(r * 0.9), z);
                    let tone = 0.75 + rnd(k, 3, 81) * 0.45;
                    let size = r * (0.94 + rnd(k, 4, 81) * 0.14);
                    let n = if flat { (10, 6) } else { (16, 10) };
                    g.ball(at, Quat::IDENTITY, Vec3::splat(size), n, [0.74 * tone, 0.098 * tone, 0.008 * tone]);
                }
            }
        }
        return;
    }
    // ネギトロ。たたいた身の、細かいでこぼこ
    let (nr, nt) = (if flat { 12 } else { 26 }, if flat { 28 } else { 64 });
    let at = |k: f32, t: f32| {
        let (s, c) = t.sin_cos();
        let (x, z) = (c * la * k, s * lb * k);
        let rough = (soft(x * 520.0 + 50.0, z * 520.0 + 50.0, 91) - 0.5) * 0.0026 + (soft(x * 1300.0 + 90.0, z * 1300.0 + 90.0, 92) - 0.5) * 0.0011;
        Vec3::new(x, dome(x, z) + rough * (1.0 - k.powi(6)), z)
    };
    let start = g.pos.len();
    for j in 0..=nr {
        let k = (j as f32 / nr as f32).sqrt();
        for i in 0..=nt {
            let t = i as f32 / nt as f32 * TAU;
            let p = at(k, t);
            let e = 0.0004;
            let h = |dx: f32, dz: f32| {
                let (x, z) = (p.x + dx, p.z + dz);
                let k = ((x / la).powi(2) + (z / lb).powi(2)).sqrt().min(1.0);
                at(k, (z / lb).atan2(x / la)).y
            };
            let n = Vec3::new(h(-e, 0.0) - h(e, 0.0), 2.0 * e, h(0.0, -e) - h(0.0, e)).normalize();
            let fat = soft(p.x * 700.0 + 40.0, p.z * 700.0 + 40.0, 93);
            g.point(p, n, Vec3::X, Vec2::new(p.x, p.z), mix([0.62, 0.105, 0.085], [0.80, 0.36, 0.28], step(0.45, 0.85, fat)));
        }
    }
    let s = start as u32;
    let w = nt as u32 + 1;
    for j in 0..nr as u32 {
        for i in 0..nt as u32 {
            let p = s + j * w + i;
            let (q, r) = (p + 1, p + w);
            g.idx.extend([p, q, r + 1, p, r + 1, r]);
        }
    }
    for i in 0..if flat { 3 } else { 15 } {
        let r = |k| rnd(i, k, 95) - 0.5;
        let (x, z) = (r(0) * la * 1.1, r(1) * lb * 1.1);
        onion(g, Vec3::new(x, dome(x, z) + 0.0012, z), Quat::from_euler(EulerRot::XYZ, r(2) * 1.6, r(3) * 6.0, r(4) * 1.6));
    }
}

/// 身の筋の並び。1ごとに1本
fn fibre(u: f32, v: f32) -> f32 {
    u * 5.2 + v * 0.8 + v * v * 0.9 + (soft(u * 3.0 + 5.0, v * 1.5 + 5.0, 41) - 0.5) * 0.7
}

/// ネタの色。筋と脂の線。値は、光の計算に使う反射の割合
fn flesh(kind: Neta, u: f32, v: f32, side: f32) -> Rgb {
    let seed = kind as i32 * 10;
    let f = fibre(u, v);
    // くり返しの線。1 が線のまん中
    let line = |x: f32, w: f32| 1.0 - step(0.0, w, (x.rem_euclid(1.0) - 0.5).abs());
    let blot = soft(u * 4.0 + 7.0, v * 2.0 + 7.0, seed + 3);
    let fine = soft(u * 40.0 + 7.0, v * 6.0 + 7.0, seed + 4);
    let salmon = |fat: f32| {
        let meat = mix([0.74, 0.105, 0.016], [0.86, 0.17, 0.035], blot * 0.7 + fine * 0.3);
        mix(meat, [0.93, 0.52, 0.27], fat)
    };
    let fat = line(f, 0.17) * (0.55 + 0.45 * soft(u * 6.0 + 3.0, v * 3.0 + 3.0, 43));
    match kind {
        Neta::Maguro => {
            let meat = mix([0.235, 0.0065, 0.0095], [0.36, 0.016, 0.018], blot * 0.6 + fine * 0.4);
            mix(meat, [0.50, 0.085, 0.070], line(f, 0.13) * 0.42)
        }
        Neta::Salmon => salmon(fat * 0.80),
        Neta::Aburi => {
            // 炙った面。脂の白い焼け色の中に、こげが散る
            let heat = step(0.30, 0.62, soft(u * 5.0 + 2.0, v * 2.2 + 2.0, 51) * 0.75 + fine * 0.35) * side.max(0.0);
            let burn = step(0.62, 0.86, soft(u * 9.0 + 4.0, v * 4.0 + 4.0, 52) * 0.8 + fine * 0.35) * side.max(0.0);
            mix(mix(salmon(fat * 0.8), [0.72, 0.36, 0.17], heat * 0.8), [0.10, 0.032, 0.012], burn * 0.85)
        }
        Neta::Ebi => {
            let tail = step(0.70, 0.78, u);
            let band = line(u * 4.6 + 0.2 + (blot - 0.5) * 0.3, 0.34) * step(0.0, 0.5, v.abs() + 0.15);
            let meat = mix([0.84, 0.66, 0.54], [0.80, 0.135, 0.030], band * 0.90);
            let back = mix(meat, [0.86, 0.72, 0.62], 1.0 - step(0.02, 0.16, v.abs()));
            mix(if side < 0.0 { [0.84, 0.68, 0.58] } else { back }, [0.52, 0.030, 0.008], tail)
        }
        Neta::Hamachi => {
            let meat = mix([0.66, 0.36, 0.27], [0.76, 0.50, 0.40], blot * 0.5 + fine * 0.3 + line(f, 0.16) * 0.35);
            // 血合い
            mix(meat, [0.33, 0.018, 0.016], step(0.40, 0.70, v + (blot - 0.5) * 0.35) * 0.92)
        }
        Neta::Aji => {
            // 皮の側は銀色、身は淡い桃色
            let skin = step(-0.15, 0.25, v + (blot - 0.5) * 0.35) * side.max(0.0);
            let shine = mix([0.36, 0.42, 0.45], [0.62, 0.66, 0.66], fine * 0.6 + step(0.3, 0.9, v) * 0.4);
            let dark = step(0.62, 0.95, v) * 0.75;
            mix(mix([0.60, 0.27, 0.21], [0.70, 0.40, 0.33], blot), mix(shine, [0.07, 0.10, 0.12], dark), skin)
        }
        Neta::Ika => {
            let cut = ((u * 21.0 + v * 2.5).sin() * 0.5 + 0.5).powf(10.0);
            mix(mix([0.84, 0.83, 0.77], [0.90, 0.89, 0.85], blot), [0.58, 0.58, 0.54], cut * 0.45)
        }
        Neta::Tako => {
            // まわりの皮だけが赤紫で、中は白い
            let rim = step(0.60, 0.80, v.abs().max(u.abs().powi(2)) + (blot - 0.5) * 0.16);
            let skin = mix([0.36, 0.028, 0.040], [0.55, 0.10, 0.10], fine);
            // 吸盤
            let cup = |c: f32| 1.0 - step(0.045, 0.075, ((u - c).powi(2) + ((v - 0.74) * 0.42).powi(2)).sqrt());
            let cups = [-0.55, -0.22, 0.11, 0.44].map(cup).into_iter().fold(0.0, f32::max);
            mix(mix(mix([0.84, 0.75, 0.68], [0.90, 0.84, 0.79], fine), skin, rim), [0.82, 0.66, 0.62], cups * 0.8)
        }
        Neta::Unagi => {
            // たれの照りと、身の細かい筋、ふちのこげ
            let grain = soft(u * 7.0 + 3.0, v * 13.0 + 3.0, seed + 5);
            let meat = mix([0.30, 0.085, 0.014], [0.52, 0.20, 0.045], grain * 0.7 + blot * 0.3);
            let char = step(0.66, 1.0, v.abs() + (fine - 0.5) * 0.3) * 0.75 + step(0.72, 0.92, soft(u * 11.0, v * 6.0, seed + 6)) * 0.5;
            if side < 0.0 { [0.12, 0.10, 0.09] } else { mix(meat, [0.055, 0.016, 0.006], char) }
        }
        Neta::Tamago => {
            let layer = line(v * 2.4, 0.10) * 0.22 * (1.0 - side.max(0.0) * 0.6);
            let brown = step(0.55, 0.9, soft(u * 8.0 + 1.0, v * 3.0 + 1.0, seed + 7)) * 0.40 * side.max(0.0);
            mix(mix([0.88, 0.52, 0.055], [0.92, 0.60, 0.10], blot), [0.56, 0.21, 0.022], layer + brown)
        }
        Neta::Ikura | Neta::Negitoro => WHITE,
    }
}

/// 皿の外の半径
pub const DISH_R: f32 = 0.074;
/// 積んだときの1枚の厚み
pub const DISH_STEP: f32 = 0.0125;
/// 皿の上の面の高さ
pub const DISH_TOP: f32 = 0.0085;

/// 皿1枚。原点は底の中心
pub fn dish() -> Mesh {
    let mut g = Geo::default();
    let (r, white, red, gold) = (DISH_R, [0.80, 0.79, 0.76], [0.30, 0.012, 0.016], [0.55, 0.36, 0.10]);
    let profile = [
        (0.0, 0.002),
        (0.036, 0.002),
        (0.037, 0.0),
        (0.041, 0.0),
        (0.042, 0.003),
        (r * 0.80, 0.0068),
        (r * 0.97, 0.0150),
        (r, 0.0172),
        (r * 0.985, 0.0182),
        (r * 0.95, 0.0172),
        (r * 0.80, 0.0098),
        (r * 0.70, 0.0085),
        (0.0, 0.0085),
    ];
    g.lathe_tint(Vec3::ZERO, &profile, 48, |k, _| match k {
        0..=5 => white,
        6..=8 => gold,
        _ => red,
    });
    g.mesh()
}

/// 選んでいる物を囲む輪。1辺2の正方形の枠で、`half` に合わせて作る
pub fn frame(half: Vec2) -> Mesh {
    let mut g = Geo::default();
    let (t, arm) = (0.0035, (half.min_element() * 0.7).min(0.05));
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let c = Vec3::new(sx * half.x, 0.0, sz * half.y);
        g.cuboid(c - Vec3::X * sx * arm / 2.0, Vec3::new(arm + t, t, t), t * 0.4, WHITE);
        g.cuboid(c - Vec3::Z * sz * arm / 2.0, Vec3::new(t, t, arm + t), t * 0.4, WHITE);
    }
    g.mesh()
}
