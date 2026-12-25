//! 必ず守るテスト（CLAUDE.md）。

use sim_core::*;

fn one(w: &mut World, act: Act) -> Event {
    w.step(&mut vec![Cmd { tick: w.tick, player: 0, seq: 0, act }])[0]
}
fn ok(w: &mut World, act: Act) {
    let e = one(w, act);
    assert!(matches!(e, Event::Done { .. }), "{act:?} → {e:?}");
}
fn refused(w: &mut World, act: Act) -> Why {
    let hands = w.hands;
    match one(w, act) {
        Event::Refused { why, .. } => {
            assert_eq!(hands, w.hands, "断られた命令で手の中身が変わった");
            why
        }
        e => panic!("{act:?} が通ってしまった：{e:?}"),
    }
}
/// でたらめな命令。範囲の外の番号も混ぜる
fn any(k: u32, seed: u32) -> Act {
    let r = |i| hash3(k as i32, i, 1, seed);
    let neta = Neta::ALL[r(1) as usize % Neta::N];
    let small = (r(2) % 12) as u8;
    match r(0) % 25 {
        0..=2 => Act::Plate,
        3..=6 => Act::Shari { slot: small },
        7..=9 => Act::Neta { neta },
        10..=16 => Act::Spot { spot: if r(3) % 50 == 0 { 255 } else { (r(5) % (SPOTS as u32 + 2)) as u8 } },
        17 | 18 => Act::Pick { order: r(4) % 60 },
        19 => Act::Ship { lane: small % 6 },
        20 => Act::Trash,
        21 => Act::FillRice,
        22 => Act::FillNeta { neta },
        23 => Act::Move { neta, place: (r(6) % (PLACES as u32 + 2)) as u8 },
        _ => Act::FillPlates,
    }
}
fn chaos(seed: u32, ticks: u32) -> Vec<Cmd> {
    (0..ticks)
        .flat_map(|t| (0..5u8).map(move |p| (t, p)))
        .filter(|(t, p)| hash3(*t as i32, *p as i32, 9, seed).is_multiple_of(4))
        .map(|(tick, player)| Cmd { tick, player, seq: 0, act: any(tick * 5 + player as u32, seed) })
        .collect()
}
/// 1コマに `per` 刻みずつ進める
fn play(cmds: &[Cmd], ticks: u32, per: impl Fn(u32) -> u32) -> World {
    let mut w = World::new(7);
    let mut frame = 0;
    while w.tick < ticks {
        for _ in 0..per(frame).min(ticks - w.tick) {
            let mut q: Vec<Cmd> = cmds.iter().filter(|c| c.tick == w.tick).copied().collect();
            w.step(&mut q);
        }
        frame += 1;
    }
    w
}
/// 案内のとおりにする
fn guided(w: &World, p: u8) -> Option<Act> {
    let s = guide::next(w, p)?;
    if s.fill { s.what.fill() } else { s.what.act(w) }
}
/// 注文を1皿分、手順どおりに作って流す
fn serve(w: &mut World, neta: Neta, order: u32) {
    ok(w, Act::Plate);
    ok(w, Act::Spot { spot: 0 });
    for _ in 0..KAN {
        let slot = w.table.iter().position(|s| *s).expect("シャリがある") as u8;
        ok(w, Act::Shari { slot });
    }
    for _ in 0..KAN {
        ok(w, Act::Spot { spot: 0 });
    }
    for _ in 0..KAN {
        ok(w, Act::Neta { neta });
    }
    for _ in 0..KAN {
        ok(w, Act::Spot { spot: 0 });
    }
    ok(w, Act::Spot { spot: 0 });
    ok(w, Act::Pick { order });
    let seat = w.orders.iter().find(|o| o.id == order).unwrap().seat;
    let lane = (0..LANES as u8).find(|l| lane_serves(*l, seat)).unwrap();
    assert_eq!(refused(w, Act::Ship { lane: lane ^ 1 }), Why::OtherSide);
    ok(w, Act::Ship { lane });
}
fn wait_order(w: &mut World) -> Order {
    while w.orders.is_empty() {
        w.step(&mut vec![]);
    }
    w.orders[0]
}

#[test]
fn 注文どおりの皿を流すと売上になる() {
    let mut w = World::new(3);
    let o = wait_order(&mut w);
    serve(&mut w, o.neta, o.id);
    assert_eq!(w.served, 0, "届くまでは売上にならない");
    for _ in 0..=TRAVEL {
        w.step(&mut vec![]);
    }
    assert_eq!((w.served, w.wrong, w.money), (1, 0, o.neta.price()));
    assert_eq!(w.orders.iter().find(|x| x.id == o.id).map_or(0, |x| x.plates), o.plates - 1);
    w.audit().unwrap();
}

