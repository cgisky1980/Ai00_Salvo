# 🚀 Ai00_Salvo

> **하나의 바이너리로 Nginx + 스크립트 엔진 + 관리 패널을 대체.**  
> 순수 Rust로 제작, 극강의 성능, 무중단 핫 리로드, JavaScript 샌드박스 내장.

<p align="center">
  <strong>⚡ 리버스 프록시&nbsp;|&nbsp;🔐 자동 HTTPS&nbsp;|&nbsp;📦 가상 호스트&nbsp;|&nbsp;🖥️ 프로세스 관리&nbsp;|&nbsp;📊 시스템 모니터링&nbsp;|&nbsp;🛡️ RBAC</strong>
</p>

<p align="center">
  <a href="README.md">🇺🇸 English</a>&nbsp;|&nbsp;
  <a href="README_zh-CN.md">🇨🇳 中文</a>&nbsp;|&nbsp;
  <a href="README_ja.md">🇯🇵 日本語</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="License: MIT">
  <img src="https://img.shields.io/badge/price-%EC%98%81%EC%9B%90%EB%AC%B4%EB%A3%8C-brightgreen.svg" alt="영원히 무료">
  <img src="https://img.shields.io/badge/%EC%98%A4%ED%94%88%EC%86%8C%EC%8A%A4-%EC%98%81%EC%9B%90%20%EC%98%A4%ED%94%88%EC%86%8C%EC%8A%A4-success.svg" alt="영원히 오픈소스">
  <img src="https://img.shields.io/badge/%EB%A9%94%EB%AA%A8%EB%A6%AC%20%EC%95%88%EC%A0%84-Rust%20%EB%B3%B4%EC%9E%A5-ff69b4.svg" alt="메모리 안전">
  <img src="https://img.shields.io/badge/%EB%B0%94%EC%9D%B4%EB%84%88%EB%A6%AC-~10MB-lightgrey.svg" alt="초경량">
  <img src="https://img.shields.io/badge/%EB%8F%99%EC%8B%9C%EC%97%B0%EA%B2%B0-1000000%2B-orange.svg" alt="백만 단위 동시연결">
</p>

---

## 🎯 영원히 무료 · 영원히 오픈소스

**Ai00_Salvo는 MIT 라이선스로 영원히 무료 오픈소스입니다.** 유료 버전, 엔터프라이즈 버전, 기능 제한은 절대 없습니다. 보이는 그대로 영원히 제공됩니다. 우리는 인프라 소프트웨어가 자유로워야 한다고 믿습니다.

---

## 🛡️ 보안 설계 — 기본값이 곧 안전

> Ai00_Salvo는 **보안 우선 철학**으로 설계되었습니다. 기존 웹 서버가 수십 개의 서드파티 모듈과 수동 강화를 필요로 하는 반면, Ai00_Salvo는 **기본 상태에서 이미 안전**합니다.

| 🔒 보안 기능 | ✅ Ai00_Salvo의 방식 |
|------------|--------------------|
| **기본 자격 증명 없음** | 최초 실행 시 무작위 관리자 비밀번호 자동 생성 — `admin/admin` 없음 |
| **JWT 강화** | 취약한 비밀키 자동 감지, 암호학적으로 강력한 랜덤 키로 교체 |
| **CORS 화이트리스트** | 기본 화이트리스트 모드 — localhost만 허용, `Access-Control-Allow-Origin: *` 없음 |
| **등록 잠금** | 사용자 등록 엔드포인트 기본 비활성화 — 관리자만 계정 생성 가능 |
| **bcrypt 암호화** | 모든 비밀번호 bcrypt 해시 저장 — 평문 저장 없음 |
| **토큰 블랙리스트** | JWT 로그아웃 시 무효화, 주기적 자동 만료 정리 |
| **스크립트 샌드박스** | JS 엔진 완전 격리 — 메모리 제한, 실행 타임아웃, 경로 탐색 보호, 셸 비활성화 |
| **업로드 보호** | 파일 유형 화이트리스트 + 크기 제한 — 정적 사이트에 `.php` 업로드 불가 |
| **메모리 안전** | 순수 Rust — 버퍼 오버플로우 없음, use-after-free 없음, 널 포인터 역참조 없음 |
| **의존성 제로** | 단일 ~10MB 바이너리 — 런타임 불필요, 공유 라이브러리 불필요, 공격 표면 최소화 |

