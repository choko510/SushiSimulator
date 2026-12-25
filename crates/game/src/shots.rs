//! 決まった視点の撮影（`--shots`）と計測（`--bench`）。前と見比べるため、視点は変えない。

use crate::layout::{DOOR_X, HALL_DX, LANE_MID};
use crate::player::{Eye, Moving, Peek};
use crate::sim::Game;
use crate::ui::Hud;
use crate::warm::Calm;
use bevy::{
    prelude::*,
    render::{
        renderer::RenderAdapterInfo,
        view::screenshot::{Screenshot, save_to_disk},
    },
    window::PrimaryWindow,
};
use sim_core::Neta;
use std::fmt::Write;

#[derive(Clone, Copy)]
pub struct View {
    pub name: &'static str,
    eye: Vec3,
    look: Vec3,
}

pub fn views() -> Vec<View> {
    let v = |name, e: [f32; 3], l: [f32; 3]| View { name, eye: e.into(), look: l.into() };
    vec![
        // 目標の写真（docs/ref/kitchen.webp）と同じ構図
        v("kitchen", [-0.75, 1.78, 2.95], [0.10, 1.12, 0.0]),
        // 立って働くときの目線
        v("work", [-0.40, 1.62, 1.55], [-0.40, 0.92, 0.52]),
        v("robot", [-1.45, 1.55, 1.55], [-1.75, 1.05, 0.40]),
        v("case", [-0.65, 1.66, 1.12], [-0.65, 1.25, 0.24]),
        // 皿と寿司の接写
        v("sushi", [-0.22, 1.14, 1.26], [-0.26, 0.87, 0.93]),
        v("lanes", [LANE_MID, 1.56, 1.35], [LANE_MID - 0.12, 1.36, 0.0]),
        v("kitchen_back", [2.6, 1.70, 0.95], [-1.6, 0.95, 2.4]),
        // 作業場から見た、客席への扉と通路
        v("exit", [0.55, 1.56, 1.95], [DOOR_X - 0.10, 1.05, 0.0]),
        // 作業台を背にして見た、ゴミ箱。選んでいる印も写す
        v("bin", [-0.95, 1.56, 1.25], [-0.36, 0.42, 2.16]),
        // 客席。hall1〜4.jpg に近い構図
        v("hall", [HALL_DX - 1.55, 1.62, -10.9], [HALL_DX + 0.75, 0.92, -5.6]),
        v("booth", [HALL_DX - 0.72, 1.45, -4.05], [HALL_DX + 1.30, 0.72, -3.15]),
        v("counter", [HALL_DX + 4.55, 2.05, -9.9], [HALL_DX + 2.30, 0.80, -4.6]),
        v("hall_door", [HALL_DX + 4.2, 1.56, -5.0], [DOOR_X - 0.15, 1.20, -1.06]),
        // 客席から、レーンの口をのぞき込む。厨房が見えてはいけない
        v("peek", [LANE_MID, 1.24, -1.75], [LANE_MID, 1.23, 0.0]),
        // 遊ぶときの字も入れる
        // 作業場で顔を上げ、タブレットとレーンを見たところ
        v("order", [-0.20, 1.56, 1.35], [0.45, 1.42, 0.30]),
        v("hud", [-0.75, 1.56, 1.55], [-0.85, 1.05, 0.30]),
        // バットを少し動かしたあと、えびの新しい場所を選んでいる途中
        v("move", [-0.55, 1.56, 1.35], [-0.42, 1.26, 0.25]),
        // 全部のネタを1皿ずつ。撮影のためだけに並べる
        v("menu", [-0.36, 1.27, 1.30], [-0.36, 0.86, 0.83]),
        v("menu_l", [-0.72, 1.09, 1.13], [-0.72, 0.86, 0.85]),
        v("menu_r", [0.0, 1.09, 1.13], [0.0, 0.86, 0.85]),
        // 置き場が全部埋まったところ。世界を変えるので、最後に撮る
        v("plates", [-0.36, 1.85, 1.95], [-0.36, 0.90, 0.55]),
    ]
}

#[derive(Resource)]
struct Tour {
    views: Vec<View>,
    i: usize,
    frames: u32,
    since: f32,
    taken: bool,
}
impl Tour {
    fn new(only: &Option<String>) -> Self {
        let views = views().into_iter().filter(|v| only.as_ref().is_none_or(|o| o.split(',').any(|n| n == v.name)));
        Self { views: views.collect(), i: 0, frames: 0, since: 0.0, taken: false }
    }
}

pub struct ShotsPlugin(pub Option<String>);
impl Plugin for ShotsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Tour::new(&self.0)).add_systems(Update, shoot.in_set(crate::Step::Input));
    }
}

