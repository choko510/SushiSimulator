//! 質感と光。絵は全部、起動時に計算で作る。
//! 厨房は清潔に見せるので、gamebase 7章のうち、使うのは粗さのむらだけ（はげ、さび、泥は使わない）。

use crate::layout::*;
use crate::shape::{Geo, rnd};
use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    asset::RenderAssetUsages,
    camera::{Exposure, Hdr},
    core_pipeline::tonemapping::Tonemapping,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    math::Affine2,
    light::ParallaxCorrection,
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceAmbientOcclusionQualityLevel},
    post_process::bloom::Bloom,
    prelude::*,
    render::view::{ColorGrading, ColorGradingGlobal, ColorGradingSection},
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension},
};

/// 素材の種類。同じ種類の形は1つのメッシュにまとめる。色は頂点の色で変える
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Mat {
    /// 磨いたステンレス
    Steel,
    /// つやを消した塗装、樹脂、ゴム
    Matte,
    /// 陶器、つやのある樹脂
    Gloss,
    /// ビニールの張り地
    Vinyl,
    Wood,
    KitchenFloor,
    HallFloor,
    /// 光っている面（白、電球色、画面の青）
    Lamp,
    Warm,
    Cool,
    /// 窓の外の昼の光
    Day,
    /// 字の絵を貼る面
    Sign,
    /// 光る看板
    SignLit,
    /// 半分透ける仕切り
    Frost,
}
const MATS: usize = 14;

#[derive(Resource)]
pub struct Look {
    mats: Vec<Handle<StandardMaterial>>,
    pub rice: Handle<StandardMaterial>,
    pub fish: Handle<StandardMaterial>,
    pub mark: Handle<StandardMaterial>,
    pub kitchen_env: Handle<Image>,
    pub hall_env: Handle<Image>,
}
impl Look {
    pub fn mat(&self, m: Mat) -> Handle<StandardMaterial> {
        self.mats[m as usize].clone()
    }
}

/// 種類ごとに形をためて、まとめて置く
#[derive(Default)]
pub struct Batch {
    geos: [Geo; MATS],
}
impl Batch {
    pub fn on(&mut self, m: Mat) -> &mut Geo {
        &mut self.geos[m as usize]
    }
    /// これから足す形を、まとめて動かす
    pub fn move_to(&mut self, t: Transform) {
        for g in &mut self.geos {
            g.at = t;
        }
    }
    pub fn spawn(self, parent: &mut ChildSpawnerCommands, look: &Look, meshes: &mut Assets<Mesh>) {
        for (g, m) in self.geos.into_iter().zip(&look.mats) {
            let mesh = g.mesh();
            if mesh.count_vertices() > 0 {
                parent.spawn((Mesh3d(meshes.add(mesh)), MeshMaterial3d(m.clone())));
            }
        }
    }
}

const REPEAT: ImageAddressMode = ImageAddressMode::Repeat;

/// くり返しの絵を、縮めた絵つきで作る。縮めた絵がないと、床が遠くでちらつく
fn picture(size: usize, srgb: bool, f: impl Fn(usize, usize) -> [f32; 3]) -> Image {
    let mut level: Vec<[f32; 3]> = (0..size * size).map(|i| f(i % size, i / size)).collect();
    let (mut n, mut data, mut mips) = (size, vec![], 0);
    let encode = |v: f32| {
        let v = v.clamp(0.0, 1.0);
        let v = if !srgb {
            v
        } else if v <= 0.003_130_8 {
            v * 12.92
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        (v * 255.0 + 0.5) as u8
    };
    loop {
        data.extend(level.iter().flat_map(|p| [encode(p[0]), encode(p[1]), encode(p[2]), 255]));
        mips += 1;
        if n == 1 {
            break;
        }
        let half = n / 2;
        let at = |x: usize, y: usize| level[y * n + x];
        level = (0..half * half)
            .map(|i| {
                let (x, y) = (i % half * 2, i / half * 2);
                let four = [at(x, y), at(x + 1, y), at(x, y + 1), at(x + 1, y + 1)];
                [0, 1, 2].map(|c| four.iter().map(|p| p[c]).sum::<f32>() / 4.0)
            })
            .collect();
        n = half;
    }
    let format = if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm };
    let extent = Extent3d { width: size as u32, height: size as u32, depth_or_array_layers: 1 };
    let mut img = Image::new_fill(extent, TextureDimension::D2, &[0; 4], format, RenderAssetUsages::RENDER_WORLD);
    img.texture_descriptor.mip_level_count = mips;
    img.data = Some(data);
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: REPEAT,
        address_mode_v: REPEAT,
        anisotropy_clamp: 16,
        ..ImageSamplerDescriptor::linear()
    });
    img
}

