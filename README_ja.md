# 🚀 Ai00_Salvo

> **一つのバイナリで Nginx + スクリプトエンジン + 管理パネルを置き換え。**  
> 純粋な Rust で構築、最高のパフォーマンス、ゼロダウンタイムのホットリロード、JavaScript サンドボックス内蔵。

<p align="center">
  <strong>⚡ リバースプロキシ&nbsp;|&nbsp;🔐 自動 HTTPS&nbsp;|&nbsp;📦 バーチャルホスト&nbsp;|&nbsp;🖥️ プロセス管理&nbsp;|&nbsp;📊 システム監視&nbsp;|&nbsp;🛡️ RBAC</strong>
</p>

<p align="center">
  <a href="README.md">🇺🇸 English</a>&nbsp;|&nbsp;
  <a href="README_zh-CN.md">🇨🇳 中文</a>&nbsp;|&nbsp;
  <a href="README_ko.md">🇰🇷 한국어</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT">
  <img src="https://img.shields.io/badge/price-%E6%B0%B8%E9%81%A0%E7%84%A1%E6%96%99-brightgreen.svg" alt="永久無料">
  <img src="https://img.shields.io/badge/%E3%82%AA%E3%83%BC%E3%83%97%E3%83%B3%E3%82%BD%E3%83%BC%E3%82%B9-%E6%B0%B8%E9%81%A0-success.svg" alt="永久オープンソース">
</p>

---

## 🎯 永久無料 · 永久オープンソース

**Ai00_Salvo は MIT ライセンスの下、永久に無料でオープンソースです。** 有料版、エンタープライズ版、機能制限は一切ありません。見えるものがすべてであり、それは永遠に変わりません。私たちはインフラソフトウェアは自由であるべきだと信じています。

---

## 💡 なぜ Ai00_Salvo なのか？

| 従来の構成 | Ai00_Salvo |
|-----------|-------------|
| Nginx + Node.js + Python + パネル | **一つのバイナリ、依存ゼロ** |
| 設定変更 → reload → 接続切断 | **TLS ホットリロード、ゼロダウンタイム証明書更新** |
| Lua / njs スクリプト | **標準 JavaScript、アノテーション、バイトコード、ES モジュール** |
| Let's Encrypt 手動設定 | **ACME 自動発行 + 自動更新、手間ゼロ** |
| 複数システムの寄せ集め | **統合パネル、すべてを一括管理** |

---

## ✨ 主な機能

```
┌─────────────────────────────────────────────────────────────────┐
│                  Ai00_Salvo 管理パネル (:8088)                    │
│  ┌─────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌───────┐  │
│  │ユーザー │ │ VHost    │ │プロセス  │ │ファイル  │ │監視   │  │
│  │JWT/RBAC │ │ CRUD     │ │開始/停止 │ │閲覧/編集 │ │CPU/Mem│  │
│  └─────────┘ └──────────┘ └──────────┘ └──────────┘ └───────┘  │
├─────────────────────────────────────────────────────────────────┤
│                   VHost ゲートウェイ (:80 / :443)                 │
│  ┌────────────┐  ┌──────────────┐  ┌─────────────────────────┐  │
│  │静的ファイル│  │逆プロキシ    │  │  JS スクリプト API       │  │
│  │ serve dir  │  │ HTTP/WS 代理 │  │アノテーション/ホットリロード/BC│  │
│  └────────────┘  └──────────────┘  └─────────────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
```

### 🔐 自動 HTTPS（Let's Encrypt）

```toml
# config/vhosts/mysite.toml
[[ssl]]
domains = ["example.com", "www.example.com"]
provider = "acme"
acme_email = "admin@example.com"
```

ACME 自動発行、自動更新、SNI マルチドメイン — 起動するだけで HTTPS、手動操作不要。

### 🧩 JavaScript スクリプトエンジン

`.ais` ファイルを書くだけで、自動的に API エンドポイントになります：

```javascript
/**
 * @title ユーザー検索
 * @route GET /api/user/:id
 * @param id path "ユーザーID"
 * @constraint id minLen 1 maxLen 32
 * @response 200 {Object} ユーザー情報
 */
export default async function(ai00) {
    const id = ai00.req.params.id;
    const rows = await ai00.call("db.query", JSON.stringify({
        sql: "SELECT name, email FROM users WHERE id = ?",
        params: [id]
    }));
    return ai00.res.json(rows[0] || { error: "not found" });
}
```

- **アノテーション駆動**: `@param` `@constraint` `@response` が OpenAPI ドキュメントを自動生成
- **バイトコードコンパイル**: `.ais` → `.aise` キャッシュ、起動は一瞬
- **ホットリロード**: 変更は即座に反映、再起動不要
- **サンドボックスセキュリティ**: メモリ制限、実行タイムアウト、パストラバーサル保護、シェル無効

