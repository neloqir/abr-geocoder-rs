//! 住所文字列の正規化。
//!
//! デジタル庁の公式 abr-geocoder（Go 版 abrg, MIT License）の正規化処理
//! （`transform.TextForDB` と入力用の手順）を移植したものです。
//! 公式版がキャッシュに保存する `normalized_address` と同じ結果になることを
//! テストで確かめています。

use std::collections::HashMap;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

/// Go の `strings.NewReplacer` と同じ規則の置換表
/// （各位置で、引数の順に最初に一致した組を使う）。
struct Replacer {
    by_first: HashMap<char, Vec<(String, String)>>,
}

impl Replacer {
    fn new(pairs: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut by_first: HashMap<char, Vec<(String, String)>> = HashMap::new();
        for (from, to) in pairs {
            if let Some(c) = from.chars().next() {
                by_first.entry(c).or_default().push((from, to));
            }
        }
        Self { by_first }
    }

    fn replace(&self, s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut i = 0;
        while i < s.len() {
            let c = s[i..].chars().next().expect("in bounds");
            if let Some(cands) = self.by_first.get(&c) {
                if let Some((from, to)) = cands
                    .iter()
                    .find(|(from, _)| s[i..].starts_with(from.as_str()))
                {
                    out.push_str(to);
                    i += from.len();
                    continue;
                }
            }
            out.push(c);
            i += c.len_utf8();
        }
        out
    }
}

const SPECIAL_CHARS_TSV: &str = include_str!("../data/special_chars.tsv");

fn special_chars() -> &'static Replacer {
    static R: OnceLock<Replacer> = OnceLock::new();
    R.get_or_init(|| {
        Replacer::new(SPECIAL_CHARS_TSV.lines().filter_map(|line| {
            let line = line.trim_end_matches('\r');
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let mut f = line.split('\t');
            Some((f.next()?.to_string(), f.next()?.to_string()))
        }))
    })
}

/// 表記の異なる特殊な文字を標準の文字に置き換える（`StandardizeSpecialChars`）。
pub fn standardize_special_chars(s: &str) -> String {
    special_chars().replace(s)
}

fn is_default_ignorable(c: char) -> bool {
    matches!(c as u32,
        0x00AD | 0x034F | 0x061C | 0x115F..=0x1160 | 0x17B4..=0x17B5 | 0x180B..=0x180F
        | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0x3164 | 0xFE00..=0xFE0F
        | 0xFEFF | 0xFFA0 | 0xFFF0..=0xFFF8 | 0x1BCA0..=0x1BCA3 | 0x1D173..=0x1D17A
        | 0xE0000..=0xE0FFF)
}

/// 書式制御文字・異体字セレクタなどを取り除く（`RemoveDefaultIgnorable`）。
pub fn remove_default_ignorable(s: &str) -> String {
    s.chars().filter(|&c| !is_default_ignorable(c)).collect()
}

/// 各種ダッシュを `-` に、数字に挟まれた長音記号を `-` にする（`NormalizeDashes`）。
pub fn normalize_dashes(s: &str) -> String {
    let replaced: String = s
        .chars()
        .map(|c| match c {
            '‐' | '‑' | '‒' | '–' | '—' | '―' | '−' | '─' | '━' | '➖' | '﹣' | '－' | '⁻'
            | '₋' | '⁃' | '〜' | '〰' => '-',
            other => other,
        })
        .collect();
    if !replaced.contains('ー') {
        return replaced;
    }
    // ([\d０-９])ー([\d０-９]) を変化がなくなるまで置き換える
    let is_digit = |c: char| c.is_ascii_digit() || ('０'..='９').contains(&c);
    let mut chars: Vec<char> = replaced.chars().collect();
    loop {
        let mut changed = false;
        let mut i = 1;
        while i + 1 < chars.len() {
            if chars[i] == 'ー' && is_digit(chars[i - 1]) && is_digit(chars[i + 1]) {
                chars[i] = '-';
                changed = true;
                i += 2; // 正規表現の置換と同じく重ならないように進む
            } else {
                i += 1;
            }
        }
        if !changed {
            break;
        }
    }
    chars.into_iter().collect()
}

/// 連続する空白を1つにし、前後の空白を取り除く（`NormalizeSpaces`）。
pub fn normalize_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_space = true;
    for c in s.chars() {
        if c.is_whitespace() {
            in_space = true;
        } else {
            if in_space && !out.is_empty() {
                out.push(' ');
            }
            out.push(c);
            in_space = false;
        }
    }
    out
}