/// 端がつながる、なめらかなむら。`nx`、`ny` は絵の中のくり返しの数
fn cloud(x: f32, y: f32, nx: i32, ny: i32, seed: i32) -> f32 {
    let (fx, fy) = (x * nx as f32, y * ny as f32);
    let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (s(fx.fract()), s(fy.fract()));
    let r = |a: i32, b: i32| rnd((ix + a).rem_euclid(nx), (iy + b).rem_euclid(ny), seed);
    let top = r(0, 0) + (r(1, 0) - r(0, 0)) * tx;
    let low = r(0, 1) + (r(1, 1) - r(0, 1)) * tx;
    top + (low - top) * ty
}

/// ステンレスの粗さ（G）。細い磨き目と、拭いた跡の大きなむら
fn steel() -> Image {
    picture(512, false, |x, y| {
        let (u, v) = (x as f32 / 512.0, y as f32 / 512.0);
        let hair = cloud(u, v, 3, 256, 1) * 0.5 + cloud(u, v, 7, 512, 2) * 0.5;
        let wipe = cloud(u, v, 4, 3, 3) * 0.6 + cloud(u, v, 9, 7, 4) * 0.4;
        [1.0, 0.80 + hair * 0.10 + wipe * 0.06, 1.0]
    })
}
/// 磨き目の凹凸。目に沿った向き（u）にはなめらかで、横切る向きに細かく波打つので、映り込みが目を横切って伸びる
fn brushed() -> Image {
    picture(512, false, |x, y| {
        let (u, v) = (x as f32 / 512.0, y as f32 / 512.0);
        let hair = cloud(u, v, 2, 512, 31) * 0.75 + cloud(u, v, 5, 256, 32) * 0.25 - 0.5;
        // 板のわずかなゆがみ
        let bend = |s| cloud(u, v, 3, 3, s) - 0.5;
        [0.5 + bend(33) * 0.0015, 0.5 + hair * 0.06 + bend(34) * 0.0015, 1.0]
    })
}

/// 厨房の床。10cm角のタイル4枚
fn tiles() -> Image {
    picture(512, true, |x, y| {
        let (cx, cy) = (x / 128, y / 128);
        let edge = |p: usize| (p % 128).min(127 - p % 128) as f32;
        let d = edge(x).min(edge(y));
        let tone = 0.92 + rnd(cx as i32, cy as i32, 5) * 0.16;
        let grain = 0.94 + rnd(x as i32, y as i32, 6) * 0.12;
        let t = ((d - 2.0) / 2.5).clamp(0.0, 1.0);
        let (tile, joint) = ([0.42, 0.345, 0.26], [0.17, 0.145, 0.12]);
        [0, 1, 2].map(|i| joint[i] + (tile[i] * tone * grain - joint[i]) * t)
    })
}

/// 客席の床。灰色の長い板を、山形に組む
fn chevron() -> Image {
    const L: i32 = 4;
    const CELL: i32 = 64;
    picture((CELL * L * 2) as usize, true, |x, y| {
        let (x, y) = (x as i32, y as i32);
        let (i, j) = (x / CELL, y / CELL);
        let k = (i - j).rem_euclid(2 * L);
        // 横の板なら (始まりの i, j)、縦の板なら (i, 始まりの j)
        let flat = k < L;
        let along = if flat { k } else { 2 * L - 1 - k };
        let id = if flat { ((i - k).rem_euclid(2 * L), j) } else { (i, (j - along).rem_euclid(2 * L)) };
        let (fx, fy) = (x % CELL, y % CELL);
        let (run, side) = if flat { (along * CELL + fx, fy) } else { (along * CELL + fy, fx) };
        let d = run.min(L * CELL - 1 - run).min(side.min(CELL - 1 - side));
        let tone = 0.78 + rnd(id.0, id.1, 11 + flat as i32) * 0.40;
        let (u, v) = (run as f32 / 256.0, side as f32 / 64.0);
        let grain = 0.90 + cloud(u, v, 3, 14, id.0 * 9 + id.1) * 0.20;
        let base = [0.200, 0.190, 0.178];
        let t = if d < 1 { 0.45 } else { 1.0 };
        [0, 1, 2].map(|c| base[c] * tone * grain * t)
    })
}

