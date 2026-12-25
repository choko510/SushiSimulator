//! 画面の字と、厨房のモニター。

use crate::layout::{HEAD, MONITOR_HALF, ROW, monitor};
use crate::kitchen::Inside;
use crate::player::{Aim, Eye, Fade, Moving, Thing};
use crate::shape::{Geo, WHITE};
use crate::signs::{Fonts, text};
use crate::sim::{Game, Happened, Me};
use bevy::{camera::RenderTarget, prelude::*, render::render_resource::TextureFormat};
use sim_core::{Event, HOPPER, Hand, Neta, ORDERS, PATIENCE, World as Sim, guide::{self, What}};

const SCREEN: UVec2 = UVec2::new(768, 512);

#[derive(Component, Clone, Copy, PartialEq)]
enum Label {
    /// 左上：売上と皿
    Score,
    /// 下：手に持っている物
    Hand,
    /// 上：次にすること
    Next,
    /// 選んでいる物のそば
    Prompt,
    /// 断られた理由、届いた知らせ
    Toast,
    /// モニターの行：席、品、皿の数
    Seat(usize),
    Name(usize),
    Plates(usize),
}
#[derive(Component)]
struct PromptBox;
#[derive(Component)]
struct Curtain;
#[derive(Component)]
struct RowBox(usize);
#[derive(Component)]
struct TimeBar(usize);
/// 遊ぶための字の全体。撮影では隠す
#[derive(Component)]
pub struct Hud;

#[derive(Resource, Default)]
struct Toast {
    text: String,
    left: f32,
}

pub struct UiPlugin;
impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Toast>()
            .add_systems(Startup, (screen, hud))
            .add_systems(Update, (toast, labels, rows, prompt, curtain).chain().in_set(crate::Step::Show));
    }
}

const INK: Color = Color::srgb(0.10, 0.12, 0.18);

/// モニターの中身を絵に描き、厨房の画面に貼る
fn screen(
    mut commands: Commands,
    fonts: Res<Fonts>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let image = images.add(Image::new_target_texture(SCREEN.x, SCREEN.y, TextureFormat::Bgra8UnormSrgb, None));
    let cam = commands.spawn((Camera2d, Camera { order: -9, ..default() }, RenderTarget::Image(image.clone().into()))).id();
    let col = Node { width: percent(100), height: percent(100), flex_direction: FlexDirection::Column, ..default() };
    commands.spawn((col, BackgroundColor(Color::srgb(0.93, 0.95, 0.97)), UiTargetCamera(cam))).with_children(|p| {
        let head = Node {
            height: percent(HEAD * 100.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        };
        p.spawn((head, BackgroundColor(Color::srgb(0.10, 0.22, 0.42)))).with_child(text("注文一覧", &fonts.bold, 52.0, Color::WHITE));
        for i in 0..ORDERS {
            let row = Node {
                height: percent(ROW * 100.0),
                align_items: AlignItems::Center,
                padding: UiRect::horizontal(px(26)),
                border: UiRect::bottom(px(3)),
                column_gap: px(22),
                ..default()
            };
            p.spawn((row, BackgroundColor(Color::NONE), BorderColor::all(Color::srgb(0.72, 0.77, 0.83)), RowBox(i))).with_children(|p| {
                let cell = |w: f32| Node { width: px(w), ..default() };
                p.spawn(cell(140.0)).with_child((text("", &fonts.bold, 50.0, INK), Label::Seat(i)));
                p.spawn(cell(250.0)).with_child((text("", &fonts.bold, 50.0, INK), Label::Name(i)));
                p.spawn(cell(110.0)).with_child((text("", &fonts.bold, 50.0, INK), Label::Plates(i)));
                let bar = Node { width: px(130), height: px(18), border_radius: BorderRadius::all(px(9)), overflow: Overflow::clip(), ..default() };
                p.spawn((bar, BackgroundColor(Color::srgb(0.80, 0.84, 0.88)))).with_child((
                    Node { width: percent(0), height: percent(100), ..default() },
                    BackgroundColor(Color::srgb(0.2, 0.6, 0.3)),
                    TimeBar(i),
                ));
            });
        }
    });
    let mut g = Geo::default();
    let h = MONITOR_HALF;
    let p = |x: f32, y: f32| Vec3::new(x * h.x, y * h.y, 0.0005);
    g.quad([p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)], WHITE);
    commands.spawn((Inside(crate::layout::Room::Kitchen), Transform::default(), Visibility::default())).with_child((
        Mesh3d(meshes.add(g.mesh())),
        MeshMaterial3d(mats.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: LinearRgba::rgb(260.0, 260.0, 260.0),
            emissive_exposure_weight: 1.0,
            emissive_texture: Some(image),
            perceptual_roughness: 0.25,
            ..default()
        })),
        monitor(),
    ));
}

