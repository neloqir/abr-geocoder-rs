//! 住所の照合（都道府県 → 市区町村 → 町字）。

use crate::index::{City, Index, Town};
use crate::normalize::normalize_input_keep_spaces;
use serde::Serialize;

/// どこまで照合できたか。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// 何も照合できなかった。
    None,
    /// 都道府県まで。
    Pref,
    /// 市区町村まで。
    City,
    /// 町字まで。
    Machiaza,
}

/// 照合結果。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Match {
    /// 入力。
    pub input: String,
    /// 照合できた段階。
    pub level: Level,
    /// 都道府県。
    pub pref: Option<String>,
    /// 郡。
    pub county: Option<String>,
    /// 市区町村。
    pub city: Option<String>,
    /// 政令市の区。
    pub ward: Option<String>,
    /// 京都の通り名。
    pub kyoto_st: Option<String>,
    /// 大字・町。
    pub oaza_cho: Option<String>,
    /// 丁目。
    pub chome: Option<String>,
    /// 小字。
    pub koaza: Option<String>,
    /// 全国地方公共団体コード。
    pub lg_code: Option<String>,
    /// 町字ID。
    pub machiaza_id: Option<String>,
    /// 住居表示の実施（1）・未実施（0）。
    pub rsdt_addr_flg: Option<u8>,
    /// 経度。
    pub lon: Option<f64>,
    /// 緯度。
    pub lat: Option<f64>,
    /// 座標がどの段階の代表点か。
    pub coord_level: Level,
    /// 照合後に残った部分（番地・号・建物名など、正規化済み）。
    pub rest: String,
    /// 同じ表記の市区町村が複数あった（都道府県が省略されていた場合など）。
    pub ambiguous: bool,
}

/// 照合器。
pub struct Geocoder {
    index: Index,
}

fn strip_pref_suffix(name: &str) -> Option<&str> {
    if name == "北海道" {
        return None;
    }
    name.strip_suffix(['都', '府', '県'])
}

/// 空白を除いた文字列で `bytes` バイト分にあたる位置より後ろを、空白を含む文字列から取り出す。
fn skip_non_space(spaced: &str, bytes: usize) -> &str {
    let mut seen = 0;
    for (i, c) in spaced.char_indices() {
        if seen >= bytes {
            return &spaced[i..];
        }
        if c != ' ' {
            seen += c.len_utf8();
        }
    }
    ""
}

impl Geocoder {
    /// 索引から作ります。
    pub fn new(index: Index) -> Self {
        Self { index }
    }

    /// 索引。
    pub fn index(&self) -> &Index {
        &self.index
    }

