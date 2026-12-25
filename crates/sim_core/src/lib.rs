//! 厨房の決まり。注文、在庫、お金。
//!
//! - 世界を変えるのは [`Act`] だけ。画面の側から直接書き換えない
//! - 小数、時計、HashMap を使わない。同じ命令の並びなら、どのPCでも同じ世界になる
//! - 物は「どこから、どこへ、いくつ」でだけ動かす。総量は [`World::audit`] で確かめる

pub mod guide;

use serde::{Deserialize, Serialize};

pub const PLAYERS: usize = 4;
/// 1秒の刻み数
pub const HZ: u32 = 60;
/// 作業台に並べられる皿の数
pub const SPOTS: usize = 30;
/// 発送のレーンの数
pub const LANES: usize = 4;
/// カウンター席は 1〜10、ボックス席は 11〜16
pub const COUNTER: u8 = 10;
pub const SEATS: u8 = 16;
/// 1皿の貫数
pub const KAN: usize = 2;
/// 一度に持てるシャリと切り身の数
pub const HOLD: u8 = 2;
/// ターンテーブルに乗るシャリの数。満杯だとロボットは止まる
pub const TABLE: usize = 10;
/// ホッパーに入るシャリ（貫）
pub const HOPPER: u16 = 80;
/// バット1枚に入る切り身。ネタ1種類につき、バットは1枚
pub const PAN: u16 = 32;
/// ネタケースの、バットを置ける場所の数。3段で、1段に6か所
pub const PLACES: usize = 18;
/// ネタケースの並び。左上から右へ、上の段から下の段へ。空いた場所もある
pub type Case = [Option<Neta>; PLACES];
/// はじめの並び。どの段も、まん中の4か所に置く
pub const CASE: Case = {
    use Neta::*;
    [
        None, Some(Maguro), Some(Hamachi), Some(Aji), Some(Tako), None,
        None, Some(Salmon), Some(Aburi), Some(Ebi), Some(Unagi), None,
        None, Some(Ika), Some(Tamago), Some(Ikura), Some(Negitoro), None,
    ]
};
/// 積んでおける皿
pub const STACK: u16 = 40;
/// 同時に出る注文の数
pub const ORDERS: usize = 4;
/// ロボットが1貫にぎる刻み数。毎時3000貫
pub const PRESS: u32 = HZ * 3600 / 3000;
/// レーンで客席に届くまでの刻み数
pub const TRAVEL: u32 = HZ * 4;
/// 客が待てる刻み数
pub const PATIENCE: u32 = HZ * 100;
/// 次の注文が来るまでの刻み数（この値から、その2倍まで）
const GAP: u32 = HZ * 9;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[repr(u8)]
pub enum Neta {
    Maguro,
    Salmon,
    Ebi,
    Hamachi,
    Ika,
    Tamago,
    Aburi,
    Aji,
    Tako,
    Unagi,
    Ikura,
    Negitoro,
}
impl Neta {
    pub const ALL: [Neta; 12] = {
        use Neta::*;
        [Maguro, Salmon, Ebi, Hamachi, Ika, Tamago, Aburi, Aji, Tako, Unagi, Ikura, Negitoro]
    };
    pub const N: usize = Self::ALL.len();
    pub fn name(self) -> &'static str {
        match self {
            Neta::Maguro => "まぐろ",
            Neta::Salmon => "サーモン",
            Neta::Ebi => "えび",
            Neta::Hamachi => "はまち",
            Neta::Ika => "いか",
            Neta::Tamago => "玉子",
            Neta::Aburi => "炙りサーモン",
            Neta::Aji => "あじ",
            Neta::Tako => "たこ",
            Neta::Unagi => "うなぎ",
            Neta::Ikura => "いくら",
            Neta::Negitoro => "ネギトロ",
        }
    }
    /// 1皿の値段（円）
    pub fn price(self) -> i64 {
        [180, 150, 150, 180, 130, 110, 180, 150, 150, 260, 260, 180][self as usize]
    }
    /// 切り身1枚の仕入れ値（円）
    pub fn cost(self) -> i64 {
        [35, 28, 26, 34, 20, 12, 30, 22, 27, 55, 55, 30][self as usize]
    }
    /// のりで巻く、軍艦か
    pub fn gunkan(self) -> bool {
        matches!(self, Neta::Ikura | Neta::Negitoro)
    }
}
/// シャリ1貫の仕入れ値（円）
pub const RICE_COST: i64 = 4;

