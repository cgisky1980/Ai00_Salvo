# 🚀 Ai00_Salvo

> **One binary replaces Nginx + Script Engine + Admin Panel.**  
> Built in pure Rust, extreme performance, zero-downtime hot reload, built-in JavaScript sandbox.

<p align="center">
  <strong>⚡ Reverse Proxy&nbsp;|&nbsp;🔐 Auto HTTPS&nbsp;|&nbsp;📦 Virtual Hosts&nbsp;|&nbsp;🖥️ Process Manager&nbsp;|&nbsp;📊 System Monitor&nbsp;|&nbsp;🛡️ RBAC</strong>
</p>

<p align="center">
  <a href="README_zh-CN.md">🇨🇳 中文</a>&nbsp;|&nbsp;
  <a href="README_ja.md">🇯🇵 日本語</a>&nbsp;|&nbsp;
  <a href="README_ko.md">🇰🇷 한국어</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT">
  <img src="https://img.shields.io/badge/price-FREE%20FOREVER-brightgreen.svg" alt="Free Forever">
  <img src="https://img.shields.io/badge/open%20source-forever-success.svg" alt="Open Source Forever">
  <img src="https://img.shields.io/badge/memory-safe%20by%20Rust-ff69b4.svg" alt="Memory Safe">
  <img src="https://img.shields.io/badge/binary-~10MB-lightgrey.svg" alt="Tiny Binary">
  <img src="https://img.shields.io/badge/concurrency-10K%2B-orange.svg" alt="10K+ Concurrency">
</p>

---

## 🎯 Forever Free & Open Source

**Ai00_Salvo is permanently free and open source under the MIT license.** No paid tiers, no enterprise editions, no feature gates. Everything you see is everything you get — forever. We believe infrastructure software should be free.

---

## 🛡️ Security by Design — Belt and Suspenders

> Ai00_Salvo is built with a **security-first philosophy**. Unlike traditional web servers that require dozens of third-party modules and manual hardening, Ai00_Salvo comes **hardened out of the box**.

| 🔒 Feature | ✅ What Ai00_Salvo Does |
|------------|--------------------------|
| **No Default Credentials** | Auto-generates random admin password on first run — no `admin/admin` |
| **JWT Hardening** | Auto-detects weak secrets, replaces with cryptographically strong random keys |
| **CORS Whitelist** | Whitelist mode by default — only localhost, no `Access-Control-Allow-Origin: *` |
| **Registration Locked** | User registration endpoint disabled by default — only admin can create accounts |
| **bcrypt Passwords** | All passwords hashed with bcrypt — never stored in plaintext |
| **Token Blacklist** | JWT tokens invalidated on logout, auto-expired with periodic cleanup |
| **Script Sandbox** | JS engine fully isolated — memory limits, execution timeout, path traversal protection, shell disabled |
| **Upload Protection** | File type whitelist + size limits — can't upload `.php` to a static site |
| **Memory Safety** | Pure Rust — no buffer overflows, no use-after-free, no null pointer derefs |
| **Dependency-Free** | Single ~10MB binary — no runtime, no shared libs, attack surface minimized |

> **Traditional Nginx requires:** ModSecurity, fail2ban, rate limiting, CSP headers, CORS config, TLS hardening, and constant patching. **Ai00_Salvo does all of this by default.**

---

## 💡 Why Ai00_Salvo?

| Traditional Stack | Ai00_Salvo |
|-------------------|-------------|
| Nginx + Node.js + Python + Panel | **One binary, zero dependencies** |
| Edit config → reload → drop connections | **TLS hot reload, zero-downtime cert updates** |
| Write Lua / njs scripts | **Standard JavaScript, annotations, bytecode, ES modules** |
| Manual Let's Encrypt setup | **ACME auto-issue + auto-renew, hands-free** |
| Multiple systems glued together | **Unified panel, manage everything in one place** |

---

## ✨ Core Features

```
┌─────────────────────────────────────────────────────────────────┐
│                  Ai00_Salvo Admin Panel (:8088)                  │
│  ┌─────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌───────┐  │
│  │  Users  │ │  VHosts  │ │Processes │ │  Files   │ │Monitor│  │
│  │JWT/RBAC │ │ CRUD     │ │Start/Stop│ │Browse/Edit│ │CPU/Mem│  │
│  └─────────┘ └──────────┘ └──────────┘ └──────────┘ └───────┘  │
├─────────────────────────────────────────────────────────────────┤
│                   VHost Gateway (:80 / :443)                     │
│  ┌────────────┐  ┌──────────────┐  ┌─────────────────────────┐  │
│  │Static Files│  │Reverse Proxy │  │  JS Script API           │  │
│  │ serve dir  │  │ HTTP/WS Proxy│  │Annotated / HotReload / BC│  │
│  └────────────┘  └──────────────┘  └─────────────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
```