fn hud(mut commands: Commands, fonts: Res<Fonts>, eye: Query<Entity, With<Eye>>) {
    let Some(cam) = eye.iter().next() else { return };
    let glass = Color::srgba(0.04, 0.05, 0.07, 0.72);
    let full = Node { width: percent(100), height: percent(100), position_type: PositionType::Absolute, ..default() };
    commands.spawn((full.clone(), Curtain, BackgroundColor(Color::NONE), UiTargetCamera(cam), GlobalZIndex(10)));
    commands.spawn((full, Hud, UiTargetCamera(cam))).with_children(|p| {
        let chip = |n: Node| (Node { padding: UiRect::axes(px(18), px(9)), border_radius: BorderRadius::all(px(8)), ..n }, BackgroundColor(glass));
        let at = Node { position_type: PositionType::Absolute, ..default() };
        p.spawn(chip(Node { left: px(24), top: px(24), ..at.clone() })).with_child((text("", &fonts.bold, 24.0, Color::WHITE), Label::Score));
        let wide = Node { left: px(0), right: px(0), justify_content: JustifyContent::Center, ..at.clone() };
        p.spawn(Node { top: px(24), ..wide.clone() })
            .with_children(|p| {
                p.spawn(chip(default())).with_child((text("", &fonts.bold, 24.0, Color::srgb(1.0, 0.90, 0.62)), Label::Next));
            });
        p.spawn(Node { bottom: px(110), ..wide.clone() }).with_child((text("", &fonts.bold, 30.0, Color::srgb(1.0, 0.86, 0.45)), Label::Toast));
        p.spawn(Node { bottom: px(24), ..wide })
            .with_children(|p| {
                p.spawn(chip(default())).with_child((text("", &fonts.bold, 24.0, Color::WHITE), Label::Hand));
            });
        p.spawn(chip(Node { right: px(24), bottom: px(24), ..at.clone() })).with_child(text(
            "WASD 歩く　左クリック 使う　右クリック 補充　F ネタの場所　Esc マウスを放す",
            &fonts.medium,
            17.0,
            Color::srgb(0.82, 0.84, 0.88),
        ));
        p.spawn((chip(at), PromptBox)).with_child((text("", &fonts.bold, 22.0, Color::WHITE), Label::Prompt));
    });
}

fn toast(mut t: ResMut<Toast>, time: Res<Time>, me: Res<Me>, mut news: MessageReader<Happened>) {
    t.left -= time.delta_secs();
    for n in news.read() {
        let s = match n.0 {
            Event::Refused { player, why, .. } if player == me.0 => why.text().to_string(),
            Event::Served { seat, pay } => format!("{seat}番に届きました　+{pay}円"),
            Event::Wrong { seat } => format!("{seat}番に、注文と違う皿が届きました"),
            Event::Left { seat } => format!("{seat}番のお客さんが、待ちきれずに帰りました"),
            _ => continue,
        };
        *t = Toast { text: s, left: 2.4 };
    }
    if t.left <= 0.0 {
        t.text.clear();
    }
}