    /// 住所を照合します。
    ///
    /// ```
    /// # use abr_geocoder::{Geocoder, Index};
    /// # let geocoder = Geocoder::new(Index::default());
    /// let m = geocoder.geocode("東京都千代田区紀尾井町1-3");
    /// println!("{:?} {:?}", m.level, m.machiaza_id);
    /// ```
    pub fn geocode(&self, input: &str) -> Match {
        let spaced = normalize_input_keep_spaces(input);
        let n: String = spaced.chars().filter(|&c| c != ' ').collect();
        let idx = &self.index;
        let mut m = Match {
            input: input.to_string(),
            level: Level::None,
            pref: None,
            county: None,
            city: None,
            ward: None,
            kyoto_st: None,
            oaza_cho: None,
            chome: None,
            koaza: None,
            lg_code: None,
            machiaza_id: None,
            rsdt_addr_flg: None,
            lon: None,
            lat: None,
            coord_level: Level::None,
            rest: n.clone(),
            ambiguous: false,
        };

        // 1. 都道府県（正式名 → 「都府県」を省いた名前の順）
        let mut pref_idx: Option<usize> = None;
        let mut rest: &str = &n;
        if let Some((i, p)) = idx
            .prefs
            .iter()
            .enumerate()
            .find(|(_, p)| !p.norm.is_empty() && n.starts_with(&p.norm))
        {
            pref_idx = Some(i);
            rest = &n[p.norm.len()..];
        } else {
            for (i, p) in idx.prefs.iter().enumerate() {
                if let Some(short) = strip_pref_suffix(&p.norm) {
                    if n.starts_with(short)
                        && self.find_city(&n[short.len()..], Some(i)).0.is_some()
                    {
                        pref_idx = Some(i);
                        rest = &n[short.len()..];
                        break;
                    }
                }
            }
        }

        // 2. 市区町村
        let (city_idx, consumed, ambiguous) = self.find_city(rest, pref_idx);
        if let Some(ci) = city_idx {
            let c = &idx.cities[ci];
            pref_idx = Some(c.pref);
            rest = &rest[consumed..];
            m.ambiguous = ambiguous;
            m.level = Level::City;
            m.county = (!c.county.is_empty()).then(|| c.county.clone());
            m.city = Some(c.city.clone());
            m.ward = (!c.ward.is_empty()).then(|| c.ward.clone());
            m.lg_code = Some(c.lg_code.clone());
            if let Some((lon, lat)) = c.pos {
                (m.lon, m.lat, m.coord_level) = (Some(lon), Some(lat), Level::City);
            }

            // 3. 町字
            let towns = &idx.towns[c.towns.0..c.towns.1];
            // 町字の名前がない村（町字ID 0000000 だけを持つ）は、その町字にする
            let found = Self::find_town(towns, rest)
                .or_else(|| towns.iter().position(|t| t.norm.is_empty()).map(|i| (i, 0)));
            if let Some((ti, used)) = found {
                let t = &idx.towns[c.towns.0 + ti];
                rest = &rest[used..];
                m.level = Level::Machiaza;
                let opt = |s: &String| (!s.is_empty()).then(|| s.clone());
                m.kyoto_st = opt(&t.kyoto_st);
                m.oaza_cho = opt(&t.oaza_cho);
                m.chome = opt(&t.chome);
                m.koaza = opt(&t.koaza);
                m.machiaza_id = Some(t.machiaza_id.clone());
                m.rsdt_addr_flg = Some(t.rsdt_addr_flg);
                if let Some((lon, lat)) = t.pos {
                    (m.lon, m.lat, m.coord_level) = (Some(lon), Some(lat), Level::Machiaza);
                }
            }
        }

        if let Some(pi) = pref_idx {
            let p = &idx.prefs[pi];
            m.pref = Some(p.name.clone());
            if m.level == Level::None {
                m.level = Level::Pref;
                m.lg_code = Some(p.lg_code.clone());
            }
            if m.coord_level == Level::None {
                if let Some((lon, lat)) = p.pos {
                    (m.lon, m.lat, m.coord_level) = (Some(lon), Some(lat), Level::Pref);
                }
            }
        }
        m.rest = skip_non_space(&spaced, n.len() - rest.len())
            .trim_start_matches([' ', '-'])
            .to_string();
        m
    }

    /// 市区町村を探す。(添字, 消費した長さ, 同じ長さの候補が複数あったか)
    fn find_city(&self, s: &str, pref: Option<usize>) -> (Option<usize>, usize, bool) {
        let mut best: Option<(usize, usize)> = None;
        let mut ties = 0;
        for (i, c) in self.index.cities.iter().enumerate() {
            if pref.is_some_and(|p| p != c.pref) {
                continue;
            }
            let len = Self::city_prefix_len(c, s);
            if len == 0 {
                continue;
            }
            match best {
                Some((_, l)) if len < l => {}
                Some((_, l)) if len == l => ties += 1,
                _ => {
                    best = Some((i, len));
                    ties = 0;
                }
            }
        }
        match best {
            Some((i, l)) => (Some(i), l, ties > 0),
            None => (None, 0, false),
        }
    }

    fn city_prefix_len(c: &City, s: &str) -> usize {
        [&c.norm, &c.norm_no_county]
            .into_iter()
            .filter(|k| !k.is_empty() && s.starts_with(k.as_str()))
            .map(|k| k.len())
            .max()
            .unwrap_or(0)
    }

    /// 町字を探す。(町字の添字, 消費した長さ)
    fn find_town(towns: &[Town], s: &str) -> Option<(usize, usize)> {
        let mut best: Option<(usize, usize)> = None;
        for (i, t) in towns.iter().enumerate() {
            let k = t.norm.as_str();
            if k.is_empty() {
                continue;
            }
            let used = if s.starts_with(k) {
                Some(k.len())
            } else if let Some(base) = k.strip_suffix('@') {
                // 「3丁目」が「3-」「3丁」や末尾の「3」で書かれた場合
                s.strip_prefix(base).and_then(|after| {
                    if after.is_empty() || after.starts_with('-') {
                        Some(base.len())
                    } else if after.starts_with('丁') {
                        Some(base.len() + '丁'.len_utf8())
                    } else {
                        None
                    }
                })
            } else {
                None
            };
            if let Some(u) = used {
                // 長く一致した方を優先。同じなら住居表示の町字を優先
                let better = match best {
                    None => true,
                    Some((bi, bu)) => {
                        u > bu || (u == bu && t.rsdt_addr_flg > towns[bi].rsdt_addr_flg)
                    }
                };
                if better {
                    best = Some((i, u));
                }
            }
        }
        best
    }
}
