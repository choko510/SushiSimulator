//! 映り込みの絵を撮る（`--bake`）。部屋のまん中から6方向を写し、assets/env/ に置く。
//! 店の形や灯りを変えたら撮り直す。金属に金属が映るので、2回続けて撮ると落ち着く（tools/bake.sh）。

use crate::Folder;
use crate::layout::{Room, room_box};
use crate::look::{Eyeless, FACE, cube_dirs};
use crate::player::Peek;
use crate::warm::Calm;
use bevy::{
    camera::{Hdr, RenderTarget},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    prelude::*,
    render::{
        gpu_readback::{Readback, ReadbackComplete},
        render_resource::{TextureFormat, TextureUsages},
    },
};

/// 1面を撮る大きさ。縮めて、ざらつきをならす
const SHOT: usize = 256;
const AXES: [Vec3; 6] = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z];
fn up(d: Vec3) -> Vec3 {
    if d.y.abs() > 0.5 { Vec3::Z } else { Vec3::Y }
}

#[derive(Resource, Default)]
struct Faces {
    images: Vec<Handle<Image>>,
    data: Vec<Option<Vec<u8>>>,
    frames: u32,
}

pub struct BakePlugin;
impl Plugin for BakePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Faces>().add_systems(PostStartup, setup).add_systems(Update, (run, save).chain());
    }
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, mut f: ResMut<Faces>, eyeless: Res<Eyeless>, mut peek: ResMut<Peek>) {
    peek.0 = true;
    for (i, r) in [Room::Kitchen, Room::Hall].into_iter().enumerate() {
        let (lo, hi) = room_box(r);
        for (k, d) in AXES.into_iter().enumerate() {
            let mut img = Image::new_target_texture(SHOT as u32, SHOT as u32, TextureFormat::Rgba16Float, None);
            img.texture_descriptor.usage |= TextureUsages::COPY_SRC;
            let img = images.add(img);
            commands.spawn((
                Camera3d::default(),
                Camera { order: -30 + (i * 6 + k) as isize, ..default() },
                Hdr,
                Msaa::Off,
                RenderTarget::Image(img.clone().into()),
                Projection::Perspective(PerspectiveProjection {
                    fov: std::f32::consts::FRAC_PI_2,
                    near: 0.03,
                    far: 40.0,
                    ..default()
                }),
                eyeless.exposure,
                Tonemapping::None,
                DebandDither::Disabled,
                eyeless.env[i].clone(),
                Transform::from_translation((lo + hi) / 2.0).looking_to(d, up(d)),
            ));
            f.images.push(img);
        }
    }
    f.data = vec![None; f.images.len()];
}

fn run(calm: Res<Calm>, mut f: ResMut<Faces>, mut commands: Commands) {
    if !calm.ready() || f.frames > 90 {
        return;
    }
    f.frames += 1;
    if f.frames != 90 {
        return;
    }
    for (i, img) in f.images.iter().enumerate() {
        commands.spawn(Readback::texture(img.clone())).observe(
            move |e: On<ReadbackComplete>, mut f: ResMut<Faces>, mut commands: Commands| {
                f.data[i] = Some(e.data.clone());
                commands.entity(e.entity).try_despawn();
            },
        );
    }
}

fn save(f: Res<Faces>, folder: Res<Folder>, eyeless: Res<Eyeless>, mut exit: MessageWriter<AppExit>) {
    if f.data.is_empty() || f.data.iter().any(|d| d.is_none()) {
        return;
    }
    let shots: Vec<&Vec<u8>> = f.data.iter().flatten().collect();
    let half = |b: &[u8], i: usize| half::f16::from_le_bytes([b[i], b[i + 1]]).to_f32();
    for (room, name) in ["kitchen", "hall"].into_iter().enumerate() {
        let look = |d: Vec3| -> Vec3 {
            let k = (0..6).max_by(|a, b| AXES[*a].dot(d).total_cmp(&AXES[*b].dot(d))).unwrap_or(0);
            let t = Transform::IDENTITY.looking_to(AXES[k], up(AXES[k]));
            let p = t.rotation.inverse() * d;
            let (x, y) = (p.x / -p.z * 0.5 + 0.5, 0.5 - p.y / -p.z * 0.5);
            let at = |v: f32| ((v * SHOT as f32) as usize).min(SHOT - 1);
            let i = (at(y) * SHOT + at(x)) * 8;
            let b = shots[room * 6 + k];
            Vec3::new(half(b, i), half(b, i + 2), half(b, i + 4))
        };
        let mut out = Vec::with_capacity(FACE * FACE * 36);
        // 1点につき 3×3 か所を平均する。灯りの芯は抑える。強いままだと、
        // まわりからの光をならすときに、まだらになる（灯りの光そのものは、別に置いたライトが出している）
        for face in 0..6 {
            for y in 0..FACE {
                for x in 0..FACE {
                    let mut c = Vec3::ZERO;
                    for s in 0..9 {
                        let sub = Vec2::new((s % 3) as f32 + 0.5, (s / 3) as f32 + 0.5) / 3.0;
                        c += look(cube_dirs(face, (Vec2::new(x as f32, y as f32) + sub) / FACE as f32));
                    }
                    let c = (c / 9.0 / eyeless.exposure.exposure()).clamp(Vec3::ZERO, Vec3::splat(1_200.0));
                    for v in c.to_array() {
                        out.extend(half::f16::from_f32(v).to_le_bytes());
                    }
                }
            }
        }
        let dir = folder.0.join("env");
        let _ = std::fs::create_dir_all(&dir);
        match std::fs::write(dir.join(format!("{name}.bin")), &out) {
            Ok(()) => println!("映り込み {name} {}KB", out.len() / 1024),
            Err(e) => error!("映り込みを書けません：{e}"),
        }
    }
    exit.write(AppExit::Success);
}