### 🔐 Auto HTTPS (Let's Encrypt)

```toml
# config/vhosts/mysite.toml
[[ssl]]
domains = ["example.com", "www.example.com"]
provider = "acme"
acme_email = "admin@example.com"
```

ACME auto-issue, auto-renew, SNI multi-domain — HTTPS from startup, zero manual steps.

### 🧩 JavaScript Script Engine

Write a `.ais` file and it becomes an API endpoint automatically:

```javascript
/**
 * @title User Query
 * @route GET /api/user/:id
 * @param id path "User ID"
 * @constraint id minLen 1 maxLen 32
 * @response 200 {Object} User info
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

- **Annotation-driven**: `@param` `@constraint` `@response` auto-generate OpenAPI docs
- **Bytecode compilation**: `.ais` → `.aise` cached, sub-second startup
- **Hot reload**: Changes take effect instantly, no restart needed
- **Sandbox security**: Memory limits, execution timeout, path traversal protection, shell disabled

### 📊 Built-in Monitoring

WebSocket real-time CPU, memory, disk, network metrics — no Prometheus + Grafana needed.

### 🖥️ Process Manager

Start/stop background processes from the panel, auto-capture stdout/stderr logs. Ideal for managing Python services, Node apps, etc.

---

## 🏗️ Tech Stack

| Layer | Technology |
|-------|-----------|
| Web Framework | Salvo 0.93 (Rust async framework) |
| Async Runtime | Tokio |
| TLS | rustls + rcgen + instant-acme |
| JS Engine | rquickjs (QuickJS bindings) |
| Storage | SQLite (rusqlite) |
| Auth | JWT + bcrypt + RBAC |
| Logging | tracing structured logging + rotation |
| System Monitor | sysinfo |

---

## 🚀 Quick Start

### Prerequisites

- Rust 1.85+
- Linux / macOS / Windows

### Build & Run

```bash
git clone https://github.com/cgisky1980/Ai00_Salvo.git
cd Ai00_Salvo

# Build
cargo build --release -p ai00-salvo

# Run
./target/release/ai00-salvo
```

On first startup, a random admin password is generated and printed to logs:

```
WARN  No admin password configured. Generated random password: a1b2c3d4-...
```

### Access the Panel

Open `http://localhost:8088` in your browser, login with `admin` and the password from logs.

### Create Your First Site

Create `hello.toml` in `config/vhosts/`:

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

Visit `http://hello.localhost:8080` to see your page.

### Create a Reverse Proxy

```toml
name = "api-proxy"
[[domains]]
domain = "api.localhost"
port = 8080

[proxy]
upstream = "http://127.0.0.1:3000"
```

### Enable HTTPS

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

## 📁 Project Structure

```
Ai00_Salvo/
├── config/
│   ├── server.toml          # Main configuration
│   ├── rbac.toml            # RBAC configuration
│   └── vhosts/              # Virtual host configs
│       └── *.toml
├── sites/                   # Static site files
├── ssl/                     # Certificate storage
├── plugins/                 # JavaScript plugins
├── logs/                    # Log files
└── crates/
    ├── ai00-salvo/          # Main server + admin panel
    ├── ai00-auth/           # Auth microservice
    ├── ai00-script/         # JavaScript engine
    └── ai00-shared/         # Shared types
```

---

## 🔒 Security

- Auto-generates **random admin password** on first run — no default credentials
- JWT weak secret **auto-detection and replacement**
- CORS **whitelist mode**, default localhost only
- Registration endpoint **disabled by default**
- Password **bcrypt** hashing
- Token **blacklist + auto-expiry cleanup**
- Script **sandbox isolation** (memory limit, timeout, path traversal protection)
- File upload **type whitelist + size limits**

---

## 📈 Performance

- Pure Rust, zero GC pauses
- Full async I/O, 10K+ concurrent connections on a single machine
- HTTP proxy **connection pool reuse**, reduced handshake overhead
- Script engine **LRU Actor pool**, 128 concurrent limit
- Bytecode compilation cache, no repeated script parsing

---

## 🗺️ Roadmap

- [ ] Multi-node cluster management
- [ ] Docker container management integration
- [ ] WebSocket protocol script support
- [ ] Plugin marketplace
- [ ] Grafana metrics export

---

## 📄 License

**MIT License** — Ai00_Salvo is permanently free and open source. No paid tiers, no enterprise editions, no feature gates. Every feature is free for everyone, forever.

Copyright © 2025 Ai00_Salvo Contributors