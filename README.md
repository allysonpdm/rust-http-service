# http_service (Rust)

Port da biblioteca `allysonpdm/laravel-http-service` para Rust. Fornece:

- Logging de requisições HTTP em banco (SQLite/Postgres/MySQL)
- Controle de rate-limit com tabela `rate_limit_controls`
- Cache avançado (fixed, conditional, expires-from-response)
- Batch requests e fila de jobs (simples)
- CLI para manutenção (listar/desbloquear/limpar)

Instalação e uso rápido

Build:
```powershell
cargo build --release
```

Executar exemplos:
```powershell
cargo run --example usage -- --db sqlite://http_service.db
cargo run --example batch -- --db sqlite://http_service.db
```

API principal: `AsyncHttpService` em `src/http.rs`.
