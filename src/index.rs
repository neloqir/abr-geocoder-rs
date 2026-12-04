//! ABR の CSV から照合用の索引を作り、1つのファイルに保存・読み込みする。

use crate::normalize::text_for_db;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::io::Read;
use std::path::{Path, PathBuf};

/// 索引の形式の版（互換性がなくなったら上げる）。
pub const FORMAT_VERSION: u32 = 1;
const MAGIC: &[u8; 8] = b"ABRGRS\0\0";

/// エラー。
#[derive(Debug)]
pub enum Error {
    /// 入出力。
    Io(std::io::Error),
    /// CSV の読み込み。
    Csv(String),
    /// 索引ファイルの形式。
    Format(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "io: {e}"),
            Error::Csv(e) => write!(f, "csv: {e}"),
            Error::Format(e) => write!(f, "index: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

/// 都道府県。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Pref {
    /// 全国地方公共団体コード（6桁）。
    pub lg_code: String,
    /// 名称。
    pub name: String,
    /// 正規化した名称。
    pub norm: String,
    /// 代表点。
    pub pos: Option<(f64, f64)>,
}

/// 市区町村（政令市の区を含む）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct City {
    /// 全国地方公共団体コード（6桁）。
    pub lg_code: String,
    /// 都道府県の添字。
    pub pref: usize,
    /// 郡名。
    pub county: String,
    /// 市区町村名。
    pub city: String,
    /// 政令市の区名。
    pub ward: String,
    /// 正規化した「郡＋市区町村＋区」。
    pub norm: String,
    /// 正規化した「市区町村＋区」（郡を省いた書き方用）。
    pub norm_no_county: String,
    /// 代表点。
    pub pos: Option<(f64, f64)>,
    /// 町字の範囲（`Index::towns` の添字）。
    pub towns: (usize, usize),
}

/// 町字。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Town {
    /// 町字ID（7桁）。
    pub machiaza_id: String,
    /// 住居表示の実施（1）・未実施（0）。
    pub rsdt_addr_flg: u8,
    /// 京都の通り名。
    pub kyoto_st: String,
    /// 大字・町。
    pub oaza_cho: String,
    /// 丁目。
    pub chome: String,
    /// 小字。
    pub koaza: String,
    /// 正規化した「通り名＋大字・町＋丁目＋小字」。
    pub norm: String,
    /// 代表点。
    pub pos: Option<(f64, f64)>,
}

/// 照合用の索引。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Index {
    /// 都道府県。
    pub prefs: Vec<Pref>,
    /// 市区町村（都道府県・コード順）。
    pub cities: Vec<City>,
    /// 町字（市区町村ごとに連続して並ぶ）。
    pub towns: Vec<Town>,
}

/// CSV の1ファイル分（列名 → 値）。
struct Table {
    rows: Vec<HashMap<String, String>>,
}

fn read_csv(bytes: &[u8], name: &str) -> Result<Table, Error> {
    let text = std::str::from_utf8(bytes)
        .map_err(|e| Error::Csv(format!("{name}: UTF-8 ではありません: {e}")))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut r = csv::ReaderBuilder::new()
        .flexible(true)
        .from_reader(text.as_bytes());
    let headers: Vec<String> = r
        .headers()
        .map_err(|e| Error::Csv(format!("{name}: {e}")))?
        .iter()
        .map(|h| h.trim().to_string())
        .collect();
    let mut rows = Vec::new();
    for rec in r.records() {
        let rec = rec.map_err(|e| Error::Csv(format!("{name}: {e}")))?;
        rows.push(
            headers
                .iter()
                .cloned()
                .zip(rec.iter().map(|v| v.trim().to_string()))
                .collect(),
        );
    }
    Ok(Table { rows })
}

fn get<'a>(row: &'a HashMap<String, String>, key: &str) -> &'a str {
    row.get(key).map(String::as_str).unwrap_or("")
}

fn parse_pos(row: &HashMap<String, String>) -> Option<(f64, f64)> {
    let lon: f64 = get(row, "rep_lon").parse().ok()?;
    let lat: f64 = get(row, "rep_lat").parse().ok()?;
    Some((lon, lat))
}

/// 読み込んだ CSV の種類。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Pref,
    City,
    Town,
}