/// ひらがなをカタカナにする。
pub fn hiragana_to_katakana(s: &str) -> String {
    s.chars()
        .map(|c| match c as u32 {
            0x3041..=0x3096 | 0x309D..=0x309F => char::from_u32(c as u32 + 0x60).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// 漢数字（大字を含む）か。
pub fn is_kanji_numeral(c: char) -> bool {
    matches!(
        c,
        '一' | '二'
            | '三'
            | '四'
            | '五'
            | '六'
            | '七'
            | '八'
            | '九'
            | '十'
            | '〇'
            | '零'
            | '百'
            | '千'
            | '壱'
            | '弐'
            | '参'
            | '肆'
            | '伍'
            | '陸'
            | '漆'
            | '捌'
            | '玖'
            | '拾'
    )
}

fn is_address_number(c: char) -> bool {
    c.is_ascii_digit() || ('０'..='９').contains(&c) || is_kanji_numeral(c)
}

/// 「大字」「小字」と、数字の後ろ以外の「字」を取り除く（`RemoveOazaAza`）。
pub fn remove_oaza_aza(s: &str) -> String {
    if !s.contains('字') {
        return s.to_string();
    }
    let s = s.replace("大字", "").replace("小字", "");
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        if c == '字' && (i == 0 || !is_address_number(chars[i - 1])) {
            continue;
        }
        out.push(c);
    }
    out
}

fn formal_kanji(c: char) -> char {
    match c {
        '壱' => '一',
        '弐' => '二',
        '参' => '三',
        '肆' => '四',
        '伍' => '五',
        '陸' => '六',
        '漆' => '七',
        '捌' => '八',
        '玖' => '九',
        '拾' => '十',
        other => other,
    }
}

fn kanji_digit(c: char) -> Option<i64> {
    Some(match c {
        '一' => 1,
        '二' => 2,
        '三' => 3,
        '四' => 4,
        '五' => 5,
        '六' => 6,
        '七' => 7,
        '八' => 8,
        '九' => 9,
        '零' | '〇' => 0,
        _ => return None,
    })
}

fn kanji_multiplier(c: char) -> Option<i64> {
    Some(match c {
        '億' => 100_000_000,
        '万' => 10_000,
        '千' => 1000,
        '百' => 100,
        '十' => 10,
        _ => return None,
    })
}

fn is_segment_char(c: char) -> bool {
    kanji_digit(c).is_some() || kanji_multiplier(c).is_some()
}

fn position_structure_start(r: &[char], start: usize) -> bool {
    if kanji_digit(r[start]).is_some() {
        return start + 1 < r.len() && kanji_multiplier(r[start + 1]).is_some();
    }
    kanji_multiplier(r[start]).is_some()
}

/// 位取りのある漢数字を評価する（`evalKanjiNumber`）。(値, 消費した文字数)
fn eval_kanji_number(r: &[char], start: usize) -> (i64, usize) {
    if start >= r.len() || !position_structure_start(r, start) {
        return (0, 0);
    }
    let (mut result, mut current) = (0i64, 0i64);
    let mut last_was_mult = false;
    let mut last_mult = 0i64;
    let mut was_chain = false;
    for i in start..r.len() {
        let c = r[i];
        if let Some(d) = kanji_digit(c) {
            if last_was_mult && i + 1 < r.len() && kanji_digit(r[i + 1]).is_some() {
                return (0, 0);
            }
            current = d;
            last_was_mult = false;
            was_chain = false;
        } else if let Some(m) = kanji_multiplier(c) {
            if was_chain && m < last_mult {
                return (result + current, i - start);
            }
            if (last_was_mult || current > 0) && last_mult > 0 && m > last_mult {
                result = (result + current) * m;
                current = 0;
                was_chain = true;
            } else {
                if current == 0 {
                    current = 1;
                }
                result += current * m;
                current = 0;
                was_chain = false;
            }
            last_was_mult = true;
            last_mult = m;
        } else {
            return (result + current, i - start);
        }
    }
    (result + current, r.len() - start)
}

fn runes_fallback(r: &[char]) -> String {
    let mut s = String::new();
    for &c in r {
        if let Some(d) = kanji_digit(c) {
            s.push_str(&d.to_string());
        } else if let Some(m) = kanji_multiplier(c) {
            s.push_str(&m.to_string());
        } else {
            s.push(c);
        }
    }
    s
}

fn convert_segment(seg: &[char]) -> String {
    // 「万」「億」だけの並びは数字として扱わない（公式版と同じ）
    if !seg.iter().any(|&c| is_kanji_numeral(c)) {
        return seg.iter().collect();
    }
    let (value, consumed) = eval_kanji_number(seg, 0);
    if consumed > 0 {
        let mut result = value;
        if consumed < seg.len() {
            let rest = convert_segment(&seg[consumed..]);
            match rest.parse::<i64>() {
                Ok(v) => result += v,
                Err(_) => return format!("{result}{rest}"),
            }
        }
        return result.to_string();
    }
    runes_fallback(seg)
}

/// 漢数字をアラビア数字にする（`KanjiToArabic`）。
pub fn kanji_to_arabic(s: &str) -> String {
    if !s.chars().any(is_kanji_numeral) {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().map(formal_kanji).collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if is_segment_char(chars[i]) {
            let start = i;
            while i < chars.len() && is_segment_char(chars[i]) {
                i += 1;
            }
            out.push_str(&convert_segment(&chars[start..i]));
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// 「数字＋丁目」を「数字＋@」にする（`ChomeToSymbol`）。
pub fn chome_to_symbol(s: &str) -> String {
    if !s.contains("丁目") {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '丁'
            && i + 1 < chars.len()
            && chars[i + 1] == '目'
            && i > 0
            && chars[i - 1].is_ascii_digit()
        {
            out.push('@');
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn kanji_part_to_arabic(part: &[char]) -> String {
    let (value, consumed) = eval_kanji_number(part, 0);
    if consumed == part.len() && consumed > 0 {
        value.to_string()
    } else {
        runes_fallback(part)
    }
}

/// 「数字の数字」「数字ノ数字」をハイフンにする（`kanjiNoToHyphen`、入力用）。
pub fn kanji_no_to_hyphen(s: &str) -> String {
    if !s.contains('の') && !s.contains('ノ') {
        return s.to_string();
    }
    let has_ascii_pair = {
        let c: Vec<char> = s.chars().collect();
        (1..c.len().saturating_sub(1)).any(|i| {
            matches!(c[i], 'の' | 'ノ') && c[i - 1].is_ascii_digit() && c[i + 1].is_ascii_digit()
        })
    };
    if !s.chars().any(is_kanji_numeral) && !has_ascii_pair {
        return s.to_string();
    }
    let mut chars: Vec<char> = s.chars().map(formal_kanji).collect();
    let is_k = |c: char| is_segment_char(c);
    loop {
        let mut changed = false;
        let mut out: Vec<char> = Vec::with_capacity(chars.len());
        let mut i = 0;
        while i < chars.len() {
            // 左側（漢数字列または数字列）を読む
            let start = i;
            let kanji_left = is_k(chars[i]);
            let digit_left = chars[i].is_ascii_digit();
            if kanji_left || digit_left {
                let mut j = i;
                while j < chars.len()
                    && (if kanji_left {
                        is_k(chars[j])
                    } else {
                        chars[j].is_ascii_digit()
                    })
                {
                    j += 1;
                }
                if j + 1 < chars.len() && matches!(chars[j], 'の' | 'ノ') {
                    let right_kanji = is_k(chars[j + 1]);
                    let right_digit = chars[j + 1].is_ascii_digit();
                    // 漢数字ノ漢数字 / 数字ノ漢数字 / 数字ノ数字（漢数字ノ数字は対象外）
                    if right_kanji || (right_digit && digit_left) {
                        let mut k = j + 1;
                        while k < chars.len()
                            && (if right_kanji {
                                is_k(chars[k])
                            } else {
                                chars[k].is_ascii_digit()
                            })
                        {
                            k += 1;
                        }
                        let left = kanji_part_to_arabic(&chars[start..j]);
                        let right = kanji_part_to_arabic(&chars[j + 1..k]);
                        out.extend(left.chars());
                        out.push('-');
                        out.extend(right.chars());
                        i = k;
                        changed = true;
                        continue;
                    }
                }
                out.extend_from_slice(&chars[start..j]);
                i = j;
                continue;
            }
            out.push(chars[i]);
            i += 1;
        }
        chars = out;
        if !changed {
            break;
        }
    }
    chars.into_iter().collect()
}

/// データベースの地名（町字・市区町村名など）の正規化（`TextForDB`）。
///
/// ```
/// use abr_geocoder::normalize::text_for_db;
/// assert_eq!(text_for_db("千代田区飯田橋三丁目"), "1000代田区飯田橋3@");
/// assert_eq!(text_for_db("渋谷区千駄ヶ谷4丁目"), "渋谷区1000駄ガ谷4@");
/// assert_eq!(text_for_db("西多摩郡瑞穂町大字箱根ケ崎"), "西多摩郡瑞穂町箱根ガ崎");
/// ```
pub fn text_for_db(s: &str) -> String {
    if s.is_empty() {
        return String::new();
    }
    let s = remove_default_ignorable(s);
    let s = standardize_special_chars(&s);
    let s: String = s.nfkc().collect();
    let s = normalize_dashes(&s);
    let s = remove_oaza_aza(&s);
    let s = hiragana_to_katakana(&s);
    let s = kanji_to_arabic(&s);
    let s = chome_to_symbol(&s);
    normalize_spaces(&s)
}

/// 入力された住所の正規化。
///
/// 公式版の入力用の手順（基本の正規化 → 大字・字の除去 → 「の」のハイフン化 →
/// カタカナ化 → 漢数字の変換 → 丁目の記号化）に従い、照合しやすいよう空白を除きます。
/// 空白を残したい場合は [`normalize_input_keep_spaces`] を使います。
///
/// ```
/// use abr_geocoder::normalize::normalize_input;
/// assert_eq!(normalize_input("東京都千代田区紀尾井町１－３"), "東京都1000代田区紀尾井町1-3");
/// assert_eq!(normalize_input("東京都 千代田区 飯田橋三丁目一の二"), "東京都1000代田区飯田橋3@1-2");
/// ```
pub fn normalize_input(s: &str) -> String {
    let s = remove_default_ignorable(s);
    let s = standardize_special_chars(&s);
    let s: String = s.nfkc().collect();
    let s = normalize_dashes(&s);
    let s = remove_oaza_aza(&s);
    let s = kanji_no_to_hyphen(&s);
    let s = hiragana_to_katakana(&s);
    let s = kanji_to_arabic(&s);
    let s = chome_to_symbol(&s);
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

/// [`normalize_input`] と同じだが、連続する空白を1つの半角空白にして残す。
/// 建物名などの区切りを保つために使います。
pub fn normalize_input_keep_spaces(s: &str) -> String {
    let s = remove_default_ignorable(s);
    let s = standardize_special_chars(&s);
    let s: String = s.nfkc().collect();
    let s = normalize_dashes(&s);
    let s = normalize_spaces(&s);
    // 空白をまたいで数字がつながらないよう、語ごとに処理する
    s.split(' ')
        .map(|w| {
            let w = remove_oaza_aza(w);
            let w = kanji_no_to_hyphen(&w);
            let w = hiragana_to_katakana(&w);
            let w = kanji_to_arabic(&w);
            chome_to_symbol(&w)
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kanji_numbers() {
        for (i, o) in [
            ("三", "3"),
            ("十", "10"),
            ("十二", "12"),
            ("二十", "20"),
            ("百二十三", "123"),
            ("千", "1000"),
            ("二千十", "2010"),
            ("一〇", "10"),
            ("三鷹", "3鷹"),
            ("八王子", "8王子"),
            ("参", "3"),
            ("九段", "9段"),
            ("八王子市万町", "8王子市万町"),
            ("三万", "30000"),
        ] {
            assert_eq!(kanji_to_arabic(i), o, "{i}");
        }
    }

    #[test]
    fn no_to_hyphen() {
        assert_eq!(kanji_no_to_hyphen("三の二"), "3-2");
        assert_eq!(kanji_no_to_hyphen("12の3"), "12-3");
        assert_eq!(kanji_no_to_hyphen("井の頭"), "井の頭");
    }

    #[test]
    fn dashes_and_spaces() {
        assert_eq!(normalize_dashes("1ー2ー3"), "1-2-3");
        assert_eq!(normalize_dashes("1－2"), "1-2");
        assert_eq!(normalize_spaces("  a　 b  "), "a b");
    }

    #[test]
    fn oaza_aza() {
        assert_eq!(remove_oaza_aza("大字箱根ケ崎"), "箱根ケ崎");
        assert_eq!(remove_oaza_aza("元町字上山"), "元町上山");
        assert_eq!(remove_oaza_aza("3字"), "3字");
    }
}