/// 1貫。シャリの上のネタは、多くても1枚（型で決まる）
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Kan(pub Option<Neta>);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Dish {
    pub kan: [Option<Kan>; KAN],
}
impl Dish {
    pub fn shari(&self) -> usize {
        self.kan.iter().flatten().count()
    }
    pub fn is_empty(&self) -> bool {
        self.shari() == 0
    }
    /// 同じネタが全部乗った、出せる皿なら、そのネタ
    pub fn ready(&self) -> Option<Neta> {
        let first = self.kan[0]?.0?;
        self.kan.iter().all(|k| *k == Some(Kan(Some(first)))).then_some(first)
    }
}

/// 手に持っているもの。1人1種類
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub enum Hand {
    #[default]
    Empty,
    Shari(u8),
    Neta(Neta, u8),
    Dish(Dish),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Order {
    pub id: u32,
    pub seat: u8,
    pub neta: Neta,
    /// まだ届いていない皿
    pub plates: u8,
    pub born: u32,
}

/// レーンが通る側。偶数の番号はボックス席、奇数はカウンター席の横を通る
pub fn lane_serves(lane: u8, seat: u8) -> bool {
    (lane % 2 == 1) == (seat <= COUNTER)
}

/// レーンの上を客席へ向かう皿
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Ride {
    pub dish: Dish,
    pub order: u32,
    pub seat: u8,
    /// 発送した刻み
    pub from: u32,
}

/// 世界を変える、ただ1つの方法
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Act {
    /// 積んだ皿から1枚取る。空の皿を持っていれば、戻す
    Plate,
    /// ターンテーブルの、この場所のシャリを取る
    Shari { slot: u8 },
    /// バットから切り身を1枚取る
    Neta { neta: Neta },
    /// 作業台の、この場所に使う。手の中身で働きが変わる：
    /// 皿 → 置く、シャリ → 並べる、切り身 → 乗せる、空 → 皿を持ち上げる
    Spot { spot: u8 },
    /// これから流す注文を選ぶ
    Pick { order: u32 },
    /// 持っている皿を、選んだ注文の席へ流す
    Ship { lane: u8 },
    /// 手の中身を捨てる（皿は積んだ所へ戻る）
    Trash,
    /// ホッパーにシャリを足す
    FillRice,
    /// バットに切り身を足す
    FillNeta { neta: Neta },
    /// 洗った皿を足す
    FillPlates,
    /// ネタのバットを、ケースのこの場所へ動かす。そこに別のバットがあれば、入れ替わる
    Move { neta: Neta, place: u8 },
}

/// だれが、いつ、何番目に出した命令か。世界は、届いた順ではなくこの順で進める
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Cmd {
    pub tick: u32,
    pub player: u8,
    pub seq: u16,
    pub act: Act,
}

/// 起きたこと。見た目と音のためのもので、世界には影響しない
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Done { player: u8, act: Act },
    /// できない命令だった
    Refused { player: u8, act: Act, why: Why },
    Ordered { id: u32 },
    /// 客席に届き、注文どおりだった
    Served { seat: u8, pay: i64 },
    /// 注文と違う皿が届いた、または注文がもうない
    Wrong { seat: u8 },
    /// 客が待ちきれず、注文が消えた
    Left { seat: u8 },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    HandsFull,
    Nothing,
    Full,
    NoSpace,
    NotReady,
    NoOrder,
    LaneBusy,
    OtherSide,
}
impl Why {
    pub fn text(self) -> &'static str {
        match self {
            Why::HandsFull => "手がふさがっています",
            Why::Nothing => "ここには何もありません",
            Why::Full => "もういっぱいです",
            Why::NoSpace => "ここには置けません",
            Why::NotReady => "まだ流せる皿ではありません",
            Why::NoOrder => "先にモニターで注文を選びます",
            Why::LaneBusy => "このレーンは動いています",
            Why::OtherSide => "この席は、となりのレーンです",
        }
    }
}

