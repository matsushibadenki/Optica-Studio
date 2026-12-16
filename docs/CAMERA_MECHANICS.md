# マウントとシャッターの機械寸法

「マウント」タブでカメラの規格を選びます。フランジバックは像面からマウント取付面までの距離です。公称内径を円形の通光口径として用います。機種の実測値がある場合は、寸法を上書きしてカスタムとして保存できます。

| 規格 | フランジバック | 内径 | 出典 |
| --- | ---: | ---: | --- |
| Canon RF | 20 mm | 54 mm | [Canon EOS R](https://www.cla.canon.com/en/p/eos-r) |
| Canon EF | 44 mm | 54 mm | [IB/E Optics 寸法表](https://5.imimg.com/data5/SELLER/Doc/2023/5/307658958/WE/KH/DZ/125606119/camera-lens-cap-pl.pdf#page=1) |
| Nikon Z | 16 mm | 55 mm | [ニコン サポート](https://nij.nikon.com/support/faq/products/article?articleNo=000056478) |
| Nikon F | 46.5 mm | 44 mm | [IB/E Optics 寸法表](https://5.imimg.com/data5/SELLER/Doc/2023/5/307658958/WE/KH/DZ/125606119/camera-lens-cap-pl.pdf#page=1) |
| Sony E | 18 mm | 46.1 mm | [IB/E Optics 寸法表](https://5.imimg.com/data5/SELLER/Doc/2023/5/307658958/WE/KH/DZ/125606119/camera-lens-cap-pl.pdf#page=1) |
| FUJIFILM X | 17.7 mm | 約44 mm | [FUJIFILM](https://www.fujifilm-x.com/global/stories/allurement-of-m-mount-adapter/)、[参考寸法](https://lensmountcheck.com/guides/lens-mount-dimensions-official-sources/) |
| L-Mount | 20 mm | 51.6 mm | [L-Mount Alliance](https://l-mount.com/ja/q-and-a) |
| Micro Four Thirds | 19.25 mm | 約38 mm | [IB/E Optics 寸法表](https://5.imimg.com/data5/SELLER/Doc/2023/5/307658958/WE/KH/DZ/125606119/camera-lens-cap-pl.pdf#page=1) |

「シャッター」タブで開口を有効にし、像面から前方への距離と、矩形の幅・高さまたは円形の直径を入力します。シャッターは機種・構造ごとの数値を使うため、マウントのプリセットには入っていません。レンズシャッターを検討する場合も、開口面をレンズ間の位置に指定できます。

断面図では青がマウント、ピンクがシャッター、橙が絞りです。開口の外側へ進む光線は最初の遮蔽面で止まり、スポット図、幾何光学 MTF、透過率に反映されます。最適化は機械干渉のある候補を除外し、通過光線数も評価します。矩形開口が軸上の光束を部分的に遮る場合は、回転対称を仮定した軸上 PSF を無効にします。

マウントは厚さゼロの円形開口、シャッターは固定平面の開口として扱います。干渉判定はガラス形状の半径方向サンプリングに基づきます。バヨネットの爪、鏡筒、接点、ミラーの可動範囲、シャッター幕の動作は実機の図面や実測で確認してください。