#[test]
fn 違うネタを流すと売上にならない() {
    let mut w = World::new(3);
    let o = wait_order(&mut w);
    let other = Neta::ALL.into_iter().find(|n| *n != o.neta).unwrap();
    serve(&mut w, other, o.id);
    for _ in 0..=TRAVEL {
        w.step(&mut vec![]);
    }
    assert_eq!((w.served, w.wrong, w.money), (0, 1, 0));
    w.audit().unwrap();
}

#[test]
fn ネタは1つのシャリに1枚だけ() {
    let mut w = World::new(1);
    ok(&mut w, Act::Plate);
    ok(&mut w, Act::Spot { spot: 2 });
    ok(&mut w, Act::Neta { neta: Neta::Ebi });
    assert_eq!(refused(&mut w, Act::Spot { spot: 2 }), Why::Nothing, "シャリのない皿には乗らない");
    ok(&mut w, Act::Trash);
    ok(&mut w, Act::Shari { slot: 0 });
    ok(&mut w, Act::Spot { spot: 2 });
    ok(&mut w, Act::Neta { neta: Neta::Ebi });
    ok(&mut w, Act::Neta { neta: Neta::Ebi });
    ok(&mut w, Act::Spot { spot: 2 });
    assert_eq!(refused(&mut w, Act::Spot { spot: 2 }), Why::Full);
    w.audit().unwrap();
}

#[test]
fn できない命令は理由つきで断る() {
    let mut w = World::new(1);
    ok(&mut w, Act::Plate);
    assert_eq!(refused(&mut w, Act::Ship { lane: 0 }), Why::NotReady);
    assert_eq!(refused(&mut w, Act::Neta { neta: Neta::Ika }), Why::HandsFull);
    ok(&mut w, Act::Plate); // 空の皿は戻せる
    assert_eq!(w.stack, STACK);
    assert_eq!(refused(&mut w, Act::FillPlates), Why::Full);
    assert_eq!(refused(&mut w, Act::Pick { order: 999 }), Why::NoOrder);
    assert_eq!(refused(&mut w, Act::Shari { slot: 200 }), Why::Nothing);
}

#[test]
fn バットを動かしても中身は変わらない() {
    let mut w = World::new(1);
    ok(&mut w, Act::Neta { neta: Neta::Maguro });
    let (pans, hands) = (w.pans, w.hands);
    let (a, b) = (w.place(Neta::Maguro), w.place(Neta::Tamago));
    // 手に物を持っていても動かせる。ふさがった場所なら、入れ替わる
    ok(&mut w, Act::Move { neta: Neta::Maguro, place: b as u8 });
    assert_eq!((w.place(Neta::Maguro), w.place(Neta::Tamago)), (b, a));
    // 空いた場所なら、元の場所が空く
    let free = w.case.iter().position(|n| n.is_none()).unwrap();
    ok(&mut w, Act::Move { neta: Neta::Maguro, place: free as u8 });
    assert_eq!((w.place(Neta::Maguro), w.case[b]), (free, None));
    assert_eq!((w.pans, w.hands), (pans, hands));
    // 取れるのは、場所ではなくネタで決まる
    ok(&mut w, Act::Neta { neta: Neta::Maguro });
    assert_eq!(w.hands[0], Hand::Neta(Neta::Maguro, 2));
    assert_eq!(refused(&mut w, Act::Move { neta: Neta::Maguro, place: free as u8 }), Why::NoSpace);
    assert_eq!(refused(&mut w, Act::Move { neta: Neta::Maguro, place: 255 }), Why::NoSpace);
    w.audit().unwrap();
}

#[test]
fn 好きな並びにでき壊れた並びは受けない() {
    for seed in 0..400 {
        let mut w = World::new(1);
        let mix = |k: i32| {
            let mut c = CASE;
            for i in 0..PLACES {
                c.swap(i, hash3(i as i32, k, 0, seed) as usize % PLACES);
            }
            c
        };
        for want in [mix(0), mix(1), CASE] {
            for act in w.arrange(want) {
                ok(&mut w, act);
            }
            assert_eq!(w.case, want);
            assert!(w.arrange(want).is_empty(), "もうその並びなら、何もしない");
        }
    }
    assert!(World::new(1).arrange([None; PLACES]).is_empty());
    assert!(World::new(1).arrange([Some(Neta::Ebi); PLACES]).is_empty());
}

