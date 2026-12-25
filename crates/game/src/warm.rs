//! 描く準備（シェーダーの組み立て）が終わったかを見張る（gamebase 2.4）。

use bevy::{
    prelude::*,
    render::{Render, RenderApp, render_resource::PipelineCache},
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::Relaxed},
};

#[derive(Resource, Clone, Default)]
struct Left(Arc<AtomicUsize>);

/// 何コマ続けて、待ちが 0 だったか
#[derive(Resource, Default)]
pub struct Calm(u32);
impl Calm {
    pub fn ready(&self) -> bool {
        self.0 > 12
    }
}

pub struct WarmPlugin;
impl Plugin for WarmPlugin {
    fn build(&self, app: &mut App) {
        let left = Left::default();
        app.insert_resource(left.clone()).init_resource::<Calm>().add_systems(Update, |l: Res<Left>, mut c: ResMut<Calm>| {
            c.0 = if l.0.load(Relaxed) == 0 { c.0 + 1 } else { 0 };
        });
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.insert_resource(left)
                .add_systems(Render, |c: Res<PipelineCache>, l: Res<Left>| l.0.store(c.waiting_pipelines().count(), Relaxed));
        }
    }
}
