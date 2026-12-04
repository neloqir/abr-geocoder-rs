//! 小さな ABR の CSV（`tests/fixtures/abr_sample`）で索引を作り、照合を確かめる。
//! データ: アドレス・ベース・レジストリ（デジタル庁）、東京都の6市区町村分の抜粋。

use abr_geocoder::{index, Geocoder, Index, Level};
use std::path::PathBuf;

fn geocoder() -> Geocoder {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/abr_sample");
    let sources = index::collect_sources(&[dir]).unwrap();
    Geocoder::new(Index::build(&sources).unwrap())
}

#[test]
fn index_roundtrip() {
    let g = geocoder();
    let path = std::env::temp_dir().join(format!("abrg-rs-test-{}.idx", std::process::id()));
    g.index().save(&path).unwrap();
    let loaded = Index::load(&path).unwrap();
    std::fs::remove_file(&path).ok();
    assert_eq!(&loaded, g.index());
    assert_eq!(loaded.cities.len(), 6);
}

#[test]
fn machiaza_level() {
    let g = geocoder();
    let cases = [
        // (入力, 町字ID, 大字・町, 丁目, 残り)
        (
            "東京都千代田区紀尾井町1-3",
            "0056000",
            "紀尾井町",
            None,
            "1-3",
        ),
        (
            "千代田区飯田橋三丁目１０番８号",
            "0009003",
            "飯田橋",
            Some("三丁目"),
            "10番8号",
        ),
        (
            "東京都千代田区飯田橋3-10-8",
            "0009003",
            "飯田橋",
            Some("三丁目"),
            "10-8",
        ),
        (
            "東京都 千代田区 飯田橋 三丁目 一の二",
            "0009003",
            "飯田橋",
            Some("三丁目"),
            "1-2",
        ),
        ("八王子市万町1", "0072000", "万町", None, "1"),
        (
            "瑞穂町大字箱根ケ崎2335",
            "0015000",
            "大字箱根ケ崎",
            None,
            "2335",
        ),
        (
            "東京都西多摩郡瑞穂町箱根ヶ崎２３３５",
            "0015000",
            "大字箱根ケ崎",
            None,
            "2335",
        ),
        ("府中市宮西町2-24", "0015002", "宮西町", Some("2丁目"), "24"),
    ];
    for (input, id, oaza, chome, rest) in cases {
        let m = g.geocode(input);
        assert_eq!(m.level, Level::Machiaza, "{input}");
        assert_eq!(m.pref.as_deref(), Some("東京都"), "{input}");
        assert_eq!(m.machiaza_id.as_deref(), Some(id), "{input}");
        assert_eq!(m.oaza_cho.as_deref(), Some(oaza), "{input}");
        assert_eq!(m.chome.as_deref(), chome, "{input}");
        assert_eq!(m.rest, rest, "{input}");
        // 町字に代表点がなければ市区町村の代表点になる（府中市宮西町など）
        assert!(
            matches!(m.coord_level, Level::Machiaza | Level::City),
            "{input}"
        );
        assert!(m.lon.is_some() && m.lat.is_some(), "{input}");
    }
}

#[test]
fn falls_back_to_city_point() {
    let g = geocoder();
    let m = g.geocode("府中市宮西町2-24");
    assert_eq!(m.level, Level::Machiaza);
    assert_eq!(m.coord_level, Level::City);
    let m = g.geocode("千代田区紀尾井町1-3");
    assert_eq!(m.coord_level, Level::Machiaza);
}

#[test]
fn coarser_levels() {
    let g = geocoder();
    let m = g.geocode("東京都");
    assert_eq!(m.level, Level::Pref);
    assert_eq!(m.lg_code.as_deref(), Some("130001"));

    let m = g.geocode("東京都三鷹市どこか町");
    assert_eq!(m.level, Level::City);
    assert_eq!(m.city.as_deref(), Some("三鷹市"));
    assert_eq!(m.coord_level, Level::City);

    let m = g.geocode("大阪府大阪市");
    assert_eq!(m.level, Level::Pref);
    assert_eq!(m.pref.as_deref(), Some("大阪府"));

    let m = g.geocode("住所ではない文字列");
    assert_eq!(m.level, Level::None);
}

#[test]
fn keeps_building_name() {
    let g = geocoder();
    let m = g.geocode("東京都千代田区紀尾井町1-3 東京ガーデンテラス紀尾井町");
    assert_eq!(m.machiaza_id.as_deref(), Some("0056000"));
    assert_eq!(m.rest, "1-3 東京ガーデンテラス紀尾井町");
}

#[test]
fn pref_omitted_short_name() {
    let g = geocoder();
    // 「東京」のように「都」を省いても、続く市区町村が見つかれば都道府県として扱う
    let m = g.geocode("東京千代田区紀尾井町1-3");
    assert_eq!(m.level, Level::Machiaza);
}
