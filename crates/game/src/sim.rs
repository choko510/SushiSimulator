//! 決まり（sim_core）と Bevy をつなぐ。命令を積み、60Hz で進め、記録する。

use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use sim_core::{Act, Cmd, Event, HZ, SPOTS, World as Sim, guide};
use std::path::Path;

#[derive(Resource)]
pub struct Game {
    pub world: Sim,
    queue: Vec<Cmd>,
    seq: u16,
    pub log: Vec<Cmd>,
    /// 記録を再生している間は、手の操作を受けない
    pub replay: Option<Replay>,
    /// 撮影のために止めておく
    pub frozen: bool,
    /// 1刻みの計算にかかった時間（ミリ秒）
    pub step_ms: f32,
}

/// 起きたこと。見た目と音が読む
#[derive(Message, Clone, Copy)]
pub struct Happened(pub Event);

/// このPCで遊んでいる人の番号
#[derive(Resource, Clone, Copy)]
pub struct Me(pub u8);

impl Game {
    pub fn new(seed: u32) -> Self {
        Self { world: Sim::new(seed), queue: vec![], seq: 0, log: vec![], replay: None, frozen: false, step_ms: 0.0 }
    }
    /// 見た目の側は、世界を直接書き換えず、命令を積むだけ
    pub fn push(&mut self, player: u8, act: Act) {
        if self.replay.is_none() {
            self.queue.push(Cmd { tick: self.world.tick, player, seq: self.seq, act });
            self.seq = self.seq.wrapping_add(1);
        }
    }
    /// まだ世界に届いていない命令があるか
    pub fn waiting(&self) -> bool {
        !self.queue.is_empty()
    }
    pub fn play(&mut self, r: Replay) {
        self.world = Sim::new(r.seed);
        self.queue = r.cmds.clone();
        self.replay = Some(r);
    }
    /// 撮影と計測で使う、仕事の途中の厨房。いつも同じになる
    pub fn staged() -> Self {
        let mut g = Self::new(4);
        for t in 0..HZ * 52 {
            let who = (t / 14 % 2 + 1) as u8;
            let next = (t % 14 == 0).then(|| guide::next(&g.world, who)).flatten();
            let act = next.and_then(|s| if s.fill { s.what.fill() } else { s.what.act(&g.world) });
            g.world.step(&mut act.map(|act| Cmd { tick: t, player: who, seq: 0, act }).into_iter().collect());
        }
        g.frozen = true;
        g
    }
    /// 撮影用に、空いている置き場を全部、皿で埋める
    pub fn fill_spots(&mut self) {
        for spot in (0..SPOTS as u8).filter(|i| self.world.spots[*i as usize].is_none()).collect::<Vec<_>>() {
            for act in [Act::Plate, Act::Spot { spot }] {
                let tick = self.world.tick;
                self.world.step(&mut vec![Cmd { tick, player: 3, seq: 0, act }]);
            }
        }
    }
}

pub struct SimPlugin;
impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(HZ as f64)).add_message::<Happened>().add_systems(FixedUpdate, step);
    }
}

pub fn step(mut g: ResMut<Game>, mut out: MessageWriter<Happened>) {
    let g = &mut *g;
    if g.frozen || g.replay.as_ref().is_some_and(|r| g.world.tick >= r.ticks) {
        return;
    }
    let t = std::time::Instant::now();
    if g.replay.is_none() {
        // 遅れて積まれた命令も、行った刻みで記録する
        for c in &mut g.queue {
            c.tick = g.world.tick;
        }
        g.log.extend(&g.queue);
        g.seq = 0;
    }
    out.write_batch(g.world.step(&mut g.queue).into_iter().map(Happened));
    g.step_ms = t.elapsed().as_secs_f32() * 1000.0;
}

/// 命令の記録。最後の照合値つきなので、そのまま確かめに使える
#[derive(Serialize, Deserialize, Clone)]
pub struct Replay {
    pub seed: u32,
    /// 始まりの世界の照合値。決まりが変わった版の記録に気づくため
    pub start: u64,
    pub ticks: u32,
    pub end: u64,
    pub cmds: Vec<Cmd>,
}
impl Replay {
    pub fn of(g: &Game) -> Self {
        let w = &g.world;
        Self { seed: w.seed, start: Sim::new(w.seed).checksum(), ticks: w.tick, end: w.checksum(), cmds: g.log.clone() }
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::new().depth_limit(2)).map_err(|e| e.to_string())?;
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, text).map_err(|e| format!("記録を書けません：{e}"))
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("記録を読めません：{e}"))?;
        let r: Self = ron::from_str(&text).map_err(|e| format!("記録が壊れています：{e}"))?;
        if r.start != Sim::new(r.seed).checksum() {
            return Err("この記録は、決まりの違う版のものです".into());
        }
        Ok(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 記録を再生すると同じ世界になる() {
        let run = |g: Game| {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins).add_message::<Happened>().insert_resource(g).add_systems(FixedUpdate, step);
            app
        };
        let mut app = run(Game::new(9));
        for t in 0..4000 {
            let mut g = app.world_mut().resource_mut::<Game>();
            if t % 11 == 0
                && let Some(s) = guide::next(&g.world, 0)
                && let Some(act) = if s.fill { s.what.fill() } else { s.what.act(&g.world) }
            {
                g.push(0, act);
            }
            app.world_mut().run_schedule(FixedUpdate);
        }
        let g = app.world().resource::<Game>();
        assert!(g.world.served > 3);
        let r: Replay = ron::from_str(&ron::to_string(&Replay::of(g)).unwrap()).unwrap();
        let mut g = Game::new(0);
        g.play(r.clone());
        let mut app = run(g);
        for _ in 0..4100 {
            app.world_mut().run_schedule(FixedUpdate);
        }
        assert_eq!(app.world().resource::<Game>().world.checksum(), r.end);
    }
}