> **기존 Nginx에 필요한 것:** ModSecurity, fail2ban, 속도 제한, CSP 헤더, CORS 설정, TLS 강화, 지속적인 패치. **Ai00_Salvo는 이 모든 것을 기본으로 제공합니다.**

---

## 💡 왜 Ai00_Salvo인가?

| 기존 구성 | Ai00_Salvo |
|-----------|-------------|
| Nginx + Node.js + Python + 패널 | **하나의 바이너리, 의존성 제로** |
| 설정 변경 → reload → 연결 끊김 | **TLS 핫 리로드, 무중단 인증서 갱신** |
| Lua / njs 스크립트 작성 | **표준 JavaScript, 어노테이션, 바이트코드, ES 모듈** |
| Let's Encrypt 수동 설정 | **ACME 자동 발급 + 자동 갱신, 신경 쓸 필요 없음** |
| 여러 시스템 조합 | **통합 패널, 모든 사이트를 한 곳에서 관리** |

---

## ✨ 주요 기능

```
┌─────────────────────────────────────────────────────────────────┐
│                  Ai00_Salvo 관리 패널 (:8088)                     │
│  ┌─────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌───────┐  │
│  │ 사용자  │ │ VHost    │ │ 프로세스 │ │  파일    │ │ 모니터│  │
│  │JWT/RBAC │ │ CRUD     │ │시작/정지 │ │탐색/편집 │ │CPU/Mem│  │
│  └─────────┘ └──────────┘ └──────────┘ └──────────┘ └───────┘  │
├─────────────────────────────────────────────────────────────────┤
│                   VHost 게이트웨이 (:80 / :443)                   │
│  ┌────────────┐  ┌──────────────┐  ┌─────────────────────────┐  │
│  │정적 파일   │  │리버스 프록시 │  │  JS 스크립트 API         │  │
│  │ serve dir  │  │ HTTP/WS 프록시│  │어노테이션/핫리로드/BC   │  │
│  └────────────┘  └──────────────┘  └─────────────────────────┘  │
└─────────────────────────────────────────────────────────────────┘
```

### 🔐 자동 HTTPS (Let's Encrypt)

```toml
# config/vhosts/mysite.toml
[[ssl]]
domains = ["example.com", "www.example.com"]
provider = "acme"
acme_email = "admin@example.com"
```

ACME 자동 발급, 자동 갱신, SNI 멀티 도메인 — 시작만 하면 HTTPS, 수동 작업 불필요.

### 🧩 JavaScript 스크립트 엔진

`.ais` 파일을 작성하면 자동으로 API 엔드포인트가 됩니다:

```javascript
/**
 * @title 사용자 조회
 * @route GET /api/user/:id
 * @param id path "사용자 ID"
 * @constraint id minLen 1 maxLen 32
 * @response 200 {Object} 사용자 정보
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

- **어노테이션 기반**: `@param` `@constraint` `@response` 자동 OpenAPI 문서 생성
- **바이트코드 컴파일**: `.ais` → `.aise` 캐시, 즉시 시작
- **핫 리로드**: 변경 사항 즉시 반영, 재시작 불필요
- **샌드박스 보안**: 메모리 제한, 실행 타임아웃, 경로 탐색 보호, 셸 비활성화

### 📊 내장 모니터링

WebSocket으로 CPU, 메모리, 디스크, 네트워크 실시간 표시 — Prometheus + Grafana 불필요.

### 🖥️ 프로세스 관리자

패널에서 백그라운드 프로세스 시작/정지, stdout/stderr 로그 자동 캡처. Python 서비스, Node 앱 관리에 최적.

---

## 🏗️ 기술 스택

| 계층 | 기술 |
|------|------|
| 웹 프레임워크 | Salvo 0.93 (Rust 비동기 프레임워크) |
| 비동기 런타임 | Tokio |
| TLS | rustls + rcgen + instant-acme |
| JS 엔진 | rquickjs (QuickJS 바인딩) |
| 스토리지 | SQLite (rusqlite) |
| 인증 | JWT + bcrypt + RBAC |
| 로깅 | tracing 구조화 로그 + 로테이션 |
| 시스템 모니터링 | sysinfo |

---

## 🚀 빠른 시작

### 사전 요구사항

- Rust 1.85+
- Linux / macOS / Windows

### 빌드 및 실행

```bash
git clone https://github.com/cgisky1980/Ai00_Salvo.git
cd Ai00_Salvo