### 📊 内蔵モニタリング

WebSocket で CPU、メモリ、ディスク、ネットワークをリアルタイム表示 — Prometheus + Grafana 不要。

### 🖥️ プロセスマネージャー

パネルからバックグラウンドプロセスを開始/停止、stdout/stderr ログを自動キャプチャ。Python サービスや Node アプリの管理に最適。

---

## 🏗️ 技術スタック

| レイヤー | 技術 |
|---------|------|
| Web フレームワーク | Salvo 0.93（Rust 非同期フレームワーク） |
| 非同期ランタイム | Tokio |
| TLS | rustls + rcgen + instant-acme |
| JS エンジン | rquickjs（QuickJS バインディング） |
| ストレージ | SQLite（rusqlite） |
| 認証 | JWT + bcrypt + RBAC |
| ログ | tracing 構造化ログ + ローテーション |
| システム監視 | sysinfo |

---

## 🚀 クイックスタート

### 前提条件

- Rust 1.85+
- Linux / macOS / Windows

### ビルドと実行

```bash
git clone https://github.com/cgisky1980/Ai00_Salvo.git
cd Ai00_Salvo

# ビルド
cargo build --release -p ai00-salvo

# 実行
./target/release/ai00-salvo
```

初回起動時に管理者パスワードが自動生成され、ログに表示されます：

```
WARN  No admin password configured. Generated random password: a1b2c3d4-...
```

### パネルにアクセス

ブラウザで `http://localhost:8088` を開き、`admin` とログのパスワードでログイン。

### 最初のサイトを作成

`config/vhosts/` に `hello.toml` を作成：

```toml
name = "hello"
[[domains]]
domain = "hello.localhost"
port = 8080

[static]
root = "./sites/hello"
```

```bash
mkdir -p sites/hello
echo '<h1>Hello World</h1>' > sites/hello/index.html
```

`http://hello.localhost:8080` にアクセスしてページを確認。

### リバースプロキシの作成

```toml
name = "api-proxy"
[[domains]]
domain = "api.localhost"
port = 8080

[proxy]
upstream = "http://127.0.0.1:3000"
```

### HTTPS の有効化

```toml
name = "secure-site"
[[domains]]
domain = "secure.example.com"
port = 443

[static]
root = "./sites/secure"

[[ssl]]
domains = ["secure.example.com"]
provider = "acme"
acme_email = "admin@example.com"
```

---

## 📁 プロジェクト構造

```
Ai00_Salvo/
├── config/
│   ├── server.toml          # メイン設定
│   ├── rbac.toml            # RBAC 設定
│   └── vhosts/              # バーチャルホスト設定
│       └── *.toml
├── sites/                   # 静的サイトファイル
├── ssl/                     # 証明書ストレージ
├── plugins/                 # JavaScript プラグイン
├── logs/                    # ログディレクトリ
└── crates/
    ├── ai00-salvo/          # メインサーバー + 管理パネル
    ├── ai00-auth/           # 認証マイクロサービス
    ├── ai00-script/         # JavaScript エンジン
    └── ai00-shared/         # 共有型
```

---

## 🔒 セキュリティ

- 初回起動時に**ランダムな管理者パスワードを自動生成** — デフォルト認証情報なし
- JWT 弱い秘密鍵の**自動検出と置換**
- CORS **ホワイトリストモード**、デフォルトは localhost のみ
- 登録エンドポイントは**デフォルトで無効**
- パスワードは **bcrypt** でハッシュ化
- トークン**ブラックリスト + 自動期限切れクリーンアップ**
- スクリプト**サンドボックス分離**（メモリ制限、タイムアウト、パストラバーサル保護）
- ファイルアップロード**タイプホワイトリスト + サイズ制限**

---

## 📈 パフォーマンス

- 純粋な Rust 実装、GC ポーズゼロ
- 完全非同期 I/O、単一マシンで 10K+ 同時接続
- HTTP プロキシ**接続プール再利用**、ハンドシェイクオーバーヘッド削減
- スクリプトエンジン **LRU Actor プール**、128 同時実行上限
- バイトコードコンパイルキャッシュ、スクリプトの再解析なし

---

## 🗺️ ロードマップ

- [ ] マルチノードクラスタ管理
- [ ] Docker コンテナ管理統合
- [ ] WebSocket プロトコルスクリプトサポート
- [ ] プラグインマーケットプレイス
- [ ] Grafana メトリクスエクスポート

---

## 📄 ライセンス

**MIT License** — Ai00_Salvo は永久に無料でオープンソースです。有料版、エンタープライズ版、機能制限は一切ありません。すべての機能がすべてのユーザーに永久に無料で提供されます。

Copyright © 2025 Ai00_Salvo Contributors