fn classify(name: &str) -> Option<(Kind, bool)> {
    let base = name.rsplit('/').next().unwrap_or(name);
    if !base.ends_with(".csv") {
        return None;
    }
    let pos = base.contains("_pos");
    let kind = if base.starts_with("mt_pref") {
        Kind::Pref
    } else if base.starts_with("mt_city") {
        Kind::City
    } else if base.starts_with("mt_town") {
        Kind::Town
    } else {
        return None;
    };
    Some((kind, pos))
}

/// 索引を作るための入力（ファイル名と内容）を集める。フォルダと zip を受け付ける。
pub fn collect_sources(paths: &[PathBuf]) -> Result<Vec<(String, Vec<u8>)>, Error> {
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            let mut entries: Vec<PathBuf> = std::fs::read_dir(p)?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .collect();
            entries.sort();
            out.extend(collect_sources(&entries)?);
        } else if p.extension().is_some_and(|e| e == "zip") {
            read_zip(p, &mut out)?;
        } else if p.extension().is_some_and(|e| e == "csv") {
            out.push((
                p.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_string(),
                std::fs::read(p)?,
            ));
        }
    }
    Ok(out)
}

fn read_zip(path: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), Error> {
    let file = std::fs::File::open(path)?;
    let mut zip =
        zip::ZipArchive::new(file).map_err(|e| Error::Csv(format!("{}: {e}", path.display())))?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(|e| Error::Csv(e.to_string()))?;
        let name = f.name().to_string();
        let mut buf = Vec::new();
        f.read_to_end(&mut buf)?;
        if name.ends_with(".zip") {
            // ABR の一括ダウンロードは zip の中に zip が入っている
            let tmp = std::env::temp_dir().join(format!("abrg-rs-{}-{i}.zip", std::process::id()));
            std::fs::write(&tmp, &buf)?;
            let r = read_zip(&tmp, out);
            let _ = std::fs::remove_file(&tmp);
            r?;
        } else if name.ends_with(".csv") {
            out.push((name, buf));
        }
    }
    Ok(())
}