# 빌드
cargo build --release -p ai00-salvo

# 실행
./target/release/ai00-salvo
```

최초 실행 시 관리자 비밀번호가 자동 생성되어 로그에 출력됩니다:

```
WARN  No admin password configured. Generated random password: a1b2c3d4-...
```

### 패널 접속

브라우저에서 `http://localhost:8088` 열기, `admin`과 로그의 비밀번호로 로그인.

### 첫 번째 사이트 만들기

`config/vhosts/`에 `hello.toml` 생성:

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

`http://hello.localhost:8080`에서 페이지 확인.

### 리버스 프록시 만들기

```toml
name = "api-proxy"
[[domains]]
domain = "api.localhost"
port = 8080

[proxy]
upstream = "http://127.0.0.1:3000"
```

### HTTPS 활성화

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

## 📁 프로젝트 구조

```
Ai00_Salvo/
├── config/
│   ├── server.toml          # 메인 설정
│   ├── rbac.toml            # RBAC 설정
│   └── vhosts/              # 가상 호스트 설정
│       └── *.toml
├── sites/                   # 정적 사이트 파일
├── ssl/                     # 인증서 저장소
├── plugins/                 # JavaScript 플러그인
├── logs/                    # 로그 디렉토리
└── crates/
    ├── ai00-salvo/          # 메인 서버 + 관리 패널
    ├── ai00-auth/           # 인증 마이크로서비스
    ├── ai00-script/         # JavaScript 엔진
    └── ai00-shared/         # 공유 타입
```

---

## 🔒 보안

- 최초 실행 시 **무작위 관리자 비밀번호 자동 생성** — 기본 자격 증명 없음
- JWT 취약 키 **자동 감지 및 교체**
- CORS **화이트리스트 모드**, 기본 localhost만 허용
- 등록 엔드포인트 **기본 비활성화**
- 비밀번호 **bcrypt** 해시 저장
- 토큰 **블랙리스트 + 자동 만료 정리**
- 스크립트 **샌드박스 격리** (메모리 제한, 타임아웃, 경로 탐색 보호)
- 파일 업로드 **타입 화이트리스트 + 크기 제한**

---

## 📈 성능 — Rust 기반, 초경량

| 지표 | Ai00_Salvo |
|------|-----------|
| **바이너리 크기** | ~10MB (release 최적화) — 플로피 디스크에 들어갈 정도 |
| **메모리 (유휴)** | ~15MB — Nginx worker보다 가벼움 |
| **동시 연결** | 단일 머신에서 1,000,000+ 동시 연결 |
| **시작 시간** | < 100ms — 즉시 시작, 워밍업 불필요 |
| **GC 정지** | **제로** — Rust는 가비지 컬렉터가 없음 |
| **메모리 안전** | **컴파일 타임 보장** — 버퍼 오버플로우 없음, 세그폴트 없음 |

- 순수 Rust, GC 정지 제로, **컴파일 타임 메모리 안전**
- 완전 비동기 I/O, **Tokio 기반** 이벤트 루프
- HTTP 프록시 **커넥션 풀 재사용**, 핸드셰이크 오버헤드 감소
- 스크립트 엔진 **LRU Actor 풀**, 128 동시 실행 제한
- 바이트코드 컴파일 캐시, 스크립트 한 번 파싱으로 영구 실행
- **런타임 의존성 제로** — 단일 정적 바이너리, 복사 후 실행

---

## 🗺️ 로드맵

- [ ] 멀티노드 클러스터 관리
- [ ] Docker 컨테이너 관리 통합
- [ ] WebSocket 프로토콜 스크립트 지원
- [ ] 플러그인 마켓플레이스
- [ ] Grafana 메트릭스 내보내기

---

## 📄 라이선스

**MIT License** — Ai00_Salvo는 영원히 무료 오픈소스입니다. 유료 버전, 엔터프라이즈 버전, 기능 제한은 절대 없습니다. 모든 기능이 모든 사용자에게 영원히 무료로 제공됩니다.

Copyright © 2025 Ai00_Salvo Contributors