/// 明るい木目。長いほうが u
fn wood() -> Image {
    picture(512, true, |x, y| {
        let (u, v) = (x as f32 / 512.0, y as f32 / 512.0);
        let sway = cloud(u, v, 3, 5, 21) * 0.05;
        let ring = cloud(u, v + sway, 2, 34, 22) * 0.55 + cloud(u, v + sway, 4, 110, 23) * 0.45;
        let pore = (cloud(u, v, 24, 256, 24) - 0.72).max(0.0) * 0.5;
        let k = 0.84 + ring * 0.24 - pore;
        [k, k * 0.985, k * 0.96]
    })
}

/// 映り込みの絵の、1面の大きさ
pub const FACE: usize = 128;
/// 絵の面（+x -x +y -y +z -z）と、その中の場所（0〜1）が指す向き。左手系で並ぶので、Bevy は読むときに z を裏返す
pub fn cube_dirs(face: usize, at: Vec2) -> Vec3 {
    let (a, b) = (at.x * 2.0 - 1.0, at.y * 2.0 - 1.0);
    let d = match face {
        0 => Vec3::new(1.0, -b, -a),
        1 => Vec3::new(-1.0, -b, a),
        2 => Vec3::new(a, 1.0, b),
        3 => Vec3::new(a, -1.0, -b),
        4 => Vec3::new(a, -b, 1.0),
        _ => Vec3::new(-a, -b, -1.0),
    };
    (d * Vec3::new(1.0, 1.0, -1.0)).normalize()
}

/// 部屋を見回した明るさ（cd/m²）。ステンレスの映り込みと、まわりからの光になる。
/// 撮った絵（bake.rs）があればそれを使い、なければ部屋を箱に見立てて計算する
fn surround(baked: &std::path::Path, (lo, hi): (Vec3, Vec3), glow: impl Fn(Vec3, Vec3) -> Vec3) -> Image {
    let mut data = Vec::with_capacity(FACE * FACE * 6 * 8);
    let one = half::f16::ONE.to_le_bytes();
    if let Some(b) = std::fs::read(baked).ok().filter(|b| b.len() == FACE * FACE * 6 * 6) {
        for rgb in b.as_chunks::<6>().0 {
            data.extend(rgb);
            data.extend(one);
        }
    } else {
        let eye = (lo + hi) / 2.0;
        for i in 0..FACE * FACE * 6 {
            let at = Vec2::new((i % FACE) as f32 + 0.5, (i / FACE % FACE) as f32 + 0.5) / FACE as f32;
            let d = cube_dirs(i / FACE / FACE, at);
            let t = [0, 1, 2].map(|i| (if d[i] > 0.0 { hi[i] - eye[i] } else { lo[i] - eye[i] }) / d[i]);
            let k = (0..3).min_by(|a, b| t[*a].total_cmp(&t[*b])).unwrap_or(1);
            let mut n = Vec3::ZERO;
            n[k] = -d[k].signum();
            let c = glow(eye + d * t[k], n);
            for v in [c.x, c.y, c.z, 1.0] {
                data.extend(half::f16::from_f32(v).to_le_bytes());
            }
        }
    }
    let size = Extent3d { width: FACE as u32, height: FACE as u32, depth_or_array_layers: 6 };
    let mut img = Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba16Float, RenderAssetUsages::all());
    img.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    img
}

/// 天井の蛍光灯。中心の (x, z)
pub const TUBES: [(f32, f32); 3] = [(-1.7, 1.45), (0.25, 1.45), (2.1, 1.45)];
/// 蛍光灯の、幅と奥行きの半分
pub const TUBE: Vec2 = Vec2::new(0.62, 0.11);

