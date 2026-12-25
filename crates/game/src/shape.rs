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

/// 切り身1枚。原点はシャリの底の中心。`flat` は、バットに並んでいるときの平らな形
pub fn neta(kind: Neta, flat: bool) -> Mesh {
    let mut g = Geo::default();
    let (len, wide, thick) = match kind {
        Neta::Tamago => (0.066, 0.029, 0.012),
        Neta::Ebi => (0.074, 0.030, 0.007),
        Neta::Ika => (0.070, 0.028, 0.005),
        _ => (0.076, 0.030, 0.0065),
    };
    let droop = if flat {
        0.0
    } else if kind == Neta::Tamago {
        0.001
    } else {
        0.013
    };
    let base = if flat { thick * 0.5 } else { SHARI.y + thick * 0.35 };
    let (nu, nv) = (72, 16);
    // 上の面と下の面。`side` は 1 か -1
    let place = |u: f32, v: f32, side: f32| {
        let (edge, tip) = if kind == Neta::Tamago { (12.0, 24.0) } else { (4.0, 7.0) };
        let full = ((1.0 - v.abs().powf(edge)).max(0.0) * (1.0 - u.abs().powf(tip)).max(0.0)).sqrt();
        let shape = match kind {
            // 尾へ向かって細くなる
            Neta::Ebi => 1.0 - 0.45 * ((u - 0.35) / 0.65).clamp(0.0, 1.0),
            Neta::Tamago => 1.0,
            _ => 1.0 - 0.10 * u - 0.10 * u * u,
        };
        let skew = if matches!(kind, Neta::Tamago | Neta::Ebi) { 0.0 } else { v * 0.005 };
        // シャリの丸みに沿って、両はじが垂れる
        let y = base - droop * u.abs().powf(2.6) - if flat { 0.0 } else { 0.0022 * v * v };
        let bump = if kind == Neta::Ebi { 0.0007 * (u * 26.0).sin() } else { 0.0 };
        Vec3::new(u * len / 2.0 + skew, y + side * (thick / 2.0 * full) + bump * side.max(0.0), v * wide / 2.0 * shape)
    };
    for side in [1.0, -1.0] {
        let start = g.pos.len();
        for j in 0..=nv {
            // ふちに点を寄せて、丸みを出す
            let v = ((j as f32 / nv as f32 - 0.5) * TAU / 2.0).sin() * side;
            for i in 0..=nu {
                let u = ((i as f32 / nu as f32 - 0.5) * TAU / 2.0).sin();
                let e = 0.004;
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
    if kind == Neta::Tamago && !flat {
        // のりの帯
        let nori = [0.012, 0.016, 0.010];
        let top = SHARI.y + thick * 0.88;
        g.cuboid(Vec3::new(0.0, top, 0.0), Vec3::new(0.009, 0.0008, wide + 0.002), 0.0, nori);
        for z in [-1.0, 1.0] {
            let c = Vec3::new(0.0, top / 2.0, z * (wide / 2.0 + 0.0008));
            g.cuboid(c, Vec3::new(0.009, top, 0.0008), 0.0, nori);
        }
    }
    g.mesh()
}

/// 切り身の色。筋と脂の線
fn flesh(kind: Neta, u: f32, v: f32, side: f32) -> Rgb {
    let mix = |a: Rgb, b: Rgb, t: f32| {
        let t = t.clamp(0.0, 1.0);
        [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
    };
    let step = |a: f32, b: f32, x: f32| {
        let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let wob = (u * 3.1 + 0.7).sin() * 0.10 + (v * 4.3 + u * 2.0).sin() * 0.05;
    // くり返しの線。1 が線のまん中
    let line = |x: f32, w: f32| 1.0 - step(0.0, w, ((x + wob).rem_euclid(1.0) - 0.5).abs());
    match kind {
        Neta::Maguro => {
            let fine = line(u * 4.5 + v * 0.9, 0.16) * 0.30;
            let deep = 0.5 + 0.5 * (u * 2.3 + v * 1.7).sin();
            mix(mix([0.36, 0.022, 0.030], [0.50, 0.045, 0.045], deep), [0.68, 0.20, 0.17], fine)
        }
        Neta::Salmon => {
            let fat = line(u * 5.0 - v.abs() * 1.1, 0.13);
            mix([0.90, 0.215, 0.060], [0.97, 0.66, 0.44], fat * 0.85)
        }
        Neta::Ebi => {
            let tail = step(0.66, 0.74, u);
            let band = line(u * 5.5, 0.30) * step(0.05, 0.6, v.abs() + 0.25);
            let meat = mix([0.93, 0.80, 0.70], [0.88, 0.25, 0.08], band * 0.85);
            mix(if side < 0.0 { [0.93, 0.82, 0.74] } else { meat }, [0.70, 0.075, 0.020], tail)
        }
        Neta::Hamachi => {
            let fine = line(u * 4.0 + v * 0.7, 0.18) * 0.35;
            let meat = mix([0.80, 0.50, 0.42], [0.90, 0.72, 0.64], fine);
            // 血合い
            mix(meat, [0.42, 0.05, 0.045], step(0.42, 0.72, v + wob * 0.5) * 0.9)
        }
        Neta::Ika => {
            let cut = line(u * 9.0 + v * 1.5, 0.10) * 0.12;
            mix([0.86, 0.86, 0.82], [0.62, 0.62, 0.60], cut)
        }
        Neta::Tamago => {
            let layer = line(v * 2.4, 0.16) * 0.3;
            let brown = step(0.5, 1.0, rnd((u * 14.0) as i32, (v * 7.0) as i32, 3)) * 0.12;
            mix([0.93, 0.60, 0.085], [0.80, 0.38, 0.045], layer + brown)
        }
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