fn hand_text(h: Hand) -> String {
    match h {
        Hand::Empty => "手ぶら".into(),
        Hand::Shari(n) => format!("シャリ {n}"),
        Hand::Neta(k, n) => format!("{} {n}枚", k.name()),
        Hand::Dish(d) => match (d.ready(), d.is_empty()) {
            (Some(n), _) => format!("{}の皿", n.name()),
            (_, true) => "空の皿".into(),
            _ => "作りかけの皿".into(),
        },
    }
}

/// 選んでいる物の説明。できることだけを書く
fn describe(thing: Thing, w: &Sim, me: u8, here: crate::layout::Room, moving: Option<Neta>) -> String {
    if let (Some(a), Thing::Use(What::Pan(b))) = (moving, thing) {
        return if a == b { "元の場所".into() } else { format!("{}と入れ替える", b.name()) };
    }
    let what = match thing {
        Thing::Door if here == crate::layout::Room::Kitchen => return "客席へ出る".into(),
        Thing::Door => return "厨房へ戻る".into(),
        Thing::Place(_) => return "ここに置く".into(),
        Thing::Use(w) => w,
    };
    let hand = w.hands[me as usize];
    let can = |a: Option<sim_core::Act>| a.is_some_and(|a| w.can(me, a).is_ok());
    let main = match what {
        What::Stack if matches!(hand, Hand::Dish(_)) => "皿を戻す".into(),
        What::Stack => "皿を取る".into(),
        What::Table => "シャリを取る".into(),
        What::Pan(n) => format!("{}を取る", n.name()),
        What::Hopper => "シャリを足す".into(),
        What::Spot(_) => match hand {
            Hand::Dish(_) => "皿を置く".into(),
            Hand::Shari(_) => "シャリを並べる".into(),
            Hand::Neta(n, _) => format!("{}を乗せる", n.name()),
            Hand::Empty => "皿を持つ".into(),
        },
        What::Row(i) => w.orders.get(i as usize).map_or(String::new(), |o| format!("{}番 {}を作る", o.seat, o.neta.name())),
        What::Lane(_) => {
            let o = w.picked[me as usize].and_then(|id| w.orders.iter().find(|o| o.id == id));
            o.map_or("流す".into(), |o| format!("{}番へ流す", o.seat))
        }
        What::Bin => "捨てる".into(),
    };
    let left = match what {
        What::Stack => format!("（のこり {}）", w.stack),
        What::Pan(n) => format!("（のこり {}）", w.pans[n as usize]),
        What::Hopper => format!("（{} / {HOPPER}）", w.hopper),
        _ => String::new(),
    };
    let act = what.act(w);
    let mut s = match act.map(|a| w.can(me, a)) {
        Some(Ok(())) => format!("{main}{left}"),
        Some(Err(_)) if what == What::Bin => "ゴミ箱（捨てる物を持っていません）".into(),
        Some(Err(why)) => format!("{}{left}", why.text()),
        None => format!("今はありません{left}"),
    };
    if what != What::Hopper && can(what.fill()) {
        s += "　右クリック：補充";
    }
    if matches!(what, What::Pan(_)) {
        s += "　F：場所を変える";
    }
    s
}

