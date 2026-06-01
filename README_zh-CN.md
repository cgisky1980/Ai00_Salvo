# 🚀 Ai00_Salvo

> **一个二进制文件，替代 Nginx + 脚本引擎 + 管理面板。**  
> 纯 Rust 打造，极致性能，零停机热重载，内置 JavaScript 沙箱。

<p align="center">
  <strong>⚡ 反向代理&nbsp;|&nbsp;🔐 自动 HTTPS&nbsp;|&nbsp;📦 虚拟主机&nbsp;|&nbsp;🖥️ 进程管理&nbsp;|&nbsp;📊 系统监控&nbsp;|&nbsp;🛡️ RBAC 权限</strong>
</p>

<p align="center">
  <a href="README.md">🇺🇸 English</a>&nbsp;|&nbsp;
  <a href="README_ja.md">🇯🇵 日本語</a>&nbsp;|&nbsp;
  <a href="README_ko.md">🇰🇷 한국어</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT">
  <img src="https://img.shields.io/badge/price-%E6%B0%B8%E4%B9%85%E5%85%8D%E8%B4%B9-brightgreen.svg" alt="永久免费">
  <img src="https://img.shields.io/badge/%E5%BC%80%E6%BA%90-%E6%B0%B8%E4%B9%85%E5%BC%80%E6%BA%90-success.svg" alt="永久开源">
  <img src="https://img.shields.io/badge/%E5%86%85%E5%AD%98%E5%AE%89%E5%85%A8-Rust%20%E4%BF%9D%E9%9A%9C-ff69b4.svg" alt="内存安全">
  <img src="https://img.shields.io/badge/%E4%BA%8C%E8%BF%9B%E5%88%B6-~10MB-lightgrey.svg" alt="小巧">
  <img src="https://img.shields.io/badge/%E5%B9%B6%E5%8F%91-1000000%2B-orange.svg" alt="百万级并发">
</p>

---

## 🎯 永久开源 · 永久免费

**Ai00_Salvo 采用 MIT 协议，永久开源免费。** 没有付费版本，没有企业版，没有功能阉割。所见即所得，永久如此。我们坚信基础软件应该是自由的。

---

## 🛡️ 安全设计 — 默认即安全

> Ai00_Salvo 以**安全优先**为设计理念。传统 Web 服务器需要数十个第三方模块和手动加固，而 Ai00_Salvo **开箱即安全**。

| 🔒 安全特性 | ✅ Ai00_Salvo 的做法 |
|------------|--------------------|
| **无默认凭据** | 首次启动自动生成随机管理员密码 — 绝不 `admin/admin` |
| **JWT 加固** | 自动检测弱密钥，替换为强随机密钥 |
| **CORS 白名单** | 默认白名单模式 — 仅允许 localhost，拒绝 `Access-Control-Allow-Origin: *` |
| **注册锁定** | 注册接口默认关闭 — 仅管理员可创建账户 |
| **bcrypt 加密** | 所有密码 bcrypt 哈希存储 — 绝不明文 |
| **令牌黑名单** | JWT 登出即失效，自动过期清理 |
| **脚本沙箱** | JS 引擎完全隔离 — 内存限制、执行超时、路径遍历保护、Shell 禁用 |
| **上传保护** | 文件类型白名单 + 大小限制 — 无法上传 `.php` 到静态站点 |
| **内存安全** | 纯 Rust 编译时保证 — 无缓冲区溢出、无悬垂指针、无空指针解引用 |
| **零依赖部署** | 单个 ~10MB 二进制文件 — 无运行时、无共享库，攻击面最小化 |

> **传统 Nginx 需要：** ModSecurity、fail2ban、限流、CSP 头、CORS 配置、TLS 加固、持续打补丁。**Ai00_Salvo 默认全部搞定。**

---

## 💡 为什么选择 Ai00_Salvo？

| 传统方案 | Ai00_Salvo |
|----------|-------------|
| Nginx + Node.js + Python + 面板 | **一个二进制文件，零依赖部署** |
| 改配置 → reload → 断连接 | **TLS 热重载，零停机更新证书** |
| 写 Lua / njs 脚本 | **标准 JavaScript，支持注解、字节码、模块导入** |
| 手动申请 Let's Encrypt | **ACME 自动申请 + 续期，无需操心** |
| 多套系统拼凑 | **统一面板，一站式管理所有站点** |

---

## ✨ 核心能力

```
┌─────────────────────────────────────────────────────────────────┐
│                    Ai00_Salvo 控制面板 (:8088)                    │
│  ┌─────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌───────┐  │
│  │ 用户管理 │ │ 站点管理  │ │ 进程管理  │ │ 文件管理  │ │ 监控  │  │
│  │ JWT/RBAC│ │ VHost CRUD│ │启动/停止 │ │浏览/编辑 │ │CPU/内存│  │
│  └─────────┘ └──────────┘ └──────────┘ └──────────┘ └───────┘  │
├─────────────────────────────────────────────────────────────────┤
│                   VHost 网关 (:80 / :443)                        │
│  ┌────────────┐  ┌──────────────┐  ┌─────────────────────────┐  │
│  │ 静态文件   │  │ 反向代理     │  │ JS 脚本 API              │  │
│  │ serve dir  │  │ HTTP/WS 代理 │  │ 注解驱动 / 热重载 / Bytecode │  │
│  └────────────┘  └──────────────┘  └─────────────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
```

