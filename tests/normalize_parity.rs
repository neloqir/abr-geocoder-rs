//! 公式 abr-geocoder（abrg）がキャッシュに保存する `normalized_address` と、
//! 正規化の結果が一致するかの検証。
//!
//! `tests/fixtures/normalize_db_sample.tsv` は、公式リポジトリの quickstart に含まれる
//! 東京都のデータ（アドレス・ベース・レジストリ, デジタル庁）から抜き出したものです。
//! 環境変数 `ABR_NORMALIZE_FULL` に全件の TSV を指定すると、全件で確かめます。

use abr_geocoder::normalize::text_for_db;

fn check(tsv: &str) -> (usize, Vec<String>) {
    let mut n = 0;
    let mut bad = Vec::new();
    for line in tsv.lines().filter(|l| !l.starts_with('#') && !l.is_empty()) {
        let (input, want) = line.split_once('\t').expect("tab");
        let got = text_for_db(input);
        if got != want {
            bad.push(format!("{input} → {got}（期待: {want}）"));
        }
        n += 1;
    }
    (n, bad)
}

#[test]
fn matches_official_normalization() {
    let (n, bad) = check(include_str!("fixtures/normalize_db_sample.tsv"));
    assert!(n >= 500);
    assert!(
        bad.is_empty(),
        "{} 件不一致:\n{}",
        bad.len(),
        bad.join("\n")
    );
    if let Some(path) = std::env::var_os("ABR_NORMALIZE_FULL") {
        let full = std::fs::read_to_string(path).expect("full tsv");
        let (n, bad) = check(&full);
        assert!(
            bad.is_empty(),
            "全件 {n} 件中 {} 件不一致:\n{}",
            bad.len(),
            bad[..bad.len().min(30)].join("\n")
        );
    }
}