fn shoot(
    mut s: ResMut<Tour>,
    calm: Res<Calm>,
    time: Res<Time<Real>>,
    mut peek: ResMut<Peek>,
    mut moving: ResMut<Moving>,
    mut g: ResMut<Game>,
    mut cam: Query<&mut Transform, With<Eye>>,
    mut hud: Query<&mut Visibility, With<Hud>>,
    busy: Query<(), With<Screenshot>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(v) = s.views.get(s.i).copied() else {
        if busy.is_empty() {
            exit.write(AppExit::Success);
        }
        return;
    };
    for mut t in &mut cam {
        *t = Transform::from_translation(v.eye).looking_at(v.look, Vec3::Y);
    }
    for mut h in &mut hud {
        *h = if matches!(v.name, "hud" | "bin" | "order" | "move") { Visibility::Inherited } else { Visibility::Hidden };
    }
    peek.0 = v.name == "peek";
    moving.0 = (v.name == "move").then_some(Neta::Ebi);
    if !calm.ready() {
        s.frames = 0;
        s.since = time.elapsed_secs();
        return;
    }
    if s.frames == 0 && v.name == "move" {
        g.shift(Neta::Maguro, 15);
        g.shift(Neta::Ika, 10);
    }
    if s.frames == 0 && v.name.starts_with("menu") {
        g.lineup();
    }
    if s.frames == 0 && v.name == "plates" {
        g.fill_spots();
    }
    s.frames += 1;
    // 何コマも重ねてならす処理と、字の絵が落ち着くまで待つ
    let wait = if s.i == 0 { 2.0 } else { 0.7 };
    if s.frames < 60 || time.elapsed_secs() - s.since < wait {
        return;
    }
    if !s.taken {
        s.taken = true;
        s.frames = 60;
        let _ = std::fs::create_dir_all("shots/work");
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk(format!("shots/work/{}.png", v.name)));
    } else if s.frames > 66 {
        (s.i, s.frames, s.since, s.taken) = (s.i + 1, 0, time.elapsed_secs(), false);
    }
}

pub struct BenchPlugin(pub Option<String>);
impl Plugin for BenchPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Tour::new(&self.0)).init_resource::<Bench>().add_systems(Update, measure.in_set(crate::Step::Input));
    }
}
#[derive(Resource, Default)]
struct Bench {
    frames: Vec<f32>,
    steps: Vec<f32>,
    rows: String,
}
const SETTLE: f32 = 1.5;
const MEASURE: f32 = 4.0;

/// 平均と、最も遅い1%の平均
fn sum_up(v: &mut [f32]) -> (f32, f32) {
    v.sort_by(|a, b| b.total_cmp(a));
    let n = (v.len() / 100).max(1).min(v.len());
    let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
    (mean(v), mean(&v[..n]))
}

fn measure(
    mut s: ResMut<Tour>,
    mut b: ResMut<Bench>,
    mut g: ResMut<Game>,
    calm: Res<Calm>,
    time: Res<Time<Real>>,
    gpu: Res<RenderAdapterInfo>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cam: Query<&mut Transform, With<Eye>>,
    mut exit: MessageWriter<AppExit>,
) {
    // 動いている厨房を測る
    g.frozen = false;
    let Some(v) = s.views.get(s.i).copied() else {
        let size = windows.iter().next().map_or(UVec2::ZERO, |w| w.resolution.physical_size());
        let text = format!(
            "# 計測\n\n- GPU: {}\n- 大きさ: {}×{}（フレーム生成なし、垂直同期なし、拡大なし）\n\n| 視点 | 平均 ms | 遅い1% ms | fps | 決まりの計算 ms |\n|---|---|---|---|---|\n{}",
            gpu.name, size.x, size.y, b.rows
        );
        let _ = std::fs::create_dir_all("bench");
        let _ = std::fs::rename("bench/latest.md", "bench/before.md");
        if let Err(e) = std::fs::write("bench/latest.md", &text) {
            error!("計測の結果を書けません：{e}");
        }
        println!("{text}");
        exit.write(AppExit::Success);
        return;
    };
    let now = time.elapsed_secs();
    for mut t in &mut cam {
        // 止まっていると見える物が偏るので、ゆっくり見回す
        *t = Transform::from_translation(v.eye).looking_at(v.look, Vec3::Y);
        t.rotate_y((now * 1.3).sin() * 0.12);
    }
    if !calm.ready() {
        s.since = now;
        b.frames.clear();
        b.steps.clear();
        return;
    }
    let settle = if s.i == 0 { SETTLE + 2.0 } else { SETTLE };
    if now - s.since < settle {
        return;
    }
    b.frames.push(time.delta_secs() * 1000.0);
    b.steps.push(g.step_ms);
    if now - s.since > settle + MEASURE {
        let b = &mut *b;
        let ((mean, slow), (step, _)) = (sum_up(&mut b.frames), sum_up(&mut b.steps));
        let _ = writeln!(b.rows, "| {} | {mean:.2} | {slow:.2} | {:.0} | {step:.4} |", v.name, 1000.0 / mean);
        b.frames.clear();
        b.steps.clear();
        (s.i, s.since) = (s.i + 1, now);
    }
}
