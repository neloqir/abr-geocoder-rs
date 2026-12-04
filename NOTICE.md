# NOTICE

## abr-geocoder（デジタル庁）

住所の正規化の処理（`src/normalize.rs`）は、デジタル庁の [abr-geocoder](https://github.com/digital-go-jp/abr-geocoder)（Go 版 abrg）の処理を Rust に移植したものです。
`data/special_chars.tsv` は同リポジトリのファイルをそのまま使っています。

```
MIT License

Copyright (c) 2026 Digital Agency of Japan

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## アドレス・ベース・レジストリ（テスト用データ）

`tests/fixtures/` のデータは、アドレス・ベース・レジストリ（デジタル庁）の東京都分を加工して作成したものです。
アドレス・ベース・レジストリの利用条件はデータカタログのページを確認してください。
