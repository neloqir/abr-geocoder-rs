# abr-geocoder-rs

デジタル庁の[アドレス・ベース・レジストリ（ABR）](https://www.digital.go.jp/policies/base_registry_address)を使う、日本の住所のジオコーダです（Rust 製）。

公式の [abr-geocoder](https://github.com/digital-go-jp/abr-geocoder) は現在 Go 製で、PostgreSQL と DuckDB を使います。
このクレートは **データベースサーバーなしで、実行ファイル1つと索引ファイル1つ** で動きます。
ライブラリとしてアプリに組み込むこともできます。

> 照合するのは **町字（大字・町、丁目、小字）まで** です。番地・号（住居表示・地番）の照合はまだありません。
> 番地以降は `rest` に正規化して返します。

## 特徴

- **公式と同じ正規化**: 公式版の正規化（`TextForDB`）を移植し、公式版のキャッシュに入っている正規化済みの地名 6,049 件（東京都の全町字など）すべてで結果が一致することを確かめています
- **軽い**: 東京都の全 5,940 町字で索引 0.3 MB、照合は 1 スレッドで約 27 万件/秒、メモリ 14 MB（下記）
- **入力の揺れに対応**: 全角・半角、漢数字（`三丁目`・`十二`・`壱`）、`ヶ/ケ/が`、旧字（`龍→竜` など）、`大字`・`字` の有無、`3-10-8`・`三丁目10番8号`・`一の二`、都道府県の省略

## 使い方

### 1. ABR のデータを用意する

[アドレス・ベース・レジストリのデータカタログ](https://catalog.registries.digital.go.jp/) から、次のデータセットの CSV（zip のままで可）をダウンロードします。

| データ | ファイル名の例 |
|---|---|
| 都道府県マスター（＋位置参照） | `mt_pref_all.csv.zip`, `mt_pref_pos_all.csv.zip` |
| 市区町村マスター（＋位置参照） | `mt_city_all.csv.zip`, `mt_city_pos_all.csv.zip` |
| 町字マスター（＋位置参照） | `mt_town_all.csv.zip`, `mt_town_pos_all.csv.zip` |

都道府県ごとのファイル（`mt_town_pref13.csv` など）でも構いません。

### 2. 索引を作る

```sh
cargo install --git https://github.com/neloqir/abr-geocoder-rs
abrg-rs build -o abr.idx ./abr-data/           # フォルダ・zip・CSV を指定できる
```

### 3. 照合する

```sh
abrg-rs geocode -i abr.idx "東京都千代田区紀尾井町1-3"
abrg-rs geocode -i abr.idx -f tsv < addresses.txt > result.tsv   # 1行1住所
abrg-rs normalize "東京都 千代田区 飯田橋 三丁目 一の二"           # 正規化だけ
```

```json
{"input":"東京都千代田区紀尾井町1-3","level":"machiaza","pref":"東京都","county":null,
 "city":"千代田区","ward":null,"kyoto_st":null,"oaza_cho":"紀尾井町","chome":null,"koaza":null,
 "lg_code":"131016","machiaza_id":"0056000","rsdt_addr_flg":1,
 "lon":139.734954,"lat":35.681411,"coord_level":"machiaza","rest":"1-3","ambiguous":false}
```

| 項目 | 内容 |
|---|---|
| `level` | 照合できた段階（`none` / `pref` / `city` / `machiaza`） |
| `lon`, `lat` | 代表点（JGD2011）。町字に代表点がなければ市区町村の代表点 |
| `coord_level` | 座標がどの段階の代表点か |
| `rest` | 照合後に残った部分（番地・号・建物名など。正規化済み） |
| `ambiguous` | 同じ表記の市区町村が複数あった（都道府県を省いた「府中市」など） |

出力形式は `ndjson`（既定）・`json`・`tsv` です。

### ライブラリとして

```rust
use abr_geocoder::{Geocoder, Index};

let g = Geocoder::new(Index::load("abr.idx")?);
let m = g.geocode("千代田区飯田橋三丁目１０番８号");
assert_eq!(m.machiaza_id.as_deref(), Some("0009003"));
```

## 精度と速度（東京都のデータで測定）

東京都の全町字 5,940 件それぞれについて「東京都＋市区町村＋町字＋1-2-3」という住所を作って照合した結果です。

| 結果 | 件数 |
|---|---|
| 町字ID が一致 | 5,813 |
| 丁目のない町字名に `1-2-3` を付けたため「1丁目」に照合（`虎ノ門1-2-3` → 虎ノ門一丁目。実際の住所としてはこちらが正しい） | 107 |
| データの中に、正規化すると同じ表記になる町字が複数ある（`高ケ坂` と `高ヶ坂`、`大字新井` と `新井` など） | 20 |

速度は 118,800 件を 0.44 秒（約 27 万件/秒、1 スレッド）、最大メモリ 13.6 MB でした（2 コアの Linux VM）。
全国の索引ではファイルとメモリは大きくなります。公式版（Go）との速度比較は、この環境で公式版を動かせなかったため行っていません。

## まだできないこと

- 番地・号（住居表示の街区・住居、地番）の照合
- 逆ジオコーディング（座標 → 住所）
- 京都の通り名だけで書かれた住所の照合（通り名はデータとして持っています）

## ライセンス

MIT License（[LICENSE](LICENSE)）。正規化の処理と `data/special_chars.tsv` は公式の abr-geocoder（MIT License, デジタル庁）に由来します。詳しくは [NOTICE.md](NOTICE.md) を見てください。