fn kitchen_glow(p: Vec3, n: Vec3) -> Vec3 {
    if n.y < -0.5 {
        let lit = TUBES.iter().any(|t| (p.x - t.0).abs() < TUBE.x && (p.z - t.1).abs() < TUBE.y);
        return if lit { Vec3::new(5200.0, 5400.0, 5300.0) } else { Vec3::splat(70.0) };
    }
    if n.y > 0.5 {
        return Vec3::new(120.0, 110.0, 98.0);
    }
    // 壁は、上ほど明るく、作業台より下は暗い
    let up = ((p.y - 0.2) / 2.2).clamp(0.0, 1.0);
    let v = if p.y < COUNTER_Y { 45.0 } else { 75.0 + 70.0 * up };
    Vec3::new(v, v * 0.985, v * 0.95)
}

fn hall_glow(p: Vec3, n: Vec3) -> Vec3 {
    if n.y < -0.5 {
        let cell = |v: f32| (v / 1.8).rem_euclid(1.0) - 0.5;
        let lit = Vec2::new(cell(p.x - HALL_DX), cell(p.z)).length() < 0.09;
        return if lit { Vec3::new(9000.0, 7600.0, 5600.0) } else { Vec3::new(95.0, 90.0, 82.0) };
    }
    if n.y > 0.5 {
        return Vec3::new(120.0, 110.0, 96.0);
    }
    if n.x > 0.5 && (1.35..2.35).contains(&p.y) {
        return Vec3::new(900.0, 1050.0, 1200.0);
    }
    if p.y < 1.1 { Vec3::new(55.0, 48.0, 36.0) } else { Vec3::new(105.0, 97.0, 84.0) }
}

pub struct LookPlugin;
impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PreStartup, setup);
    }
}

pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    signs: Res<crate::signs::Signs>,
    folder: Res<crate::Folder>,
) {
    let base = StandardMaterial::default;
    // 光る面も、ほかと同じ露出で写す。既定の 0 だと、露出が掛からず真っ白に飛ぶ
    let glow = |r: f32, g: f32, b: f32| StandardMaterial {
        base_color: Color::BLACK,
        emissive_exposure_weight: 1.0,
        emissive: LinearRgba::rgb(r, g, b),
        ..base()
    };
    let rough = |v: f32, reflect: f32| StandardMaterial { perceptual_roughness: v, reflectance: reflect, ..base() };
    let scale = |per: f32| Affine2::from_scale(Vec2::splat(1.0 / per));
    let steel = images.add(steel());
    let list = vec![
        StandardMaterial {
            base_color: Color::linear_rgb(0.62, 0.61, 0.59),
            metallic: 1.0,
            // anisotropy_strength（磨き目の向き）は、灯りの近くで真っ白に飛ぶので使わない。磨き目は粗さの絵で出す
            perceptual_roughness: 0.44,
            normal_map_texture: Some(images.add(brushed())),
            metallic_roughness_texture: Some(steel),
            uv_transform: scale(0.28),
            ..base()
        },
        rough(0.62, 0.45),
        rough(0.16, 0.5),
        rough(0.42, 0.45),
        StandardMaterial { base_color_texture: Some(images.add(wood())), uv_transform: scale(0.8), ..rough(0.48, 0.45) },
        StandardMaterial { base_color_texture: Some(images.add(tiles())), uv_transform: scale(0.4), ..rough(0.40, 0.5) },
        StandardMaterial {
            base_color_texture: Some(images.add(chevron())),
            uv_transform: Affine2::from_scale_angle_translation(Vec2::splat(1.0 / 1.2), FRAC, Vec2::ZERO),
            ..rough(0.50, 0.45)
        },
        glow(5200.0, 5400.0, 5300.0),
        glow(3200.0, 2050.0, 950.0),
        glow(150.0, 330.0, 560.0),
        glow(900.0, 1050.0, 1200.0),
        StandardMaterial { base_color_texture: Some(signs.image.clone()), ..rough(0.4, 0.5) },
        StandardMaterial {
            base_color: Color::BLACK,
            emissive: LinearRgba::rgb(330.0, 330.0, 330.0),
            emissive_exposure_weight: 1.0,
            emissive_texture: Some(signs.image.clone()),
            ..rough(0.3, 0.5)
        },
        StandardMaterial {
            base_color: Color::linear_rgba(0.80, 0.84, 0.84, 0.62),
            alpha_mode: AlphaMode::Blend,
            ..rough(0.55, 0.4)
        },
    ];
    debug_assert_eq!(list.len(), MATS);
    let look = Look {
        mats: list.into_iter().map(|m| mats.add(m)).collect(),
        rice: mats.add(rough(0.40, 0.5)),
        // ネタ。水気は粗さの低さだけで出す。つやの層（clearcoat）を重ねると、色が白っぽく沈む
        fish: mats.add(rough(0.27, 0.5)),
        mark: mats.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: LinearRgba::rgb(900.0, 520.0, 60.0),
            emissive_exposure_weight: 1.0,
            ..base()
        }),
        kitchen_env: images.add(surround(&folder.0.join("env/kitchen.bin"), room_box(Room::Kitchen), kitchen_glow)),
        hall_env: images.add(surround(&folder.0.join("env/hall.bin"), room_box(Room::Hall), hall_glow)),
    };
    let light = |i: &Handle<Image>| GeneratedEnvironmentMapLight { environment_map: i.clone(), intensity: 1.0, ..default() };
    // 部屋の箱に合わせて、映る場所を正す。箱の面が壁や天井とぴったり重なると、丸めの誤差で当たる面が
    // 入れ替わってまだらになるので、少し外へ出す（SKIN）。効く範囲は、それより外まで取る（PAD）
    const SKIN: f32 = 0.02;
    const PAD: f32 = 0.10;
    for (r, env) in [(Room::Kitchen, &look.kitchen_env), (Room::Hall, &look.hall_env)] {
        let (lo, hi) = room_box(r);
        let size = hi - lo;
        commands.spawn((
            LightProbe::default(),
            light(env),
            ParallaxCorrection::Custom((size + SKIN * 2.0) / (size + PAD * 2.0) * 0.5),
            Transform::from_translation((lo + hi) / 2.0).with_scale(size + PAD * 2.0),
        ));
    }
    commands.insert_resource(Eyeless { exposure: EXPOSURE, env: [light(&look.kitchen_env), light(&look.hall_env)] });
    commands.insert_resource(look);
}
/// 映り込みを撮るカメラに要るもの
#[derive(Resource)]
pub struct Eyeless {
    pub exposure: Exposure,
    pub env: [GeneratedEnvironmentMapLight; 2],
}
/// 厨房の明るさは約600ルクス。露出はそれに合わせる
const EXPOSURE: Exposure = Exposure { ev100: 7.4 };
/// 客席の床の山形を、通路に対して斜めに見せる
const FRAC: f32 = std::f32::consts::FRAC_PI_4;