### 🔐 自动 HTTPS（Let's Encrypt）

```toml
# config/vhosts/mysite.toml
[[ssl]]
domains = ["example.com", "www.example.com"]
provider = "acme"
acme_email = "admin@example.com"
```

ACME 自动申请、自动续期、SNI 多域名——启动即 HTTPS，无需任何手动操作。

### 🧩 JavaScript 脚本引擎

写一个 `.ais` 文件，自动变成 API 端点：

```javascript
/**
 * @title 用户查询
 * @route GET /api/user/:id
 * @param id path "用户ID"
 * @constraint id minLen 1 maxLen 32
 * @response 200 {Object} 用户信息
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

- **注解驱动**：`@param` `@constraint` `@response` 自动生成 OpenAPI 文档
- **字节码编译**：`.ais` → `.aise` 编译缓存，启动秒级
- **热重载**：修改即生效，无需重启
- **沙箱安全**：内存限制、执行超时、路径遍历保护、Shell 禁用

### 📊 内置监控面板

WebSocket 实时推送 CPU、内存、磁盘、网络指标，无需 Prometheus + Grafana。

### 🖥️ 进程管理

在面板中启停后台进程，自动捕获 stdout/stderr 日志，适合管理 Python 服务、Node 应用等。

---

## 🏗️ 技术栈

| 层面 | 技术选型 |
|------|---------|
| Web 框架 | Salvo 0.93（Rust 异步框架） |
| 异步运行时 | Tokio |
| TLS | rustls + rcgen + instant-acme |
| JS 引擎 | rquickjs（QuickJS 绑定） |
| 存储 | SQLite（rusqlite） |
| 认证 | JWT + bcrypt + RBAC |
| 日志 | tracing 结构化日志 + 轮转 |
| 系统监控 | sysinfo |

---

## 🚀 快速开始

### 前置要求

- Rust 1.85+
- Linux / macOS / Windows

### 编译运行

```bash
git clone https://github.com/cgisky1980/Ai00_Salvo.git
cd Ai00_Salvo

# 编译
cargo build --release -p ai00-salvo

# 启动
./target/release/ai00-salvo
```

首次启动会自动生成管理员密码并打印到日志中：

```
WARN  No admin password configured. Generated random password: a1b2c3d4-...
```

### 访问面板

打开浏览器访问 `http://localhost:8088`，使用 `admin` 和日志中的密码登录。

### 创建第一个站点

在 `config/vhosts/` 下创建 `hello.toml`：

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

访问 `http://hello.localhost:8080` 即可看到页面。

### 创建反向代理

```toml
name = "api-proxy"
[[domains]]
domain = "api.localhost"
port = 8080

[proxy]
upstream = "http://127.0.0.1:3000"
```

### 启用 HTTPS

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

## 📁 项目结构

```
Ai00_Salvo/
├── config/
│   ├── server.toml          # 主配置
│   ├── rbac.toml            # 权限配置
│   └── vhosts/              # 虚拟主机配置目录
│       └── *.toml
├── sites/                   # 站点静态文件
├── ssl/                     # 证书存储
├── plugins/                 # JavaScript 脚本
├── logs/                    # 日志目录
└── crates/
    ├── ai00-salvo/          # 主服务 + 管理面板
    ├── ai00-auth/           # 认证微服务
    ├── ai00-script/         # JavaScript 引擎
    └── ai00-shared/         # 共享类型
```

---

## 🔒 安全特性

- 首次启动**自动生成随机管理员密码**，拒绝默认凭据
- JWT 弱密钥**自动检测并替换**
- CORS **白名单模式**，默认仅允许 localhost
- 注册接口**默认关闭**
- 密码 **bcrypt** 哈希存储
- 令牌**黑名单 + 自动过期清理**
- 脚本**沙箱隔离**（内存限制、超时、路径遍历保护）
- 上传文件**类型白名单 + 大小限制**

---

## 📈 性能 — Rust 驱动，极致轻量

| 指标 | Ai00_Salvo |
|------|-----------|
| **二进制大小** | ~10MB（release 优化后）— 一张软盘就能装下 |
| **内存占用（空闲）** | ~15MB — 比 Nginx worker 还轻 |
| **并发连接** | 单核 10,000+ 并发 |
| **启动时间** | < 100ms — 瞬间启动，无需预热 |
| **GC 停顿** | **零** — Rust 无垃圾回收器 |
| **内存安全** | **编译时保证** — 无缓冲区溢出、无段错误 |

- 纯 Rust 实现，零 GC 停顿，**编译时内存安全**
- 异步 I/O 全链路，**Tokio 驱动**事件循环
- HTTP 代理**连接池复用**，减少握手开销
- 脚本引擎 **LRU Actor 池**，128 并发执行上限
- 字节码编译缓存，脚本一次解析，永久运行
- **无运行时依赖** — 单文件静态二进制，拷贝即运行

---

## 🗺️ Roadmap

- [ ] 多节点集群管理
- [ ] Docker 容器管理集成
- [ ] WebSocket 协议脚本支持
- [ ] 插件市场
- [ ] Grafana 指标导出

---

## 📄 License

**MIT License** — Ai00_Salvo 永久开源免费。没有付费版本，没有企业版，没有功能阉割。所有功能对所有人永久免费。

Copyright © 2025 Ai00_Salvo Contributors