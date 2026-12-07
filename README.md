# Reality

> 穿過一重又一重似是而非的回歸，  
> 醒來時，只剩此刻的坐標還算真實。

**Reality** 是一個輕量的非同步動態域名解析（DDNS）工具。  
單執行緒 **Tokio** 與純 Rust TLS（`rustls`）安靜地運作於背景，透過 **Rust** 的型別邊界校準 IPv4 與 IPv6 的公網位址，讓遠端記錄不再滯留於失真的舊址。

---

## 特性

- **清晰邊界**：`ZoneId`、`RecordId`、`RecordContent` 各自獨立，將失真的狀態攔在編譯期之外；Cloudflare API v4 的往返皆以完整型別約束。
- **輕量常駐**：單執行緒 `tokio` 搭配 `rustls`，無 OpenSSL 依賴，低資源佔用。
- **雙棧獨立管線**：IPv4 與 IPv6 各自擁有多站點回落（`IdentMe` → `Ipify` → `CloudflareTrace`）與獨立校準通道；單棧逾時或失聯不阻擋另一棧的更新。
- **靜態多平台分派**：以 `Provider` 枚舉進行零開銷分派，目前支援 **Cloudflare**，並保留擴展至其他平台的空間。
- **分層配置**：結構化記錄存放於 `config.yaml`，敏感憑證交由 `.env`（或 `--env-file`）覆寫，彼此不越界。

---

## 目錄結構

```text
src/
├── main.rs        # 入口：載入環境、初始化日誌與指令分派
├── error.rs       # 錯誤定義：CLI、設定、IP 探測、DNS 與同步錯誤
├── cmd/           # 指令層：--ip、--once、--env-file 與常駐模式
├── models/        # 模型層：與供應商無關的領域型別、核心設定與探測站點
├── plugins/       # 外掛層：各 DNS 供應商的設定結構、環境變數與實作（Cloudflare 等）
└── services/      # 服務層：雙棧 IP 探測、DNS 服務契約與並發校準器
```

---

## 使用方式

### 1. 設定與憑證

在 [`config.yaml`](./config.yaml) 填寫需要同步的 `records`，再將 [`.env.example`](./.env.example) 複製為 `.env`，填入具備 `Zone → DNS → Edit` 權限的 Cloudflare Scoped API Token：

```env
REALITY_CLOUDFLARE_API_TOKEN=your-scoped-api-token
RUST_LOG=reality=info
```

### 2. 執行

```bash
# 僅探測目前的公網 IPv4 / IPv6（唯讀，不更動 DNS）
cargo run -- --ip

# 單次校準，完成即退出（任一記錄失敗時回傳非 0 退出碼）
cargo run -- --config config.yaml --env-file .env --once

# 常駐模式，依設定週期持續校準，收到 Ctrl-C 時優雅結束
cargo run -- --config config.yaml --env-file .env
```

---

> 夢裡的舊址終究會褪成一片空白，  
> 而空白之處，總還容得下下一次抵達。
