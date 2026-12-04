use abr_geocoder::{index, Geocoder, Index};
use std::io::{BufRead, BufWriter, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "\
abrg-rs — アドレス・ベース・レジストリ（ABR）を使う住所ジオコーダ

使い方:
  abrg-rs build -o <索引ファイル> <ABR の CSV・zip・フォルダ>...
  abrg-rs geocode -i <索引ファイル> [--format json|ndjson|tsv] [住所...]
      住所を省くと標準入力から1行ずつ読みます
  abrg-rs normalize [住所...]
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("build") => build(&args[1..]),
        Some("geocode") => geocode(&args[1..]),
        Some("normalize") => {
            for a in &args[1..] {
                println!("{}", abr_geocoder::normalize::normalize_input(a));
            }
            Ok(())
        }
        Some("-V" | "--version") => {
            println!("abrg-rs {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        _ => {
            eprint!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("エラー: {e}");
            ExitCode::FAILURE
        }
    }
}

fn build(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let mut out: Option<PathBuf> = None;
    let mut inputs = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" | "--output" => out = it.next().map(PathBuf::from),
            _ => inputs.push(PathBuf::from(a)),
        }
    }
    let out = out.ok_or("-o <索引ファイル> を指定してください")?;
    if inputs.is_empty() {
        return Err("ABR の CSV・zip・フォルダを指定してください".into());
    }
    let t = Instant::now();
    let sources = index::collect_sources(&inputs)?;
    let idx = Index::build(&sources)?;
    idx.save(&out)?;
    let size = std::fs::metadata(&out)?.len();
    eprintln!(
        "{} 都道府県, {} 市区町村, {} 町字 → {}（{:.1} MB, {:.1} 秒）",
        idx.prefs.len(),
        idx.cities.len(),
        idx.towns.len(),
        out.display(),
        size as f64 / 1e6,
        t.elapsed().as_secs_f64()
    );
    Ok(())
}

fn geocode(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let mut idx_path: Option<PathBuf> = None;
    let mut format = "ndjson".to_string();
    let mut addrs = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-i" | "--index" => idx_path = it.next().map(PathBuf::from),
            "-f" | "--format" => format = it.next().cloned().unwrap_or_default(),
            _ => addrs.push(a.clone()),
        }
    }
    let idx_path = idx_path.ok_or("-i <索引ファイル> を指定してください")?;
    let g = Geocoder::new(Index::load(&idx_path)?);
    let stdout = std::io::stdout();
    let mut w = BufWriter::new(stdout.lock());
    if format == "tsv" {
        writeln!(w, "input\tlevel\tpref\tcounty\tcity\tward\toaza_cho\tchome\tkoaza\tlg_code\tmachiaza_id\tlon\tlat\trest")?;
    }
    let mut all = Vec::new();
    let mut emit = |addr: &str, w: &mut BufWriter<_>| -> Result<(), Box<dyn std::error::Error>> {
        let m = g.geocode(addr);
        match format.as_str() {
            "json" => all.push(m),
            "tsv" => {
                let o = |s: &Option<String>| s.clone().unwrap_or_default();
                let f = |v: Option<f64>| v.map(|x| x.to_string()).unwrap_or_default();
                writeln!(
                    w,
                    "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                    m.input,
                    serde_json::to_value(m.level)?.as_str().unwrap_or(""),
                    o(&m.pref),
                    o(&m.county),
                    o(&m.city),
                    o(&m.ward),
                    o(&m.oaza_cho),
                    o(&m.chome),
                    o(&m.koaza),
                    o(&m.lg_code),
                    o(&m.machiaza_id),
                    f(m.lon),
                    f(m.lat),
                    m.rest
                )?;
            }
            _ => writeln!(w, "{}", serde_json::to_string(&m)?)?,
        }
        Ok(())
    };
    if addrs.is_empty() {
        for line in std::io::stdin().lock().lines() {
            let line = line?;
            if !line.trim().is_empty() {
                emit(line.trim(), &mut w)?;
            }
        }
    } else {
        for a in &addrs {
            emit(a, &mut w)?;
        }
    }
    if format == "json" {
        writeln!(w, "{}", serde_json::to_string_pretty(&all)?)?;
    }
    Ok(())
}
