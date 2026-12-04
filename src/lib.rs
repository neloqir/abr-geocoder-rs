//! # abr-geocoder-rs
//!
//! デジタル庁の「アドレス・ベース・レジストリ（ABR）」を使う、日本の住所のジオコーダです。
//! データベースサーバーを使わず、1つの索引ファイルと1つの実行ファイルだけで動きます。
//!
//! 住所の正規化は公式の abr-geocoder（Go 版, MIT License）を移植したもので、
//! 公式版が保存する正規化済みの地名 6,049 件すべてと同じ結果になることを確かめています。
//! 照合は町字（丁目・小字）までです。番地・号の照合はまだありません。
//!
//! ```no_run
//! use abr_geocoder::{Geocoder, Index};
//! let index = Index::load("abr.idx")?;
//! let g = Geocoder::new(index);
//! let m = g.geocode("東京都千代田区紀尾井町1-3");
//! println!("{:?} {:?} {:?}", m.level, m.lon, m.lat);
//! # Ok::<(), abr_geocoder::index::Error>(())
//! ```

pub mod geocode;
pub mod index;
pub mod normalize;

pub use geocode::{Geocoder, Level, Match};
pub use index::Index;
