//! 寿司ゲーム（仮名 sushisim）。回転寿司の裏の厨房を回す。

mod bake;
mod bot;
mod hall;
mod kitchen;
mod layout;
mod look;
mod player;
mod shape;
mod shots;
mod show;
mod signs;
mod sim;
mod ui;
mod warm;

use bevy::{
    prelude::*,
    window::{PresentMode, WindowResolution},
};
use std::path::PathBuf;

/// 1コマの中の順番。プラグインどうしは、この名前だけを約束にする
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum Step {
    /// 操作を、命令に変える
    Input,
    /// 世界の変化を、見た目に写す
    Show,
}

#[derive(Resource, Clone, Default)]
pub struct Args {
    /// 決まった視点を撮影する。視点の名前で絞れる
    shots: Option<Option<String>>,
    /// 映り込みの絵を撮る
    bake: bool,
    /// 処理時間を測る
    bench: Option<Option<String>>,
    /// 自動で、この皿の数を出すまで遊ぶ
    bot: Option<u32>,
    record: Option<String>,
    replay: Option<String>,
    /// 時間の進む速さ
    speed: f32,
    seed: Option<u32>,
}
impl Args {
    fn parse() -> Self {
        let v: Vec<String> = std::env::args().skip(1).collect();
        let mut a = Self { speed: 1.0, ..default() };
        for (i, s) in v.iter().enumerate() {
            let value = v.get(i + 1).filter(|s| !s.starts_with("--")).cloned();
            let number = value.as_ref().and_then(|s| s.parse().ok());
            match s.as_str() {
                "--shots" => a.shots = Some(value),
                "--bake" => a.bake = true,
                "--bench" => a.bench = Some(value),
                "--bot" => a.bot = Some(number.unwrap_or(1)),
                "--record" => a.record = value,
                "--replay" => a.replay = value,
                "--seed" => a.seed = number,
                "--speed" => a.speed = value.and_then(|s| s.parse().ok()).filter(|s| *s > 0.0).unwrap_or(1.0),
                s if s.starts_with("--") => eprintln!("知らない指定です：{s}"),
                _ => {}
            }
        }
        a
    }
    /// カメラを直接動かす起動か
    pub fn staged(&self) -> bool {
        self.shots.is_some() || self.bench.is_some() || self.bake
    }
    /// 人が遊ばない起動か
    pub fn auto(&self) -> bool {
        self.staged() || self.bot.is_some() || self.replay.is_some()
    }
}

/// 素材のフォルダ
#[derive(Resource)]
pub struct Folder(pub PathBuf);
/// 素材のフォルダを探す。配ったときは exe の隣、開発中は作業フォルダの中にある
fn assets() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let here = std::env::current_dir().ok()?;
    exe.ancestors().skip(1).chain(here.ancestors()).map(|p| p.join("assets")).find(|p| p.join("feel.ron").exists())
}

fn main() {
    let args = Args::parse();
    let Some(assets) = assets() else {
        eprintln!("assets フォルダが見つかりません。exe だけでは動きません");
        std::process::exit(1);
    };
    let auto = args.auto();
    let mut game = if args.staged() { sim::Game::staged() } else { sim::Game::new(args.seed.unwrap_or(1)) };
    // 自動の確かめでは、いつも同じ並びから始める
    let case = (!auto).then(|| sim::CaseFile(assets.with_file_name("saves").join("case.ron")));
    if let Some(file) = &case {
        game.recall(0, file);
    }
    let size = if auto { WindowResolution::new(2560, 1440).with_scale_factor_override(1.0) } else { WindowResolution::new(1600, 900) };
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins.set(AssetPlugin { file_path: assets.to_string_lossy().into_owned(), ..default() }).set(WindowPlugin {
            primary_window: Some(Window {
                title: "寿司ゲーム（仮）".into(),
                resolution: size,
                present_mode: if auto { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync },
                ..default()
            }),
            ..default()
        }),
    );
    if auto {
        // 標準では、窓が裏に回ると1秒60回に抑えられ、計測がいつも 16.7ms になってしまう
        app.insert_resource(bevy::winit::WinitSettings::continuous());
    }
    if let Some(file) = case {
        app.insert_resource(file);
    }
    app.insert_resource(player::Feel::load(&assets)).insert_resource(Folder(assets))
        .insert_resource(game)
        .insert_resource(sim::Me(0))
        .insert_resource(ClearColor(Color::BLACK))
        .insert_resource(GlobalAmbientLight::NONE)
        .init_resource::<signs::Fonts>()
        .configure_sets(Update, (Step::Input, Step::Show).chain())
        .add_plugins((
            signs::SignPlugin,
            look::LookPlugin,
            sim::SimPlugin,
            player::PlayerPlugin,
            show::ShowPlugin,
            ui::UiPlugin,
            warm::WarmPlugin,
        ))
        .add_systems(Startup, (kitchen::spawn, hall::spawn));
    if let Some(only) = &args.shots {
        app.add_plugins(shots::ShotsPlugin(only.clone()));
    }
    if args.bake {
        app.add_plugins(bake::BakePlugin);
    }
    if let Some(only) = &args.bench {
        app.add_plugins(shots::BenchPlugin(only.clone()));
    }
    if args.bot.is_some() {
        app.add_plugins(bot::BotPlugin);
    }
    if args.replay.is_some() {
        app.add_plugins(bot::ReplayPlugin);
    }
    app.insert_resource(args);
    if app.run().is_error() {
        std::process::exit(1);
    }
}
