//! 看板と札の字。字をUIで1枚の絵に描き、店の中の面に貼る。

use bevy::{camera::RenderTarget, prelude::*, render::render_resource::TextureFormat};

const W: f32 = 2048.0;
const H: f32 = 1024.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sign {
    /// 席の番号
    Seat(u8),
    /// レーンの行き先（0 = ボックス席、1 = カウンター席）
    Goal(usize),
    Main,
    Staff,
    ToHall,
    Exit,
    Tablet,
    Range,
    Rice,
}

impl Sign {
    /// 絵の中の場所（ピクセル）
    fn area(self) -> Rect {
        let r = |x: f32, y: f32, w: f32, h: f32| Rect::new(x, y, x + w, y + h);
        match self {
            Sign::Seat(n) => {
                let i = n as usize - 1;
                r((i % 16) as f32 * 128.0, (i / 16) as f32 * 128.0, 128.0, 128.0)
            }
            Sign::Goal(k) => r(k as f32 * 512.0, 256.0, 512.0, 128.0),
            Sign::Staff => r(1024.0, 256.0, 512.0, 128.0),
            Sign::ToHall => r(1536.0, 256.0, 512.0, 128.0),
            Sign::Main => r(0.0, 384.0, 1024.0, 256.0),
            Sign::Exit => r(1024.0, 384.0, 384.0, 128.0),
            Sign::Range => r(1024.0, 512.0, 512.0, 128.0),
            Sign::Rice => r(1536.0, 512.0, 512.0, 128.0),
            Sign::Tablet => r(0.0, 640.0, 512.0, 352.0),
        }
    }
    pub fn uv(self) -> Rect {
        // となりの字がにじまないよう、少し内側を使う
        let a = self.area().inflate(-3.0);
        let s = Vec2::new(W, H);
        Rect { min: a.min / s, max: a.max / s }
    }
    /// 字、地の色、字の色、大きさ
    fn text(self) -> (String, Color, Color, f32) {
        let navy = Color::srgb(0.07, 0.14, 0.36);
        let white = Color::WHITE;
        let red = Color::srgb(0.78, 0.06, 0.08);
        let wood = Color::srgb(0.87, 0.82, 0.74);
        let s = |t: &str| t.to_string();
        match self {
            Sign::Seat(n) if n <= sim_core::COUNTER => (n.to_string(), navy, white, 84.0),
            Sign::Seat(n) => (n.to_string(), wood, Color::srgb(0.05, 0.30, 0.68), 84.0),
            Sign::Goal(0) => (s("ボックス 11〜16"), white, navy, 58.0),
            Sign::Goal(_) => (s("カウンター 1〜10"), white, navy, 58.0),
            Sign::Main => (s("客席直送 4レーン\n席の番号をよく確かめて"), white, red, 84.0),
            Sign::Staff => (s("関係者以外\n立入禁止"), white, red, 46.0),
            Sign::ToHall => (s("客席"), navy, white, 72.0),
            Sign::Exit => (s("非常口"), Color::srgb(0.02, 0.50, 0.27), white, 78.0),
            Sign::Tablet => (s("ご注文は\nこちらから"), Color::srgb(0.10, 0.34, 0.62), white, 76.0),
            Sign::Range => (s("11〜16"), wood, red, 84.0),
            Sign::Rice => (s("シャリ　投入口"), white, navy, 56.0),
        }
    }
}

#[derive(Resource)]
pub struct Signs {
    pub image: Handle<Image>,
}
#[derive(Component)]
struct SignCamera;

pub struct SignPlugin;
impl Plugin for SignPlugin {
    fn build(&self, app: &mut App) {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        let image = images.add(Image::new_target_texture(W as u32, H as u32, TextureFormat::Bgra8UnormSrgb, None));
        app.insert_resource(Signs { image }).add_systems(Startup, setup).add_systems(Update, rest);
    }
}

/// 日本語の書体。既定の書体には日本語がなく、四角になる
#[derive(Resource, Clone)]
pub struct Fonts {
    pub bold: Handle<Font>,
    pub medium: Handle<Font>,
}
impl FromWorld for Fonts {
    fn from_world(w: &mut World) -> Self {
        let a = w.resource::<AssetServer>();
        Self { bold: a.load("fonts/ZenKakuGothicNew-Bold.ttf"), medium: a.load("fonts/ZenKakuGothicNew-Medium.ttf") }
    }
}
pub fn text(s: impl Into<String>, font: &Handle<Font>, size: f32, color: Color) -> impl Bundle {
    (Text::new(s), TextFont { font: font.clone().into(), font_size: FontSize::Px(size), ..default() }, TextColor(color))
}

fn setup(mut commands: Commands, signs: Res<Signs>, fonts: Res<Fonts>) {
    let cam = commands
        .spawn((Camera2d, Camera { order: -10, ..default() }, RenderTarget::Image(signs.image.clone().into()), SignCamera))
        .id();
    let all = (1..=32).map(Sign::Seat).chain([
        Sign::Goal(0),
        Sign::Goal(1),
        Sign::Main,
        Sign::Staff,
        Sign::ToHall,
        Sign::Exit,
        Sign::Tablet,
        Sign::Range,
        Sign::Rice,
    ]);
    let root = Node { width: percent(100), height: percent(100), ..default() };
    commands.spawn((root, UiTargetCamera(cam))).with_children(|p| {
        for sign in all {
            let (a, (s, back, front, size)) = (sign.area(), sign.text());
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: px(a.min.x),
                    top: px(a.min.y),
                    width: px(a.width()),
                    height: px(a.height()),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(back),
            ))
            .with_children(|p| {
                for (i, line) in s.lines().enumerate() {
                    // 看板の2行目は、小さく添える
                    let size = if i > 0 && sign == Sign::Main { size * 0.55 } else { size };
                    p.spawn(text(line, &fonts.bold, size, front));
                }
            });
        }
    });
}

/// 字は変わらないので、描き終わったらカメラを止める。シェーダーの準備が済むまでは、描いても真っ黒なので待つ
fn rest(
    mut cams: Query<&mut Camera, With<SignCamera>>,
    calm: Res<crate::warm::Calm>,
    fonts: Res<Fonts>,
    server: Res<AssetServer>,
    mut n: Local<u32>,
) {
    if !server.is_loaded(&fonts.bold) || !calm.ready() || *n > 30 {
        return;
    }
    *n += 1;
    if *n > 30 {
        for mut c in &mut cams {
            c.is_active = false;
        }
    }
}