/// 総量を確かめるための、入った数と出た数
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Flow {
    pub rice_in: u64,
    pub rice_out: u64,
    pub neta_in: [u64; Neta::N],
    pub neta_out: [u64; Neta::N],
    pub plates_in: u64,
    pub plates_out: u64,
    pub earned: i64,
    pub spent: i64,
}

/// 結果に関わるものは全部ここ
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct World {
    pub seed: u32,
    pub tick: u32,
    pub hands: [Hand; PLAYERS],
    /// これから流す注文の番号
    pub picked: [Option<u32>; PLAYERS],
    pub hopper: u16,
    /// 次の1貫ができるまでの進み
    pub press: u32,
    pub table: [bool; TABLE],
    /// 切り身の数。場所ではなく、ネタの番号順
    pub pans: [u16; Neta::N],
    pub case: Case,
    pub stack: u16,
    pub spots: [Option<Dish>; SPOTS],
    pub lanes: [Option<Ride>; LANES],
    pub orders: Vec<Order>,
    pub next_id: u32,
    pub next_order: u32,
    pub money: i64,
    pub served: u32,
    pub wrong: u32,
    pub left: u32,
    pub flow: Flow,
}

impl World {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            tick: 0,
            hands: [Hand::Empty; PLAYERS],
            picked: [None; PLAYERS],
            hopper: HOPPER,
            press: 0,
            table: std::array::from_fn(|i| i < 6),
            pans: [PAN; Neta::N],
            case: CASE,
            stack: STACK,
            spots: [None; SPOTS],
            lanes: [None; LANES],
            orders: vec![],
            next_id: 1,
            next_order: HZ,
            money: 0,
            served: 0,
            wrong: 0,
            left: 0,
            flow: Flow {
                rice_in: HOPPER as u64 + 6,
                neta_in: [PAN as u64; Neta::N],
                plates_in: STACK as u64,
                ..Flow::default()
            },
        }
    }

    /// 1刻み進める。今より先の刻みの命令は残し、遅れて届いた命令は今の刻みで行う
    pub fn step(&mut self, queue: &mut Vec<Cmd>) -> Vec<Event> {
        let mut out = vec![];
        queue.sort_by_key(|c| (c.tick, c.player, c.seq));
        let now = queue.partition_point(|c| c.tick <= self.tick);
        for c in queue.drain(..now) {
            if c.player as usize >= PLAYERS {
                continue;
            }
            out.push(match self.act(c.player as usize, c.act) {
                Ok(()) => Event::Done { player: c.player, act: c.act },
                Err(why) => Event::Refused { player: c.player, act: c.act, why },
            });
        }
        self.robot();
        self.ride(&mut out);
        self.guests(&mut out);
        self.tick += 1;
        out
    }

    /// 命令を1つ試す。できないときは、世界を変えずに理由を返す
    fn act(&mut self, p: usize, act: Act) -> Result<(), Why> {
        let hand = self.hands[p];
        match act {
            Act::Plate => match hand {
                Hand::Empty if self.stack == 0 => return Err(Why::Nothing),
                Hand::Empty => {
                    self.stack -= 1;
                    self.hands[p] = Hand::Dish(Dish::default());
                }
                Hand::Dish(d) if d.is_empty() => {
                    self.stack += 1;
                    self.hands[p] = Hand::Empty;
                }
                _ => return Err(Why::HandsFull),
            },
            Act::Shari { slot } => {
                let n = match hand {
                    Hand::Empty => 0,
                    Hand::Shari(n) if n < HOLD => n,
                    _ => return Err(Why::HandsFull),
                };
                let s = self.table.get_mut(slot as usize).ok_or(Why::Nothing)?;
                if !std::mem::take(s) {
                    return Err(Why::Nothing);
                }
                self.hands[p] = Hand::Shari(n + 1);
            }
            Act::Neta { neta } => {
                let n = match hand {
                    Hand::Empty => 0,
                    Hand::Neta(k, n) if k == neta && n < HOLD => n,
                    _ => return Err(Why::HandsFull),
                };
                let pan = &mut self.pans[neta as usize];
                *pan = pan.checked_sub(1).ok_or(Why::Nothing)?;
                self.hands[p] = Hand::Neta(neta, n + 1);
            }
            Act::Spot { spot } => {
                let s = self.spots.get_mut(spot as usize).ok_or(Why::NoSpace)?;
                match (hand, s.as_mut()) {
                    (Hand::Dish(d), None) => {
                        *s = Some(d);
                        self.hands[p] = Hand::Empty;
                    }
                    (Hand::Dish(_), Some(_)) => return Err(Why::NoSpace),
                    (Hand::Empty, Some(d)) => {
                        self.hands[p] = Hand::Dish(*d);
                        *s = None;
                    }
                    (_, None) => return Err(Why::Nothing),
                    (Hand::Shari(n), Some(d)) => {
                        let k = d.kan.iter_mut().find(|k| k.is_none()).ok_or(Why::Full)?;
                        *k = Some(Kan(None));
                        self.hands[p] = if n > 1 { Hand::Shari(n - 1) } else { Hand::Empty };
                    }
                    (Hand::Neta(neta, n), Some(d)) => {
                        if d.is_empty() {
                            return Err(Why::Nothing);
                        }
                        let k = d.kan.iter_mut().flatten().find(|k| k.0.is_none()).ok_or(Why::Full)?;
                        k.0 = Some(neta);
                        self.hands[p] = if n > 1 { Hand::Neta(neta, n - 1) } else { Hand::Empty };
                    }
                }
            }
            Act::Pick { order } => {
                if !self.orders.iter().any(|o| o.id == order) {
                    return Err(Why::NoOrder);
                }
                self.picked[p] = Some(order);
            }
            Act::Ship { lane } => {
                let Hand::Dish(dish) = hand else { return Err(Why::NotReady) };
                if dish.ready().is_none() {
                    return Err(Why::NotReady);
                }
                let o = self.picked[p].and_then(|id| self.orders.iter().find(|o| o.id == id)).ok_or(Why::NoOrder)?;
                let l = self.lanes.get_mut(lane as usize).ok_or(Why::NoSpace)?;
                if !lane_serves(lane, o.seat) {
                    return Err(Why::OtherSide);
                }
                if l.is_some() {
                    return Err(Why::LaneBusy);
                }
                *l = Some(Ride { dish, order: o.id, seat: o.seat, from: self.tick });
                self.hands[p] = Hand::Empty;
            }
            Act::Trash => {
                match hand {
                    Hand::Empty => return Err(Why::Nothing),
                    Hand::Shari(n) => self.flow.rice_out += n as u64,
                    Hand::Neta(k, n) => self.flow.neta_out[k as usize] += n as u64,
                    Hand::Dish(d) => {
                        self.consume(&d);
                        self.stack += 1;
                    }
                }
                self.hands[p] = Hand::Empty;
            }
            Act::FillRice => {
                if self.hopper >= HOPPER {
                    return Err(Why::Full);
                }
                let n = HOPPER - self.hopper;
                self.hopper = HOPPER;
                self.flow.rice_in += n as u64;
                self.pay(-RICE_COST * n as i64);
            }
            Act::FillNeta { neta } => {
                let n = PAN.saturating_sub(self.pans[neta as usize]);
                if n == 0 {
                    return Err(Why::Full);
                }
                self.pans[neta as usize] = PAN;
                self.flow.neta_in[neta as usize] += n as u64;
                self.pay(-neta.cost() * n as i64);
            }
            Act::FillPlates => {
                let n = STACK.saturating_sub(self.stack);
                if n == 0 {
                    return Err(Why::Full);
                }
                self.stack = STACK;
                self.flow.plates_in += n as u64;
            }
            Act::Move { neta, place } => {
                let from = self.place(neta);
                if place as usize >= PLACES || place as usize == from {
                    return Err(Why::NoSpace);
                }
                self.case.swap(from, place as usize);
            }
        }
        Ok(())
    }

    /// この命令が、今できるか。画面の側が、選べる物をしぼるのに使う
    pub fn can(&self, player: u8, act: Act) -> Result<(), Why> {
        self.clone().act(player as usize % PLAYERS, act)
    }

    /// このネタが、ケースの何番目の場所にあるか
    pub fn place(&self, neta: Neta) -> usize {
        self.case.iter().position(|n| *n == Some(neta)).unwrap_or(0)
    }

    /// 前の版の並びに、足りないネタを空いた場所へ足す。はじめの並びと同じ場所が空いていれば、そこに置く
    pub fn complete(mut c: Case) -> Case {
        for i in 0..PLACES {
            if c[i].is_some_and(|n| c[..i].contains(&Some(n))) {
                c[i] = None;
            }
        }
        for n in Neta::ALL {
            if !c.contains(&Some(n)) {
                let home = CASE.iter().position(|x| *x == Some(n)).filter(|p| c[*p].is_none());
                if let Some(p) = home.or_else(|| c.iter().position(|x| x.is_none())) {
                    c[p] = Some(n);
                }
            }
        }
        c
    }

    /// ケースを、この並びにするための命令。どのネタも1つずつある並びでなければ、受けない
    pub fn arrange(&self, want: Case) -> Vec<Act> {
        let mut out = vec![];
        if !whole(&want) {
            return out;
        }
        let mut now = self.case;
        for (i, w) in want.into_iter().enumerate() {
            let Some(neta) = w.filter(|_| now[i] != w) else { continue };
            if let Some(from) = now.iter().position(|n| *n == w) {
                out.push(Act::Move { neta, place: i as u8 });
                now.swap(i, from);
            }
        }
        out
    }

    fn pay(&mut self, yen: i64) {
        self.money += yen;
        if yen > 0 {
            self.flow.earned += yen;
        } else {
            self.flow.spent -= yen;
        }
    }

    /// 皿の上のものが、食べられたか捨てられた
    fn consume(&mut self, d: &Dish) {
        for k in d.kan.iter().flatten() {
            self.flow.rice_out += 1;
            if let Some(n) = k.0 {
                self.flow.neta_out[n as usize] += 1;
            }
        }
    }

    fn robot(&mut self) {
        if self.hopper == 0 {
            return;
        }
        let Some(free) = self.table.iter().position(|s| !s) else { return };
        self.press += 1;
        if self.press >= PRESS {
            self.press = 0;
            self.hopper -= 1;
            self.table[free] = true;
        }
    }

    fn ride(&mut self, out: &mut Vec<Event>) {
        for i in 0..LANES {
            let Some(r) = self.lanes[i].filter(|r| self.tick - r.from >= TRAVEL) else { continue };
            self.lanes[i] = None;
            self.consume(&r.dish);
            self.flow.plates_out += 1;
            let hit = self.orders.iter_mut().find(|o| o.id == r.order && r.dish.ready() == Some(o.neta));
            if let Some(o) = hit {
                o.plates -= 1;
                let pay = o.neta.price();
                self.orders.retain(|o| o.plates > 0);
                self.pay(pay);
                self.served += 1;
                out.push(Event::Served { seat: r.seat, pay });
            } else {
                self.wrong += 1;
                out.push(Event::Wrong { seat: r.seat });
            }
        }
    }

    fn guests(&mut self, out: &mut Vec<Event>) {
        let (tick, lanes) = (self.tick, self.lanes);
        let before = self.orders.len();
        self.orders.retain(|o| {
            // 皿がもう向かっているなら、届くまで待つ
            let coming = lanes.iter().flatten().any(|r| r.order == o.id);
            let stay = coming || tick - o.born < PATIENCE;
            if !stay {
                out.push(Event::Left { seat: o.seat });
            }
            stay
        });
        self.left += (before - self.orders.len()) as u32;
        for p in &mut self.picked {
            if p.is_some_and(|id| !self.orders.iter().any(|o| o.id == id)) {
                *p = None;
            }
        }
        if self.tick < self.next_order || self.orders.len() >= ORDERS {
            return;
        }
        let id = self.next_id;
        let r = |k| hash3(id as i32, k, 0, self.seed);
        // 注文を待っている席とは、別の席にする。同時の注文は席より少ないので、必ず見つかる
        let first = r(10) % SEATS as u32;
        let seat = (0..SEATS as u32).map(|i| ((first + i) % SEATS as u32 + 1) as u8);
        let seat = seat.into_iter().find(|s| !self.orders.iter().any(|o| o.seat == *s)).unwrap_or(1);
        let o = Order {
            id,
            seat,
            neta: Neta::ALL[r(1) as usize % Neta::N],
            plates: [1, 1, 1, 2, 2, 3][r(2) as usize % 6],
            born: self.tick,
        };
        self.next_id += 1;
        self.next_order = self.tick + GAP + r(3) % GAP;
        self.orders.push(o);
        out.push(Event::Ordered { id });
    }

    /// 総量が合っているか。どの命令のあとでも成り立つ
    pub fn audit(&self) -> Result<(), String> {
        let (mut rice, mut plates) = (self.hopper as u64 + self.table.iter().filter(|s| **s).count() as u64, self.stack as u64);
        let mut neta = self.pans.map(u64::from);
        let mut dishes: Vec<Dish> = self.spots.iter().flatten().copied().collect();
        dishes.extend(self.lanes.iter().flatten().map(|r| r.dish));
        for h in self.hands {
            match h {
                Hand::Empty => {}
                Hand::Shari(n) => rice += n as u64,
                Hand::Neta(k, n) => neta[k as usize] += n as u64,
                Hand::Dish(d) => dishes.push(d),
            }
        }
        for d in dishes {
            plates += 1;
            rice += d.shari() as u64;
            for k in d.kan.iter().flatten().filter_map(|k| k.0) {
                neta[k as usize] += 1;
            }
        }
        let f = &self.flow;
        let same = |what: &str, have: u64, want: u64| if have == want { Ok(()) } else { Err(format!("{what}：{have} のはずが {want}")) };
        same("シャリ", rice + f.rice_out, f.rice_in)?;
        same("皿", plates + f.plates_out, f.plates_in)?;
        for n in Neta::ALL {
            same(n.name(), neta[n as usize] + f.neta_out[n as usize], f.neta_in[n as usize])?;
        }
        if !whole(&self.case) {
            return Err(format!("ケースのバットが合わない：{:?}", self.case));
        }
        if self.money != f.earned - f.spent {
            return Err(format!("お金：{} と {}", self.money, f.earned - f.spent));
        }
        Ok(())
    }

    /// 照合値。人どうしの世界がずれていないか、記録と同じになったかを見る
    pub fn checksum(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        // 標準の Hasher は版で変わりうるので、式を自分で持つ
        struct Fnv(u64);
        impl Hasher for Fnv {
            fn finish(&self) -> u64 {
                self.0
            }
            fn write(&mut self, b: &[u8]) {
                for x in b {
                    self.0 = (self.0 ^ *x as u64).wrapping_mul(0x100_0000_01B3);
                }
            }
        }
        let mut h = Fnv(0xcbf2_9ce4_8422_2325);
        // Debug の文字には全部の欄が出る。欄を足したときに、照合から漏れない
        format!("{self:?}").hash(&mut h);
        h.finish()
    }
}

/// どのネタのバットも、ちょうど1枚ずつあるか
fn whole(c: &Case) -> bool {
    Neta::ALL.iter().all(|n| c.iter().filter(|x| **x == Some(*n)).count() == 1)
}

/// 番号と種から作る乱数。呼ぶ順番に左右されず、どのPCでも同じ値になる（gamebase 4.1）
pub fn hash3(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    let mut h = seed ^ 0x9E37_79B9;
    for v in [x as u32, y as u32, z as u32] {
        h ^= v.wrapping_mul(0x85EB_CA6B);
        h = h.rotate_left(13).wrapping_mul(0xC2B2_AE35);
        h ^= h >> 15;
    }
    h = (h ^ (h >> 16)).wrapping_mul(0x27D4_EB2F);
    h ^ (h >> 15)
}