impl Index {
    /// ABR の CSV（`mt_pref*`・`mt_city*`・`mt_town*` と、それぞれの `*_pos*`）から作ります。
    pub fn build(sources: &[(String, Vec<u8>)]) -> Result<Self, Error> {
        let mut text: HashMap<Kind, Vec<Table>> = HashMap::new();
        let mut pos: HashMap<Kind, Vec<Table>> = HashMap::new();
        for (name, bytes) in sources {
            if let Some((kind, is_pos)) = classify(name) {
                let t = read_csv(bytes, name)?;
                if is_pos { &mut pos } else { &mut text }
                    .entry(kind)
                    .or_default()
                    .push(t);
            }
        }
        let rows = |m: &HashMap<Kind, Vec<Table>>, k: Kind| -> Vec<HashMap<String, String>> {
            m.get(&k)
                .map(|ts| ts.iter().flat_map(|t| t.rows.iter().cloned()).collect())
                .unwrap_or_default()
        };

        // 代表点の表（別ファイルの場合）
        let mut pref_pos: HashMap<String, (f64, f64)> = HashMap::new();
        for r in rows(&pos, Kind::Pref) {
            if let Some(p) = parse_pos(&r) {
                pref_pos.insert(get(&r, "lg_code").to_string(), p);
            }
        }
        let mut city_pos: HashMap<String, (f64, f64)> = HashMap::new();
        for r in rows(&pos, Kind::City) {
            if let Some(p) = parse_pos(&r) {
                city_pos.insert(get(&r, "lg_code").to_string(), p);
            }
        }
        let mut town_pos: HashMap<(String, String, String), (f64, f64)> = HashMap::new();
        for r in rows(&pos, Kind::Town) {
            if let Some(p) = parse_pos(&r) {
                let key = (
                    get(&r, "lg_code").to_string(),
                    get(&r, "machiaza_id").to_string(),
                    get(&r, "rsdt_addr_flg").to_string(),
                );
                town_pos.insert(key, p);
            }
        }

        let mut idx = Index::default();
        let mut pref_rows = rows(&text, Kind::Pref);
        pref_rows.sort_by(|a, b| get(a, "lg_code").cmp(get(b, "lg_code")));
        for r in &pref_rows {
            let lg = get(r, "lg_code").to_string();
            let name = get(r, "pref").to_string();
            let p = parse_pos(r).or_else(|| pref_pos.get(&lg).copied());
            idx.prefs.push(Pref {
                norm: text_for_db(&name),
                lg_code: lg,
                name,
                pos: p,
            });
        }
        let pref_of = |lg: &str, idx: &Index| {
            idx.prefs
                .iter()
                .position(|p| p.lg_code.get(..2) == lg.get(..2))
        };

        let mut city_rows = rows(&text, Kind::City);
        city_rows.sort_by(|a, b| get(a, "lg_code").cmp(get(b, "lg_code")));
        city_rows.dedup_by(|a, b| get(a, "lg_code") == get(b, "lg_code"));

        // 町字を市区町村ごとにまとめる
        let mut towns_by_city: HashMap<String, Vec<Town>> = HashMap::new();
        for r in rows(&text, Kind::Town) {
            let status = get(&r, "status_flg");
            if !status.is_empty() && !matches!(status, "0" | "1" | "2") {
                continue;
            }
            let lg = get(&r, "lg_code").to_string();
            let machiaza_id = get(&r, "machiaza_id").to_string();
            let flg = get(&r, "rsdt_addr_flg").to_string();
            let is_st = get(&r, "koaza_aka_code") == "2";
            let koaza = get(&r, "koaza").to_string();
            let (kyoto_st, koaza) = if is_st {
                (koaza, String::new())
            } else {
                (String::new(), koaza)
            };
            let oaza = get(&r, "oaza_cho").to_string();
            let chome = get(&r, "chome").to_string();
            let p = parse_pos(&r).or_else(|| {
                town_pos
                    .get(&(lg.clone(), machiaza_id.clone(), flg.clone()))
                    .copied()
            });
            let norm = text_for_db(&format!("{kyoto_st}{oaza}{chome}{koaza}"));
            towns_by_city.entry(lg).or_default().push(Town {
                machiaza_id,
                rsdt_addr_flg: flg.parse().unwrap_or(0),
                kyoto_st,
                oaza_cho: oaza,
                chome,
                koaza,
                norm,
                pos: p,
            });
        }

        for r in &city_rows {
            let lg = get(r, "lg_code").to_string();
            let Some(pref) = pref_of(&lg, &idx) else {
                continue;
            };
            let county = get(r, "county").to_string();
            let city = get(r, "city").to_string();
            let ward = get(r, "ward").to_string();
            let mut towns = towns_by_city.remove(&lg).unwrap_or_default();
            towns.sort_by(|a, b| {
                a.machiaza_id
                    .cmp(&b.machiaza_id)
                    .then(a.rsdt_addr_flg.cmp(&b.rsdt_addr_flg))
            });
            let start = idx.towns.len();
            idx.towns.extend(towns);
            let p = parse_pos(r).or_else(|| city_pos.get(&lg).copied());
            idx.cities.push(City {
                norm: text_for_db(&format!("{county}{city}{ward}")),
                norm_no_county: text_for_db(&format!("{city}{ward}")),
                lg_code: lg,
                pref,
                county,
                city,
                ward,
                pos: p,
                towns: (start, idx.towns.len()),
            });
        }
        Ok(idx)
    }

    /// 索引をファイルに保存します。
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        let body = postcard::to_stdvec(self).map_err(|e| Error::Format(e.to_string()))?;
        let mut buf = Vec::with_capacity(body.len() + 12);
        buf.extend_from_slice(MAGIC);
        buf.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        buf.extend_from_slice(&body);
        std::fs::write(path, buf)?;
        Ok(())
    }

    /// 保存した索引を読み込みます。
    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let buf = std::fs::read(path)?;
        if buf.len() < 12 || &buf[..8] != MAGIC {
            return Err(Error::Format("abrg-rs の索引ファイルではありません".into()));
        }
        let ver = u32::from_le_bytes(buf[8..12].try_into().expect("4 bytes"));
        if ver != FORMAT_VERSION {
            return Err(Error::Format(format!(
                "索引の形式の版が違います（ファイル {ver}、このプログラム {FORMAT_VERSION}）。build で作り直してください"
            )));
        }
        postcard::from_bytes(&buf[12..]).map_err(|e| Error::Format(e.to_string()))
    }
}