/// 遊ぶ人の目
pub fn camera(look: &Look, fov: f32) -> impl Bundle {
    (
        Camera3d::default(),
        Hdr,
        Msaa::Off,
        Projection::Perspective(PerspectiveProjection {
            fov: fov.to_radians(),
            near: 0.03,
            far: 40.0,
            ..default()
        }),
        EXPOSURE,
        // AgX は魚の色が白っぽく抜ける。4つを同じ視点で撮り比べ、目標の写真にいちばん近いものにした
        Tonemapping::AcesFitted,
        ColorGrading::with_identical_sections(
            ColorGradingGlobal { post_saturation: 0.96, ..default() },
            ColorGradingSection::default(),
        ),
        Bloom { intensity: 0.06, ..Bloom::NATURAL },
        TemporalAntiAliasing::default(),
        ScreenSpaceAmbientOcclusion {
            quality_level: ScreenSpaceAmbientOcclusionQualityLevel::High,
            constant_object_thickness: 0.2,
            ..default()
        },
        GeneratedEnvironmentMapLight { environment_map: look.kitchen_env.clone(), intensity: 1.0, ..default() },
    )
}

/// 下向きの灯り
pub fn down_light(at: Vec3, lumens: f32, color: Color, shadow: bool) -> impl Bundle {
    (
        SpotLight {
            color,
            intensity: lumens,
            range: 7.0,
            radius: 0.12,
            outer_angle: 1.35,
            inner_angle: 0.7,
            shadow_maps_enabled: shadow,
            ..default()
        },
        Transform::from_translation(at).looking_to(Vec3::NEG_Y, Vec3::Z),
    )
}
