# Optica Studio

<img src="docs/images/optical-studio-image.png">

カメラレンズの初期設計を行うローカルデスクトップアプリです。画面は日本語、English、简体中文を切り替えられます。初回は 3 枚構成の Studio Triplet を開きます。

## 起動

macOS ではビルド済みの `target/release/bundle/macos/Optica Studio.app` を開きます。開発には Rust、Node.js、npm と各 OS の Tauri 2 ビルド環境が必要です。

```sh
npm ci
npm start
```

| 操作                       | コマンド                                           |
| -------------------------- | -------------------------------------------------- |
| macOS アプリを作成         | `npm run tauri -- build --bundles app`             |
| CLI と MCP サーバーを作成  | `cargo build --release -p optica-cli`              |
| Rust の全テスト            | `cargo test --workspace`                           |
| ブラウザ用の開発プレビュー | `npm run dev` の後に http://localhost:1420/ を開く |

開発プレビューは同一マシンのブラウザタブ間でメモリ上のセッションを共有します。Vite が Rust の子プロセスを起動するため初回にビルド時間がかかります。静的ファイルだけで動く Web 版はありません。

## 最初の操作

1. 左上のプルダウンで単レンズ、2 枚、3 枚の初期処方や、[名作レンズの雛形](docs/LENS_SNIPPETS.md)を選びます。左側でレンズを選択し、右側の数値を入力して Return かフォーカス移動で確定します。上下キーは 1 ステップ、Shift と上下キーは 10 ステップです。
2. 画角、波長、入射瞳径、硝材を変え、像面上の RMS と収差を確認します。十字のフォーカスアイコンは軸上の光線を使って像面を調整します。上部の 3D は回転対称面の正投影で、スライダーで角度を変えられます。
3. 「解析」でグラフを拡大できます。実焦点がある場合は MTF 欄の PSF を選ぶと d 線の軸上強度を表示します。「最適化」は今の構成に対して目標焦点距離と F 値を設定します。候補を適用するまでは元の処方を維持します。
4. AI Studio のローカル探索は `50 mm F2.8、3枚以内`、`50 mm f/2.8, 3 elements`、`50 mm F2.8，最多3片` のような定型入力を受け付けます。数値条件だけを抽出し、1〜3 枚のテンプレートと最終レンズの硝材を比較します。描写に関する自由文は評価対象外です。モデルや外部サーバーへの通信はありません。
5. 左右と下部のパネルは右上のアイコンで独立ウインドウにできます。閉じるかドッキングボタンで元の場所に戻ります。
6. フォルダで開く、ディスクで JSON 保存、下矢印で光学系 SVG または MTF CSV を出力します。⌘O、⌘S、⌘Z、⇧⌘Z も使用できます。数値入力中は標準のテキスト編集ショートカットが優先されます。

デスクトップ版はアプリのローカルデータ領域に現在の設計、最大 100 件の履歴、表示設定を `session.json` として保持します。明示的な保存先の JSON は別ファイルです。複数のアプリプロセスから同時編集する用途は想定していません。

## AI から使う

`target/release/optica-cli mcp` が標準入出力で MCP の 2025-06-18 形式に応答します。MCP クライアントの設定例です。パスは配置先に合わせます。

```json
{
  "mcpServers": {
    "optica": {
      "command": "/Users/Shared/Program/Tauri/Optica-Studio/target/release/optica-cli",
      "args": ["mcp"]
    }
  }
}
```

GUI と CLI の光学計算と検証は共通です。プロセスごとに独立したセッションを持ち、GUI との受け渡しは JSON です。MCP ツールはファイルを直接操作しません。`get_system` の `doc` だけをファイル化すると GUI で開けます。[サンプル処方](resources/triplet.json)と [JSON Schema](resources/document.schema.json) も利用できます。

標準 CLI モードでは JSON を 1 行ずつ与えます。

```sh
target/release/optica-cli <<'JSON'
{"name":"get_system"}
{"name":"update_surface","arguments":{"id":1,"field":"front/radius","value":25.1}}
{"name":"optimize_system","arguments":{"focal_length":50,"f_number":2.8}}
{"name":"analyze_tolerance","arguments":{"mm":0.01,"runs":100,"seed":123}}
{"name":"rollback_design"}
JSON
```

| 用途           | ツール                                                                                                       |
| -------------- | ------------------------------------------------------------------------------------------------------------ |
| 読み込み・構成 | get_system / get_schema / create_system / add_lens / update_surface / search_materials                       |
| 検証・履歴     | validate_design / compare_designs / commit_design / rollback_design / redo_design                            |
| 評価           | trace_rays / calculate_mtf / calculate_psf / analyze_aberrations / calculate_sensitivity / analyze_tolerance |
| 候補作成       | explore_designs / optimize_system                                                                            |

`commit_design` は `{"doc": ...}` を受け取ります。変更前に構造、ID、各面の定義域、面の交差を検査します。候補生成は読み取り専用です。CLI は終了時に状態を破棄します。

## 構成と計算上の制限