fn labels(g: Res<Game>, me: Res<Me>, t: Res<Toast>, aim: Res<Aim>, moving: Res<Moving>, eye: Query<&Transform, With<Eye>>, mut q: Query<(&Label, &mut Text)>) {
    let w = &g.world;
    let here = eye.iter().next().map_or(crate::layout::Room::Kitchen, |e| crate::layout::room(e.translation.z));
    for (l, mut text) in &mut q {
        let order = |i: usize| w.orders.get(i);
        let s = match *l {
            Label::Score => format!("売上 {}円　仕入 {}円　{}皿", w.flow.earned, w.flow.spent, w.served),
            Label::Hand => hand_text(w.hands[me.0 as usize]),
            Label::Next if here == crate::layout::Room::Hall => "お客さんの席です。厨房へは、従業員用の扉から戻ります".into(),
            Label::Next if let Some(n) = moving.0 => format!("{}の新しい場所を選ぶ　左クリック：置く　右クリック：やめる", n.name()),
            Label::Next => guide::next(w, me.0).map_or("次の注文を待っています".into(), |s| s.why.to_string()),
            Label::Prompt => aim.0.map_or(String::new(), |t| describe(t.thing, w, me.0, here, moving.0)),
            Label::Toast => t.text.clone(),
            Label::Seat(i) => order(i).map_or(String::new(), |o| format!("{}番", o.seat)),
            Label::Name(i) => order(i).map_or(String::new(), |o| o.neta.name().into()),
            Label::Plates(i) => order(i).map_or(String::new(), |o| format!("{}皿", o.plates)),
        };
        // 同じ字なら書かない。書くと、字の並べ直しが毎コマ走る
        if text.0 != s {
            text.0 = s;
        }
    }
}

/// モニターの行の色と、待ち時間の棒
fn rows(g: Res<Game>, me: Res<Me>, mut boxes: Query<(&RowBox, &mut BackgroundColor), Without<TimeBar>>, mut bars: Query<(&TimeBar, &mut Node, &mut BackgroundColor)>) {
    let w = &g.world;
    for (r, mut c) in &mut boxes {
        let on = w.orders.get(r.0).is_some_and(|o| w.picked[me.0 as usize] == Some(o.id));
        c.set_if_neq(BackgroundColor(if on { Color::srgb(1.0, 0.86, 0.42) } else { Color::NONE }));
    }
    for (b, mut n, mut c) in &mut bars {
        let left = w.orders.get(b.0).map_or(0, |o| 100 - (w.tick.saturating_sub(o.born) * 100 / PATIENCE).min(100));
        // 1% ごとにだけ書き換える
        if n.width != percent(left as f32) {
            n.width = percent(left as f32);
        }
        c.set_if_neq(BackgroundColor(if left < 30 { Color::srgb(0.85, 0.15, 0.12) } else { Color::srgb(0.20, 0.58, 0.32) }));
    }
}

/// 説明の札を、選んでいる物の少し上に出す
fn prompt(aim: Res<Aim>, eye: Query<(&Camera, &Transform), With<Eye>>, mut q: Query<(&mut Node, &mut Visibility, &ComputedNode), With<PromptBox>>) {
    let Some((cam, at)) = eye.iter().next() else { return };
    for (mut n, mut vis, size) in &mut q {
        let spot = aim.0.and_then(|t| {
            let up = if matches!(t.thing, Thing::Door) { 0.62 } else { 0.10 };
            cam.world_to_viewport(&GlobalTransform::from(*at), t.at + Vec3::Y * up).ok()
        });
        vis.set_if_neq(if spot.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        let (Some(p), Some(view)) = (spot, cam.logical_viewport_size()) else { continue };
        let s = size.size() * size.inverse_scale_factor();
        // 上の案内と、下の手の札に重ならない範囲に収める
        let lo = Vec2::new(24.0, 90.0);
        let hi = (view - s - Vec2::new(24.0, 150.0)).max(lo);
        let p = (p - Vec2::new(s.x / 2.0, s.y)).clamp(lo, hi).round();
        if (n.left, n.top) != (px(p.x), px(p.y)) {
            (n.left, n.top) = (px(p.x), px(p.y));
        }
    }
}

fn curtain(fade: Res<Fade>, mut q: Query<&mut BackgroundColor, With<Curtain>>) {
    for mut c in &mut q {
        c.set_if_neq(BackgroundColor(Color::srgba(0.0, 0.0, 0.0, fade.dark())));
    }
}
