# 寿司シミュレーター（仮）

回転寿司の、裏の厨房を回すゲーム。注文を見て、皿にシャリを並べ、ネタを乗せ、レーンで客席へ流す。
Rust + Bevy 0.20.1、Windows。まだ土台の段階（M0）です。

![厨房](shots/kitchen.jpg)
![客席](shots/hall.jpg)

## 遊ぶ

Rust 1.97.1 以上が要ります。最初の組み立てには数分かかります。

```
cargo run --release -p game
```

| 操作 | 働き |
|---|---|
| WASD / 矢印 | 歩く |
| マウス | 見る（画面を1回クリックすると始まる） |
| 左クリック / E | 選んでいる物を使う |
| 右クリック / R | 選んでいる物を補充する |
| Esc | マウスを放す |

1. モニターで注文を選ぶ
2. 皿を取り、作業台に置く
3. ロボットからシャリを2つ取り、皿に並べる
4. ネタケースから切り身を2枚取り、シャリに乗せる
5. 皿を持ち、席の番号に合うレーンへ流す

次にすることは、画面の上にいつも出ます。狙いは大まかで構いません。
作業台の右の扉から客席へ出られます。客席から厨房は見えません。

手触りの数字（マウスの速さ、視野角、歩く速さなど）は [assets/feel.ron](assets/feel.ron) で変えられます。

## 作る人へ

- 決めごとは [CLAUDE.md](CLAUDE.md)、最初の設計は [DESIGN.md](DESIGN.md)。食い違うときは CLAUDE.md が優先
- 作り方の土台は [gamebase](https://github.com/choko510/gamebase)
- `tools/test.sh` で lint と全テスト、`tools/shots.sh` で決まった視点の撮影
- 素材の入手元と規約は [assets/LICENSES.md](assets/LICENSES.md)