- [optics.rs](crates/optica/src/optics.rs) は mm、nm、度を使用します。レンズ ID と front / rear の組で面を識別します。正の曲率半径は中心が右側、0 は平面を示します。円錐面サグに A₄r⁴ を足し、ニュートン法で交点を求め、ベクトル形式のスネルの法則を適用します。遮蔽、全反射、交点未収束は光線を除外します。形状の交差検査は半径方向 65 点での近似です。
- 無限遠物体と、空気中の芯合わせされた回転対称レンズが対象です。近軸計算の光線ベクトルは高さと屈折率×傾きで構成し、単位入射高の出射値から EFL と BFL を求めます。像面は d 線の後側焦点にデフォーカスを加えます。実焦点を定められない場合は警告を出します。
- [analysis.rs](crates/optica/src/analysis.rs) では各波長 193 本の等面積サンプルから重心周りの RMS 半径と子午方向の幾何光学 MTF を計算します。スポットの 3 欄は指定画角、+0.5°、+1° です。MTF は光線分布のフーリエ和の絶対値で、回折やセンサーの応答を含みません。透過率は無コート面の非偏光フレネル透過と遮蔽のみです。色収差は 480〜660 nm の近軸焦点位置と d 線との差です。
- PSF は軸上の参照球に対する光路差と透過振幅を、半径方向 1024 点でベッセル関数を用いて積分したスカラー回折近似です。理想瞳の中心強度を 1 とします。高 NA、大きな位相変化や強い口径食での精度は未検証です。
- [design.rs](crates/optica/src/design.rs) は曲率半径、中心厚、間隔を座標探索し、焦点距離・F 値の相対誤差とスポット半径を評価します。最良候補が指定条件を満たす保証はありません。感度は半径を ±0.001 mm 変えた中心差分です。公差は各非平面の半径、中心厚、空気間隔に独立な一様乱数を加え、固定像面で RMS の中央値と 95 パーセンタイルを求めます。不成立・遮蔽の試行数を別記します。
- [studio.rs](crates/optica/src/studio.rs) が処方、表示設定、解析結果、履歴を所有します。macOS は [gpu.rs](src-tauri/src/gpu.rs) がネイティブビューへ wgpu / Metal で描画します。GPU が利用できない場合は Rust が生成する SVG を参照します。WebView はフレームバッファを受け取りません。数値計算は CPU の f64 です。
- ガラスの Sellmeier 係数は [N-BK7](https://refractiveindex.info/?shelf=specs&book=SCHOTT-optical&page=N-BK7)、[N-F2](https://refractiveindex.info/?shelf=specs&book=SCHOTT-optical&page=N-F2)、[N-SF11](https://refractiveindex.info/download/data/2015/schott-optical-glass-collection-datasheets-july-2015-us.pdf#page=101) に基づきます。ロット差・温度変化は含みません。

初期設計と比較のためのソフトウェアです。実測や他の光学ソフトとのクロスチェックを経ていないため、表示値だけで製造可否を判断できません。[ロードマップ](docs/ROADMAP.md) も参照してください。

## 絞り・シャッター・像面

- インスペクタの絞りアイコンで、円形絞りの開口径と位置を設定できます。絞りは第1レンズの前、またはレンズ間で全口径にわたり確保できる空気層の中央に配置します。光線追跡では開口を外れた光線を除外します。有効入射瞳径は近軸投影から求め、光学系パネルの入射瞳径を上限とします。
- シャッターアイコンで秒単位の露光時間を指定します。表示する EV は `log₂(F値² / 秒)` です。シャッターは像面全体で均一な露光時間を仮定するモデルです。
- 像面アイコンで有効画面の形式、カスタム寸法、デフォーカスを設定できます。有効画面は断面図・3D 表示と、指定画角での到達光線数に反映されます。画角表示は有効焦点距離から計算した水平×垂直の概算値です。

| 像面形式 | 有効画面（幅 × 高さ） |
| --- | --- |
| 35mmフルサイズ | 36 × 24 mm ([Canon](https://www.usa.canon.com/learning/training-articles/training-articles-list/visual-power-in-wide-angle-imagery)) |
| マイクロフォーサーズ | 17.3 × 13 mm ([Panasonic](https://www.panasonic.com/au/support/product-archives/lumix-cameras-video-cameras/lumix-g-cameras/dc-g95zoom.specs.html)) |
| APS-C | 23.5 × 15.7 mm（Nikon DX の例。機種によって差があります） ([Nikon Z 50](https://www.nikonusa.com/Images/CPCAssets/pdp/z50/assets/Z_50_Brochure.pdf#page=18)) |
| 大判 4×5インチ | 120 × 95 mm（フィルムホルダーでの有効画面の目安） ([Film Formats Explained](https://www.filmphotography.com/learn/film-formats)) |

従来の JSON を開くと、物理絞りなし、1/125 秒、35mmフルサイズが初期値になります。

2D断面図では、レンズ本体を横にドラッグすると軸方向の間隔を調整できます。第1面が座標原点のため、最初のレンズは後続レンズとの間隔を編集します。レンズが1枚の場合は像面との距離を編集します。選択したレンズの上下ハンドルで有効径、左右ハンドルで中心厚を変えられます。放したときに処方を検証して確定し、一度の取り消しで戻せます。

インスペクタの「マウント」と「シャッター」から位置や通光口径を設定できます。[対応規格と計算モデル](docs/CAMERA_MECHANICS.md)