#[test]
fn 前の版の並びには足りないネタだけを足す() {
    let mut old: Case = [None; PLACES];
    (old[0], old[1], old[17]) = (Some(Neta::Tamago), Some(Neta::Maguro), Some(Neta::Salmon));
    let new = World::complete(old);
    assert_eq!((new[0], new[1], new[17]), (old[0], old[1], old[17]), "置いてあった物は動かさない");
    let mut w = World::new(1);
    for act in w.arrange(new) {
        ok(&mut w, act);
    }
    assert_eq!(w.case, new);
    // 同じネタが2つあっても、1つにする
    let twice = World::complete([Some(Neta::Ebi); PLACES]);
    assert!(!World::new(1).arrange(twice).is_empty());
    assert_eq!(World::complete(CASE), CASE);
}

#[test]
fn ターンテーブルが満杯だとロボットは止まる() {
    let mut w = World::new(1);
    for _ in 0..PRESS * 20 {
        w.step(&mut vec![]);
    }
    assert!(w.table.iter().all(|s| *s));
    assert_eq!(w.hopper as usize, HOPPER as usize - (TABLE - 6));
}

#[test]
fn でたらめな命令でも落ちず総量が合う() {
    for seed in 0..12 {
        let mut w = World::new(seed);
        for t in 0..6000 {
            let mut q: Vec<Cmd> =
                (0..6u8).map(|p| Cmd { tick: t, player: p, seq: 0, act: any(t * 7 + p as u32, seed) }).collect();
            // でたらめだけでは皿が完成しないので、1人は手順どおりに働く
            if let Some(act) = guided(&w, 0) {
                q[0].act = act;
            }
            w.step(&mut q);
            if let Err(e) = w.audit() {
                panic!("種 {seed} の {t} 刻み目で合わない：{e}");
            }
        }
        assert!(w.flow.plates_out > 0, "1皿も流れていない。テストになっていない");
    }
}

#[test]
fn 描画の速さが違っても同じ世界になる() {
    let c = chaos(5, 3000);
    let a = play(&c, 3000, |_| 1).checksum();
    assert_eq!(a, play(&c, 3000, |_| 2).checksum(), "30fps");
    assert_eq!(a, play(&c, 3000, |f| (f % 12 < 5) as u32).checksum(), "144fps");
    assert_eq!(a, play(&c, 3000, |f| hash3(f as i32, 0, 0, 1) % 4).checksum(), "ばらばら");
}

#[test]
fn 命令が届いた順では結果が変わらない() {
    let c = chaos(8, 3000);
    let mut back = c.clone();
    back.reverse();
    assert_eq!(play(&c, 3000, |_| 1), play(&back, 3000, |_| 1));
    // 同じシャリを2人が同時に取ったら、番号の若い人のもの
    let take = |player| Cmd { tick: 0, player, seq: 0, act: Act::Shari { slot: 3 } };
    let mut w = World::new(1);
    w.step(&mut vec![take(2), take(1)]);
    assert_eq!((w.hands[1], w.hands[2]), (Hand::Shari(1), Hand::Empty));
}

#[test]
fn 先の刻みの命令は残る() {
    let mut w = World::new(1);
    let mut q = vec![Cmd { tick: 2, player: 0, seq: 0, act: Act::Plate }];
    w.step(&mut q);
    w.step(&mut q);
    assert_eq!((q.len(), w.hands[0]), (1, Hand::Empty));
    w.step(&mut q);
    assert!(q.is_empty() && matches!(w.hands[0], Hand::Dish(_)));
}

#[test]
fn 途中の写しから続けても一致する() {
    let c = chaos(2, 4000);
    let half = play(&c, 2000, |_| 1);
    let mut copy = half.clone();
    for t in 2000..4000 {
        copy.step(&mut c.iter().filter(|c| c.tick == t).copied().collect());
    }
    assert_eq!(copy.checksum(), play(&c, 4000, |_| 1).checksum());
}

#[test]
fn 待たせすぎると客が帰る() {
    let mut w = World::new(1);
    for _ in 0..PATIENCE * 3 {
        w.step(&mut vec![]);
        assert!(w.orders.len() <= ORDERS);
    }
    assert!(w.left > 0);
}

#[test]
fn 案内のとおりにすれば注文をさばける() {
    for players in 1..=PLAYERS as u8 {
        for seed in 0..8 {
            let mut w = World::new(seed);
            for t in 0..HZ * 300 {
                // 1人が20刻みに1回だけ動く。案内された命令は、必ず通る
                let who = (t % 20) as u8;
                let act = if who < players { guided(&w, who) } else { None };
                let e = w.step(&mut act.map(|act| Cmd { tick: t, player: who, seq: 0, act }).into_iter().collect());
                let bad = e.iter().find(|e| matches!(e, Event::Refused { .. }));
                assert!(bad.is_none(), "{players}人 種{seed} {t}刻み {bad:?}");
            }
            w.audit().unwrap();
            assert!(w.served >= 15, "{players}人 種{seed}：{}皿しか出ていない", w.served);
        }
    }
}
