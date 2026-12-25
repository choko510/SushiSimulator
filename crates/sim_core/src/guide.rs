//! 次に何をすればよいか。画面の案内、自動で遊ぶボット、テストが、同じものを使う。

use crate::*;

/// 厨房の中の、手を伸ばす相手
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    /// 積んだ皿
    Stack,
    /// ロボットのターンテーブル
    Table,
    Pan(Neta),
    Hopper,
    Spot(u8),
    /// モニターの、上から何番目の注文か
    Row(u8),
    Lane(u8),
    Bin,
}
impl What {
    /// ふつうに使ったときの命令
    pub fn act(self, w: &World) -> Option<Act> {
        Some(match self {
            What::Stack => Act::Plate,
            What::Table => Act::Shari { slot: w.table.iter().position(|s| *s)? as u8 },
            What::Pan(neta) => Act::Neta { neta },
            What::Hopper => Act::FillRice,
            What::Spot(spot) => Act::Spot { spot },
            What::Row(i) => Act::Pick { order: w.orders.get(i as usize)?.id },
            What::Lane(lane) => Act::Ship { lane },
            What::Bin => Act::Trash,
        })
    }
    /// 補充の命令
    pub fn fill(self) -> Option<Act> {
        match self {
            What::Stack => Some(Act::FillPlates),
            What::Pan(neta) => Some(Act::FillNeta { neta }),
            What::Hopper => Some(Act::FillRice),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Step {
    pub what: What,
    /// 補充か
    pub fill: bool,
    pub why: &'static str,
}

/// 次の一手。今は待つしかないとき（注文がない、レーンがふさがっている）は None
pub fn next(w: &World, player: u8) -> Option<Step> {
    let p = player as usize % PLAYERS;
    let hand = w.hands[p];
    let go = |what, why| Some(Step { what, fill: false, why });
    let fill = |what, why| Some(Step { what, fill: true, why });
    // まだ皿が向かっていない注文だけを、これからの仕事とみなす
    let open = |o: &Order| w.lanes.iter().flatten().filter(|r| r.order == o.id).count() < o.plates as usize;
    let order = w.picked[p].and_then(|id| w.orders.iter().find(|o| o.id == id)).filter(|o| open(o));
    let row = |f: &dyn Fn(&Order) -> bool| w.orders.iter().position(|o| open(o) && f(o)).map(|i| What::Row(i as u8));

    if let Hand::Dish(d) = hand {
        let Some(neta) = d.ready() else {
            let free = w.spots.iter().position(|s| s.is_none());
            return match free {
                Some(i) => go(What::Spot(i as u8), "皿を作業台に置く"),
                None if d.is_empty() => go(What::Stack, "台がいっぱいなので、皿を戻す"),
                None => go(What::Bin, "台がいっぱいなので、捨てる"),
            };
        };
        let Some(o) = order.filter(|o| o.neta == neta) else {
            return match row(&|o| o.neta == neta) {
                Some(r) => go(r, "この皿を待っている注文を選ぶ"),
                None => go(What::Bin, "この皿の注文はもうないので、捨てる"),
            };
        };
        let lane = (0..LANES as u8).find(|l| lane_serves(*l, o.seat) && w.lanes[*l as usize].is_none())?;
        return go(What::Lane(lane), "レーンに置いて流す");
    }

    let Some(o) = order else { return go(row(&|_| true)?, "モニターで注文を選ぶ") };
    let n = o.neta;
    let fits = |d: &Dish| d.kan.iter().flatten().all(|k| k.0.is_none_or(|x| x == n));
    if hand == Hand::Empty
        && let Some(i) = w.spots.iter().position(|s| s.is_some_and(|d| d.ready() == Some(n)))
    {
        return go(What::Spot(i as u8), "できた皿を持つ");
    }
    // いちばん進んでいる皿の続きをする
    let work = (0..SPOTS).filter(|i| w.spots[*i].is_some_and(|d| fits(&d) && d.ready().is_none()));
    let done = |i: &usize| w.spots[*i].map_or(0, |d| d.kan.iter().flatten().map(|k| 1 + k.0.is_some() as usize).sum());
    let Some(spot) = work.max_by_key(|i| (done(i), SPOTS - i)) else {
        return match hand {
            Hand::Empty if w.stack == 0 => fill(What::Stack, "皿を足す"),
            Hand::Empty if w.spots.iter().all(|s| s.is_some()) => {
                // 別のネタの皿で台が埋まっている。1枚片づける
                go(What::Spot(0), "いらない皿を片づける")
            }
            Hand::Empty => go(What::Stack, "皿を取る"),
            _ => go(What::Bin, "今は使わないので、捨てる"),
        };
    };
    let d = w.spots[spot].unwrap_or_default();
    let here = What::Spot(spot as u8);
    let left = KAN - d.shari();
    if left > 0 {
        let more = w.table.iter().any(|s| *s);
        return match hand {
            Hand::Shari(k) if k >= HOLD || k as usize >= left || !more => go(here, "シャリを皿に並べる"),
            Hand::Empty | Hand::Shari(_) if more => go(What::Table, "シャリを取る"),
            Hand::Empty if w.hopper == 0 => go(What::Hopper, "ホッパーにシャリを足す"),
            Hand::Empty => None,
            _ => go(What::Bin, "今は使わないので、捨てる"),
        };
    }
    let bare = d.kan.iter().flatten().filter(|k| k.0.is_none()).count();
    let pan = What::Pan(n);
    match hand {
        Hand::Neta(k, c) if k == n && (c >= HOLD || c as usize >= bare || w.pans[n as usize] == 0) => {
            go(here, "ネタを乗せる")
        }
        Hand::Neta(k, _) if k == n => go(pan, "ネタを取る"),
        Hand::Empty if w.pans[n as usize] == 0 => fill(pan, "ネタを足す"),
        Hand::Empty => go(pan, "ネタを取る"),
        _ => go(What::Bin, "今は使わないので、捨てる"),
    }
}
