# Panduan Rust untuk Pemula — Personal SDLC Tracker (Phase 1)

**Tujuan:** menjelaskan kode Rust yang benar-benar dibuat di Phase 1, bukan contoh abstrak.
**Konteks:** dokumen ini mengikuti brief Phase 1 §8. Semua contoh merujuk ke file nyata di `backend/`.

> Cara pakai: baca berurutan. Setiap bagian menunjukkan potongan kode dari file proyek,
> lalu menjawab tiga pertanyaan: **apa** yang dilakukan, **mengapa** perlu, dan **bagaimana
> datanya mengalir** di aplikasi ini.

---

## 1. `Cargo.toml` — manifest proyek

`backend/Cargo.toml` menentukan dua hal: identitas krate dan dependensinya.

```toml
[dependencies]
axum = "0.8"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
sqlx = { version = "0.8", features = ["sqlite", "runtime-tokio"] }
```

- **Apa:** daftar library yang dikompilasi bersama kode kita. Versi `"0.8"` artinya "0.8.x, yang terbaru yang masih compatible" — hasil akhirnya terkunci di `Cargo.lock` (sudah dibuat; jangan di-commit-ubah manual).
- **Mengapa perlu:** Rust tidak bisa memakai library tanpa mendeklarasikannya di sini (tidak ada "import dari sistem").
- **Aliran data:** `tokio` = runtime async (mendukung `async/await`), `axum` = framework HTTP, `sqlx` = akses SQLite, `serde` = JSON. Tanpa salah satu, kode di file lain tidak bisa dikompilasi.
- `features = [...]` mengaktifkan bagian tertentu dari library (mis. `sqlx` hanya mendukung SQLite, bukan Postgres).

---

## 2. `main.rs` — titik masuk

```rust
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = load_config();
    let pool = db::init_database(&config.data_dir).await?;

    let state = AppState { db: pool, config: config.clone() };
    let app = routes::build_router(state);

    let listener = tokio::net::TcpListener::bind(&config.bind).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
```

- **Apa:** `#[tokio::main]` mengubah `main` menjadi fungsi async yang dijalankan oleh runtime Tokio (baca bagian 11). Baris demi baris: setup logging → config → database → router → listen.
- **Mengapa `-> Result` bukan `fn main()` biasa:** setiap langkah bisa gagal (folder tidak bisa dibuat, port sudah dipakai). `main` mengembalikan `Result` berarti: ada error → proses keluar dengan pesan, bukan panic misterius.
- **Aliran data:** `config` mengalir ke `init_database` (membutuhkan `data_dir`) dan ke `AppState` (dibaca semua handler lewat state).
- **`?` di `.await?`:** lihat bagian 10 — kalau `init_database` gagal, error langsung naik dan `main` selesai.

---

## 3. `db.rs` — koneksi SQLite + migration

```rust
pub async fn init_database(data_dir: &str) -> Result<SqlitePool, sqlx::Error> {
    std::fs::create_dir_all(data_dir)?;

    let db_path = format!("{data_dir}/sdlc-tracker.sqlite");
    let options = SqliteConnectOptions::new()
        .filename(&db_path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5));

    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;

    let migrator = Migrator::new(Path::new("migrations")).await
        .map_err(|error| sqlx::Error::Configuration(Box::new(error)))?;
    migrator.run(&pool).await?;

    Ok(pool)
}
```

- **Apa:** membuat folder data jika belum ada, membuka *pool* koneksi SQLite, lalu menjalankan migration.
- **Detail penting:**
  - `foreign_keys(true)` — SQLite menyetel FK **nonaktif** secara default! Tanpa baris ini, `REFERENCES` di migration tidak ditegakkan. Ini requirement NFR-003 di SRS.
  - `journal_mode(Wal)` — write-ahead logging: pembaca tidak memblokir penulisan; saat app ditutup paksa, WAL di-replay saat start berikutnya (NFR-014).
  - `max_connections(1)` — SQLite hanya boleh satu *writer* (model NFR-003). Pool 1 koneksi = paling sederhana dan benar untuk single-user.
  - `.map_err(...)` — mengubah error "folder migration tidak ditemukan" menjadi error konfigurasi yang jelas, supaya pesan akhirnya terbaca.
- **Aliran data:** `data_dir` (dari config) → `db_path` → `SqlitePool`. Pool inilah yang disimpan di `AppState` dan dipakai semua handler di fase berikutnya.

---

## 4. `models.rs` — struct data

```rust
#[derive(Clone)]
pub struct AppConfig {
    pub app_version: String,
    pub bind: String,
    pub data_dir: String,
    ...
}

#[derive(Clone, serde::Serialize)]
pub struct HealthResponse {
    pub success: bool,
    pub message: String,
}

#[derive(Clone)]
pub struct AppState {
    pub db: sqlx::SqlitePool,
    pub config: AppConfig,
}
```

- **Apa:** `struct` = kumpulan field bertipe. `#[derive(...)]` = instruksi ke compiler untuk otomatis mengimplementasikan trait.
  - `Clone` → bisa di-copy (diperlukan karena `AppState` harus dimiliki router *dan* bisa di-clone murah).
  - `serde::Serialize` → bisa diubah jadi JSON (Axum memakainya untuk response).
- **Mengapa `AppState` digabung jadi satu:** Axum hanya menerima **satu** nilai state per router. Daripada memisahkan pool dan config, lebih sederhana memasukkan keduanya ke satu struct.
- **Aliran data:** `AppConfig` dibuat sekali di `main` → diklon ke `AppState` → setiap request mendapat referensi state yang sama. `HealthResponse`/`ConfigResponse` adalah *bentuk* JSON yang dikirim ke frontend (mirror dari `frontend/src/types/api.ts`).

---

## 5. `routes.rs` — peta URL + middleware

```rust
pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(
            ALLOWED_ORIGINS.iter().map(|origin| HeaderValue::from_static(origin)),
        ))
        .allow_methods([axum::http::Method::GET, axum::http::Method::OPTIONS])
        .allow_headers([axum::http::header::CONTENT_TYPE]);

    Router::new()
        .route("/api/health", get(handlers::health))
        .route("/api/config", get(handlers::config))
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .with_state(state)
}
```

- **Apa:** `.route(URL, method(handler))` mengaitkan URL ke fungsi handler. `.layer(...)` membungkus semua route dengan middleware (CORS, logging).
- **Mengapa CORS ada:** browser memblokir request lintas-origin. Frontend jalan di `localhost:5173`, backend di `127.0.0.1:3000` → tanpa CORS, dashboard tidak bisa health-check. Hanya origin Vite yang diizinkan (SRS NFR-004).
- **Urutan layer:** layer terakhir yang ditulis berjalan **pertama** — jadi request di-trace dulu, lalu dicek CORS-nya.
- **Aliran data:** `state` sekali saja *dimove* ke router (`with_state`); setelah itu setiap handler membacanya lewat extractor `State(app)`.

---

## 6. `handlers.rs` — fungsi HTTP

```rust
pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        success: true,
        message: "Personal SDLC Tracker API is running".to_string(),
    })
}

pub async fn config(State(app): State<AppState>) -> Json<ConfigResponse> {
    Json(ConfigResponse::from(&app.config))
}
```

- **Apa:** handler = fungsi async biasa. Argumen "extractor" (`State(app)`) diisi otomatis oleh Axum dari request/state. Return type `Json<T>` otomatis di-serialize oleh Axum.
- **Mengapa `health` tidak butuh state:** body-nya konstan — tidak ada alasan mengambil state yang tidak dipakai (lebih sedikit argumen = lebih mudah dipahami).
- **Aliran data:** browser → Axum → `health()` → JSON bytes → browser. `ConfigResponse::from(&app.config)` memakai trait `From` yang di-implement di `models.rs`: satu fungsi, output konsisten.

---

## 7. Struct vs enum

- **Struct** (`AppConfig`, `AppState`, `HealthResponse`): *memiliki field* — cocok untuk "objek" yang selalu punya nilai.
- **Enum**: *salah satu dari beberapa bentuk* — contoh nyata di proyek ini: `sqlx::SqliteJournalMode::Wal` (pilihan: `Wal | Memory | Delete | ...`) dan status code HTTP (`axum::http::StatusCode::OK`).
- Di Phase 1 kita belum perlu enum sendiri; saat modul tugas dibangun, `TaskStatus` akan jadi enum 6 nilai (sesuai CHECK constraint di migration).

---

## 8. Ownership & borrowing (konsep inti Rust)

Rust menjamin hanya **satu pemilik** data, dan meminjamnya dengan aturan ketat:
- **Move:** memindahkan kepemilikan (data lama tidak bisa dipakai).
- **Reference `&T`:** meminjam, pemilik tetap memegang data.

Contoh nyata dari kode kita — `db.rs`:

```rust
let db_path = format!("{data_dir}/sdlc-tracker.sqlite");
let options = SqliteConnectOptions::new().filename(&db_path)  // &db_path, BUKAN db_path
...
tracing::info!("database ready at {db_path} (migrations applied)"); // masih boleh dipakai
```

- Jika ditulis `.filename(db_path)` (tanpa `&`), String-nya **pindah** ke options — baris log di bawahnya gagal kompilasi (`E0382: borrow of moved value`). Ini error yang benar-benar muncul saat development.
- **Aturan praktis:** kalau fungsi hanya *membaca*, beri referensi (`&str`, `&pool`); kalau fungsi mengambil alih (mis. `Router` butuh `AppState`), move sah.

Di `main.rs` hal yang sama: `TcpListener::bind(&config.bind)` memakai referensi karena `config.bind` masih dipakai di baris `tracing::info!` setelahnya.

---

## 9. `Result` dan `Option`

- **`Result<T, E>`** = "sukses berisi T, atau gagal berisi E". Semua fungsi yang bisa gagal (baca file, koneksi DB, network) mengembalikan `Result`.
- **`Option<T>`** = "ada nilai T, atau tidak ada (`None`)". Contoh: `std::env::var("SDLCT_DATA_DIR")` di `load_config()` — env var tidak diset → `Err` → fallback ke `"data"`:

```rust
let data_dir = std::env::var("SDLCT_DATA_DIR").unwrap_or_else(|_| "data".to_string());
```

- Pola `unwrap_or_else` ini lebih aman daripada `unwrap()`: tidak panic, dan fallbacknya eksplisit.

---

## 10. Operator `?`

```rust
let pool = db::init_database(&config.data_dir).await?;
```

`?` artinya: "ambil nilai suksesnya; kalau error, **kembalikan error ini sekarang** dari fungsi ini."

- Di `main` (return `Result<(), Box<dyn Error>>`) → aplikasi berhenti dengan pesan.
- Di `init_database` (return `Result<SqlitePool, sqlx::Error>`) → error naik ke pemanggil.
- Data mengalir: satu baris `?` menggantikan blok `match` panjang. Ini idiom Rust untuk propagasi error — gunakan di semua tempat di proyek ini.

---

## 11. `async`/`await`

- `async fn` membuat fungsi yang bisa "bertahan di tengah" tanpa memblokir thread (untuk I/O: network, disk).
- `await` = "tunggu hasil, runtime boleh mengerjakan hal lain selama menunggu".
- Di proyek ini: `#[tokio::main]` menjalankan `main`; `.await` di `init_database`, `migrator.run`, `TcpListener::bind`, `axum::serve`. Handler juga `async fn` karena Axum memanggilnya di runtime Tokio.
- **Jangan over-use:** fungsi murni (mis. `load_config`, `ConfigResponse::from`) sengaja **tidak** async — async hanya untuk yang menunggu I/O.

---

## 12. Routing Axum

Baca ulang `routes.rs`. Tiga konsep:
1. `Router::new()` — router kosong.
2. `.route(path, method(handler))` — tambah satu mapping URL → handler.
3. `.with_state(state)` — kaitkan nilai state; handler membacanya lewat `State`.

Satu fungsi `build_router` mengembalikan router lengkap — sehingga **test** bisa membangun app persis seperti produksi tanpa port (lihat `tests/api.rs`).

---

## 13. HTTP handler (pola umum)

```
request → Axum (parse: method, path, headers)
        → layer (trace, CORS)
        → extractor (State, path params, Json body)
        → handler (logika; return Json / (StatusCode, Json) / bytes)
        → Axum (serialize response) → client
```

Phase 1 hanya handler `GET` + JSON. Fase berikutnya menambahkan `POST`/`PUT`/`DELETE`; bentuk error-nya sudah ditetapkan dokumen (envelope `{"error": {...}}`, SRS/API spec) — saat itu tinggal ditambahkan handler error di `handlers.rs`.

---

## 14. Koneksi SQLx

- **Pool:** kumpulan koneksi yang dikelola; `pool.acquire().await` meminjam satu, `.execute(&pool)` memakai langsung.
- **Kueri:** `sqlx::query("SELECT ...")` — di Phase 1 belum ada kueri bisnis; test-nya memakai `sqlx::query_scalar` untuk mengecek skema (lihat `tests/database.rs`).
- **SQLx + SQLite di proyek ini tidak memakai `query!` (compile-time check)** karena kueri dinamis (filter tugas, dsb.) akan datang di Phase 2. Keputusan ini tercatat di dokumen (ADR-003).

---

## 15. Migration SQLite

`backend/migrations/0001_init.sql` membuat 5 tabel (projects, tasks, work_logs, attachments, application_settings) sesuai `docs/DATABASE_DESIGN.md`.

- Nama file `0001_init.sql` → versi `1` (bilangan di depan titik). Tambah migration baru = file `0002_....sql`.
- `Migrator::new(Path::new("migrations")).await` membaca folder itu **saat runtime** (relatif dari direktori kerja — jalankan dari `backend/`!).
- SQLx mencatat versi yang sudah jalan di tabel internal `_sqlx_migrations` → restart tidak akan apply ulang.
- Pragma per koneksi (`foreign_keys`, WAL, `busy_timeout`) diset di `db.rs`, bukan di file SQL — karena sifatnya per koneksi.

---

## 16. Application state

- `AppState { db, config }` adalah satu-satunya "gudang" global: DB pool (perubahan per request: query) + config (read-only, identik untuk semua).
- Axum menyalin state ke setiap request handler (struktur kecil → clone murah, `String`/pool intern memakai `Arc`).
- Ketika modul baru butuh sesuatu yang global (mis. path attachment), tambahkan field di `AppState` — **jangan** bikin variabel `static` global (sulit di-test).

---

## 17. Error handling

Tiga lapis yang dipakai di proyek ini:

| Lapis | Alat | Contoh |
|---|---|---|
| Gagal lokal, jelas | `Result` + `?` | `init_database` |
| Konfigurasi salah | `map_err` jadi varian khusus | `Migrator` error → `sqlx::Error::Configuration` |
| Kegagalan tidak terduga di `main` | return `Result` | `main` → proses exit + pesan |

- `Box<dyn std::error::Error>` di return `main` = "menerima semua jenis error" — praktis untuk entry point.
- Di handler HTTP (fase berikutnya), error akan dipetakan ke status code + envelope JSON (API spec §3), bukan dipanic-kan.
- `tracing::info!/debug!` mencatat alur startup → saat sesuatu macet, log adalah tempat pertama dicek (`RUST_LOG=debug`).

---

## Konsep yang tercermin di kode (checklist)

1. Cargo.toml ✔ bagian 1 · 2. main.rs ✔ bagian 2 · 3. db.rs ✔ bagian 3 · 4. models.rs ✔ bagian 4 · 5. routes.rs ✔ bagian 5 · 6. handlers.rs ✔ bagian 6
7. struct/enum ✔ bagian 7 · 8. ownership/borrowing ✔ bagian 8 · 9. Result/Option ✔ bagian 9
10. `?` ✔ bagian 10 · 11. async/await ✔ bagian 11 · 12. routing ✔ bagian 12 · 13. handler ✔ bagian 13
14. koneksi SQLx ✔ bagian 14 · 15. migration ✔ bagian 15 · 16. state ✔ bagian 16 · 17. error handling ✔ bagian 17

---
---

# Lanjutan: Phase 2 — CRUD Projects/Tasks, Dashboard, Settings

**Tujuan:** menjelaskan kode Rust yang benar-benar dibuat di Phase 2, dengan gaya
yang sama: potongan kode nyata + tiga pertanyaan (apa / mengapa / bagaimana
datanya mengalir). Fase 1 sudah menjelaskan fondasi; bagian ini menambahkan
modul CRUD-nya.

## 18. Handler CRUD — pola `list_projects`

```rust
pub async fn list_projects(
    State(app): State<AppState>,
    Query(q): Query<ProjectQuery>,
) -> Result<Json<Paged<Project>>, AppError> {
    // ... filter + pagination (di bawah)
    Ok(Json(Paged { items, page, per_page, total }))
}
```

- **Apa:** satu handler = satu operasi. `Query(q): Query<ProjectQuery>` membuat
  Axum mengubah query string `?search=x&status=ACTIVE&page=2` menjadi struct
  `ProjectQuery` secara otomatis (tiap `Option` field = parameter opsional).
- **Mengapa `Result<_, AppError>` di return:** handler boleh gagal (DB error,
  validasi gagal). Return `Result` + `?` di dalamnya = propagasi error yang
  rapi. Axum memetakan `AppError` → status code HTTP lewat `IntoResponse`
  (bagian 20).
- **Aliran data:** URL → `Query` extractor → logika filter → dua kueri SQL
  (COUNT + items) → envelope `Paged<Project>` → JSON.

## 19. Kueri SQLx: SELECT / INSERT / UPDATE / DELETE

Empat bentuk kueri yang dipakai di `handlers.rs`:

```rust
// SELECT: "ambil baris tertentu" — fetch_optional = Some(row) atau None
let task: Option<Task> = sqlx::query_as(
    "SELECT t.*, COALESCE((SELECT SUM(dl.duration_minutes) FROM work_logs dl WHERE dl.task_id = t.id), 0) AS total_minutes FROM tasks t WHERE t.id = ?",
)
.push_bind(id)          // nilai id disisapkan ke placeholder `?`
.build_query_as()       // QueryBuilder selesai → jadi kueri yang bisa dieksekusi
.fetch_optional(&app.db) // One: 1 baris / None: tidak ada → 404 di handler
.await?;               // DB error → AppError::Database (500)

// INSERT: kembalikan rowid agar response berisi baris yang baru dibuat
let inserted_id: i64 = sqlx::query_scalar("SELECT last_insert_rowid()")
    .fetch_one(&app.db).await?;

// UPDATE: setiap field di-bind satu per satu; baris terakhir `WHERE id = ?`
sqlx::query(
    "UPDATE projects SET name = ?, description = ?, repository_url = ?, status = ?, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now') WHERE id = ?",
)
.bind(name).bind(description).bind(repo).bind(status).bind(id)
.execute(&app.db).await?;

// DELETE: `.execute()` mengembalikan berapa baris terpengaruh
let result = sqlx::query("DELETE FROM tasks WHERE id = ?")
    .bind(id).execute(&app.db).await?;
```

- **Apa:** `query` / `query_as` / `query_scalar` adalah tiga "bentuk" kueri:
  - `query_as` → baris jadi struct (`Task`, `Project`) — nama field struct
    **harus** sama dengan nama kolom SQL.
  - `query_scalar` → satu nilai saja (`last_insert_rowid()`, `COUNT(*)`).
  - `query` → tidak ada nilai balik, untuk INSERT/UPDATE/DELETE.
- **Mengapa `?` + `.bind()`:** *prepared statement* — nilai tidak pernah
  disambung ke teks SQL (aman dari SQL injection, dan SQLite mengeksekusi
  kueri yang sama lebih cepat). Ini requirement keamanan di SRS.
- **`COALESCE((SELECT SUM(...) ...), 0)`** di kueri task: subkueri `SUM`
  menghasilkan `NULL` saat task belum punya work log; `COALESCE` mengubah
  NULL jadi 0 agar kolom `total_minutes` selalu ada di JSON (field tidak
  nullable di model Rust `i64`).
- **Aliran data:** frontend `POST /api/tasks` → `create_task` → validasi
  (bagian 23) → cek project ada (FK) → `INSERT` → `last_insert_rowid()` →
  `GET` ulang baris lengkap → JSON 201.

## 20. `QueryBuilder` — filter dinamis tanpa string concatenation

```rust
let mut qb = QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM tasks WHERE 1=1");
if let Some(status) = &q.status {
    qb.push(" AND status = ").push_bind(status);
}
if let Some(search) = &q.search {
    let pattern = format!("%{}%", search.trim());
    qb.push(" AND (LOWER(title) LIKE ")
       .push_bind(pattern.clone())
       .push(" OR LOWER(task_number) LIKE ")
       .push_bind(pattern.clone())
       .push(" OR LOWER(description) LIKE ")
       .push_bind(pattern)
       .push(")");
}
qb.push(" LIMIT ").push_bind(per_page).push(" OFFSET ").push_bind(offset);
let items: Vec<Task> = qb.build_query_as().fetch_all(&app.db).await?;
```

- **Apa:** `QueryBuilder` membangun SQL dari potongan + bind nilai.
  `WHERE 1=1` adalah predikat yang selalu benar — hanya supaya potongan
  `AND ...` berikutnya terbaca natural.
- **Mengapa `WHERE 1=1`:** tanpa predikat pembuka, kueri tanpa filter jadi
  `SELECT ... FROM tasks` tapi kueri dengan filter butuh `WHERE`. Pakai
  `WHERE 1=1` di semuanya → satu bentuk kueri untuk semua kasus, kode
  lebih pendek.
- **ORDER BY di-inlineskan (bukan `.push_bind`):** nama kolom dan arah
  sort **bukan nilai** — SQLite tidak bisa bind-kan nama kolom. Karena
  `sort_column`/`order` diambil dari *whitelist* (`title`, `priority`,
  `status`, `updated_at` / `asc`, `desc`), teks SQL-nya tetap aman.
- **Pitfall yang ditemui saat development:** menulis
  `SELECT COUNT(*) FROM tasks AND status = ?` (lupa kata `WHERE`) → error
  SQLite `near "AND": syntax error`. SQL yang dibangun query builder bisa
  dicek dengan log `tracing` saat debug.

## 21. `serde` — request masuk, response keluar

```rust
#[derive(serde::Deserialize)]
pub struct TaskCreate {
    pub project_id: i64,
    pub title: String,
    #[serde(default)]
    pub git_branch: Option<String>,   // absen di JSON = None
    #[serde(default = "default_category")]
    pub category: String,             // absen di JSON = "FEATURE"
}
```

- **Apa:** `Deserialize` membaca JSON → struct. `#[serde(default)]` membuat
  field yang tidak dikirim client tetap valid (jadi `None`/`0`/`""`).
  `#[serde(default = "fn")]` memakai nilai default khusus (status baru harus
  `TODO`, kategori `FEATURE`, dsb. — sesuai SRS).
- **`#[serde(deny_unknown_fields)]` di `SettingsInput`:** key yang tidak
  dikenal (`{"git_commit_limit": 99}`) ditolak 422 — sesuai SRS FR-011
  (kunci setting *tertutup*).
- **Aliran data:** browser JSON → Axum `Json(TaskCreate)` → field → SQL.
  Arah sebaliknya: `Task` (FromRow + Serialize) → JSON → frontend.
  Tipe TypeScript di `frontend/src/types/api.ts` **mirror** struktur ini;
  backend adalah sumber kebenaran.

## 22. HTTP status code yang kita pilih

| Kode | Kapan | Contoh di proyek |
|---|---|---|
| 200 | sukses, ada body | `GET /api/tasks/:id`, `PUT /api/projects/:id` |
| 201 | dibuat | `POST /api/projects`, `POST /api/tasks` (kembalikan baris baru) |
| 204 | sukses, tanpa body | semua `DELETE` |
| 404 | tidak ada | `GET /api/tasks/999` → `NotFound("task")` |
| 409 | benturan state | task number duplikat, transisi status ilegal, hapus project yang masih punya task |
| 422 | input tidak valid | nama kosong, commit hash non-hex, tema unknown |
| 500 | error DB/lain | `AppError::Database(msg)` |

- **Mengapa 201 (bukan 200) untuk POST:** konvensi REST — resource *baru
  lahir*. Frontend memakai status ini untuk menentukan toast.
- **Mengapa 409 untuk transisi status:** data tidak "salah format" —
  task-nya sah, hanya *urutan lifecycle* yang dilanggar (SRS FR-003).
  `INVALID_TRANSITION` + daftar transisi legal ikut di response (lihat
  `errors.rs` varian `Conflict`).

## 23. Validasi: kumpulkan SEMUA error dulu, baru 422

```rust
pub fn validate_project(name, description, repository_url, status) -> Vec<FieldError> {
    let mut errors: Vec<FieldError> = Vec::new();
    if trimmed_name.is_empty() || trimmed_name.len() > 100 {
        errors.push(FieldError { field: "name".into(), reason: "...".into() });
    }
    // ... cek lainnya TANPA return di tengah
    errors
}
```

- **Apa:** setiap fungsi validasi mengembalikan `Vec<FieldError>` (bukan
  berhenti di error pertama). Handler menggabungkan vec-nya; kalau tidak
  kosong → `AppError::Validation(errors)` → 422 dengan `details[]` berisi
  **semua** field bermasalah.
- **Mengapa:** frontend menampilkan pesan per field; fail-fast membuat user
  memperbaiki satu error, submit, baru tahu error berikutnya — lambat dan
  menjengkelkan. Spec API memang mensyaratkan `details[]` lengkap.
- **Contoh aturan yang diimplementasi (mirror SRS + OQ-017):**
  - `validate_git_branch` → setelah trim: 1–100 char, pola
    `[A-Za-z0-9/._-]` (referensi manual, bukan integrasi Git).
  - `validate_commit_hash` → trim; kosong = `None` (NULL di DB);
    selain itu harus `[0-9a-fA-F]{1,64}` — pakai
    `bytes().all(|b| b.is_ascii_hexdigit())` (satu baris, clippy-sehat).
  - `is_valid_date` → `YYYY-MM-DD` + tanggal benar-benar ada (mis.
    `2026-02-31` ditolak).

## 24. `AppError` + `IntoResponse` — satu tempat untuk semua error

```rust
#[derive(Debug)]
pub enum AppError {
    Validation(Vec<FieldError>),   // 422
    NotFound(&'static str),        // 404
    Conflict { code: &'static str, message: String }, // 409
    Database(String),              // 500
    Internal(String),              // 500
}

impl From<sqlx::Error> for AppError {
    fn from(error: sqlx::Error) -> Self {
        match error {
            sqlx::Error::RowNotFound => AppError::NotFound("row"),
            _ => AppError::Database(error.to_string()),
        }
    }
}

impl IntoResponse for AppError { /* map tiap varian → (StatusCode, Json<envelope>) */ }
```

- **Apa:** satu enum = semua kegagalan handler. `?` di handler otomatis
  mengubah `sqlx::Error` → `AppError` (via `From`). Axum memetakan
  `AppError` → HTTP lewat `IntoResponse` (envelope standar
  `{"error": {"code", "message", "details"}}` — satu format, frontend
  tinggal membaca satu bentuk).
- **Mengapa enum, bukan banyak type error:** satu tempat untuk
  diagnosa; compiler memaksa semua varian ditangani di `IntoResponse`.
- **Catatan development awal:** varian `Conflict` pernah ditulis dengan
  `#[derive(thiserror::Error)]` — pesan `#[error(...)]` tidak cocok
  dengan fieldnya, jadi derive dihapus dan error tetap mengalir lewat
  `IntoResponse` (thiserror bukan prasyarat proyek ini).

## 25. Transisi status tugas (FR-003) + aturan otomatis

```rust
const ALLOWED_TRANSITIONS: [&[&str; 4]; 6] = [
    &["IN_PROGRESS", "BLOCKED", "CANCELLED"],   // TODO
    &["IN_REVIEW", "BLOCKED", "TODO"],          // IN_PROGRESS
    &["IN_PROGRESS", "COMPLETED", "CANCELLED"], // IN_REVIEW
    &["IN_PROGRESS", "CANCELLED"],              // BLOCKED
    &[],                                        // COMPLETED = terminal
    &[],                                        // CANCELLED = terminal
];
```

- `update_task`: kalau `input.status != current.status`, periksa ada di
  daftar → tidak ada = 409 `INVALID_TRANSITION` + daftar yang legal.
  Status sama = no-op (selalu boleh).
- **Aturan otomatis COMPLETED** (A-05): saat status baru `COMPLETED`,
  backend memaksa `progress = 100` dan mengisi `actual_end_date` dengan
  tanggal hari ini kalau belum diisi. Frontend tidak boleh menghitung
  metrik bisnis sendiri — aturan hidup di satu tempat (backend).
- **Task baru wajib `TODO`:** `create_task` menolak status lain (422) —
  tidak ada task "langsung selesai".

## 26. Transactions & integritas

- `create_task` memeriksa `SELECT COUNT(*) FROM projects WHERE id = ?`
  **sebelum** INSERT — jika 0 → 404 (FK tidak boleh mengacu project
  hantu; SRS: "task tidak boleh merujuk project tidak ada").
- Penghapusan project dengan task masih ada → 409 `PROJECT_HAS_TASKS`
  (A-03: hapus dulu task-nya; tidak ada orphan silent).
- Setiap statement di atas dijalankan di pool koneksi tunggal
  (`max_connections(1)`, NFR-003) — praktisnya sudah terurutan, jadi
  transaksi eksplisit (`BEGIN`/`COMMIT`) belum diperlukan di Phase 2.
  Jika modul work log (Phase 3) menulis dua tabel sekaligus, di situlah
  `pool.begin()` dipakai.
- Cascade `work_logs`/`attachments` sudah ada di skema (ON DELETE CASCADE
  di migration) — hapus task → log terhapus otomatis oleh SQLite.

## 27. Dashboard — agregasi SQL, bukan frontend

```rust
// Overdue (A-01): target_end_date sebelum hari ini DAN status belum
// terminal. "hari ini" dihitung backend (chrono::Local::now()) karena
// A-09: zona waktu host adalah acuan.
let today = validate::today_local();
let overdue: i64 = sqlx::query_scalar(
    "SELECT COUNT(*) FROM tasks WHERE target_end_date IS NOT NULL AND target_end_date < ? AND status NOT IN ('COMPLETED','CANCELLED')",
).push_bind(today).fetch_one(&app.db).await?;
```

- **Apa:** semua angka dashboard (`total_projects`, `tasks_by_status`,
  `overdue`, deret 7-hari, `recent_tasks`) dihitung **di SQLite** dalam
  satu handler. Frontend hanya merender JSON — tidak ada komputasi
  metrik bisnis di sisi browser (brief §7).
- **Deret 7 hari:** loop 6→0 hari, tiap titik = `minutes` + `log_count`
  (masih 0 sampai Phase 3 menambah work log — bentuk respons tetap final
  sejak sekarang, frontend tidak berubah di Phase 3).
- **Refresh:** frontend memakai TanStack Query; setiap mutasi
  create/update/delete memanggil `invalidateQueries(["tasks"] |
  ["projects"] | ["dashboard"])` → angka di dashboard otomatis
  ter-refresh tanpa reload.

## 28. Settings — SQLite sebagai source of truth tema

```rust
// GET: gabung nilai tersimpan dengan default; belum ada baris = default.
let stored: Option<(String,)> = sqlx::query_scalar(
    "SELECT value FROM application_settings WHERE key = 'theme'")
    .fetch_optional(&app.db).await?;

// PUT: UPSERT — insert jika belum ada, update jika sudah.
sqlx::query(
    "INSERT INTO application_settings (key, value) VALUES (?, ?)
     ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = strftime('%Y-%m-%dT%H:%M:%SZ','now')")
    .bind("theme").bind(theme).execute(&app.db).await?;
```

- **Apa:** tema disimpan di tabel `application_settings` (key/value) —
  **bukan** localStorage (brief §8). `ON CONFLICT ... DO UPDATE` (UPSERT)
  satu statement menangani "pertama kali" dan "ubah nilai" sekaligus.
- **Validasi:** `theme` harus `dark`|`light` (konstanta `THEMES` di
  `validate.rs`), selain itu 422. Key tidak dikenal → 422
  (`deny_unknown_fields`).
- **Aliran:** frontend load → `GET /api/settings` → terapkan ke
  `document.documentElement` (class `dark`) → user klik Light →
  `PUT /api/settings` + terapkan instan (tanpa reload) → SQLite
  menyimpan → restart backend / refresh browser tetap Light.

## 29. Hasil belajar Phase 2 (ringkasan konsep baru)

1. **Extractor `Query<T>`** — query string → struct otomatis (bagian 18).
2. **`QueryBuilder`** — filter dinamis, `WHERE 1=1`, whitelist ORDER BY (bagian 20).
3. **`Option` + `fetch_optional`** — 404 yang alami: `Some`/`None` (bagian 19).
4. **enum error + `From` + `IntoResponse`** — satu pipa error → HTTP (bagian 24).
5. **`Vec<FieldError>`** — validasi tanpa fail-fast (bagian 23).
6. **`chrono::Local::now()`** — tanggal lokal host untuk aturan "today" (bagian 27);
   catatan: percobaan algorithm civil-date buatan sendiri ternyata
   meleset di kasus leap year — pakai crate yang terawat, jangan
   hitung ulang tanggal dengan tangan.
7. **clippy sebagai tutor** — `too_many_arguments` memicu refactor
   12-argumen jadi struct `TaskFields` (satu argumen, lebih terbaca).

## 30. Cara frontend bicara dengan Axum (peta lengkap)

```
browser (React + TanStack Query)
  │  fetch("http://127.0.0.1:3000/api/tasks?status=IN_PROGRESS&per_page=100")
  ▼
Axum: CORS (origin Vite diizinkan) → TraceLayer
  ▼
extractor: State(app) · Query(TaskQuery) · Path<i64> · Json(TaskCreate)
  ▼
handler: validasi → SQLx (SQLite) → AppError? → Json<T>
  ▼
browser: 2xx → render + cache query · 4xx/5xx → ApiError dengan envelope
         {"error": {code, message, details[]}} → toast / field errors
```

- Satu satu-satunya tempat frontend menyentuh HTTP:
  `frontend/src/services/api.ts` (helper `request()`). Halaman hanya
  memanggil fungsi ber-tipe (`listTasks`, `createTask`, ...).
- Kesalahan validasi 422 memuat `details[]` — dialog form bisa
  menampilkan pesan per field (backend tetap otoritas; Zod di frontend
  hanya mempercepat umpan balik).

---
## Fase 3 — Work Log, Attachment, dan Uji (bagian 31–36)

Bagian ini menjelaskan kode Phase 3 yang benar-benar ada di `backend/`.

## 31. Work log: INSERT + validasi tanpa fail-fast (`handlers.rs`, `validate.rs`)

Work log adalah tabel kecil: `id, task_id, activity_date, description, duration_minutes, created_at, updated_at`.
Handler-nya di `handlers.rs::create_work_log` mengikuti pola yang sama dengan task:

```rust
// 1. Task induk harus ada (404).
let task_exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE id = ?")
    .bind(task_id)
    .fetch_one(&app.db)
    .await?;
if task_exists == 0 {
    return Err(AppError::NotFound("task"));
}

// 2. Validasi semua field sekaligus (422 dengan details[] lengkap).
let errors = validate::validate_work_log_fields(
    &input.activity_date,
    &input.description,
    input.duration_minutes,
);
if !errors.is_empty() {
    return Err(AppError::Validation(errors));
}

// 3. INSERT, lalu baca baris barunya untuk respons 201.
sqlx::query("INSERT INTO work_logs (task_id, activity_date, description, duration_minutes)
             VALUES (?, ?, ?, ?)")
    .bind(task_id)
    .bind(&input.activity_date)
    .bind(&description)          // hasil trim()
    .bind(input.duration_minutes)
    .execute(&app.db)
    .await?;
let inserted_id: i64 =
    sqlx::query_scalar("SELECT last_insert_rowid()").fetch_one(&app.db).await?;
```

Tiga hal yang perlu dicatat:

- **`last_insert_rowid()`** — setelah INSERT, SQLite memberi tahu ID baris
  yang baru saja dibuat. Ini cara paling sederhana mengambil identitas baris
  baru (SQLite ≥ 3.35 juga mendukung `RETURNING id`, tapi `last_insert_rowid()`
  lebih eksplisit untuk pemula).
- **Validasi "kumpulkan semua" (`validate.rs`)** — fungsi
  `validate_work_log_fields` mengembalikan `Vec<FieldError>`, bukan berhenti
  di error pertama. Alasannya UX: form menampilkan *semua* field yang salah
  sekaligus, bukan satu per satu (SRS: respons 422 memuat `details[]`).

```rust
pub fn validate_work_log_fields(activity_date: &str, description: &str, duration_minutes: i64)
    -> Vec<FieldError>
{
    let mut errors = Vec::new();
    if !is_valid_date(activity_date) { ... }        // YYYY-MM-DD valid (chrono)
    if description.trim().len() > 2000 { ... }      // trim dulu, baru ukur
    if !(1..=1440).contains(&duration_minutes) { ... } // satu hari penuh = maksimal
    errors
}
```

- **Tanggal lewat `chrono`** (bagian 28): `is_valid_date` memparse string
  `YYYY-MM-DD` dengan `chrono::NaiveDate::parse_from_str` — string seperti
  `2026-02-30` ditolak otomatis.

### UPDATE dan DELETE

`update_work_log` memblokir perubahan `task_id` (422) karena asosiasi log ke
task bersifat tetap (SRS FR-005), lalu memakai SQL biasa:

```rust
sqlx::query("UPDATE work_logs SET activity_date = ?, description = ?, duration_minutes = ?
             WHERE id = ?")
    .bind(...)
    .bind(log_id)
    .execute(&app.db)
    .await?;
```

`delete_work_log` = `DELETE FROM work_logs WHERE id = ?` + cek
`rows_affected()` (0 baris terhapus = 404). Keduanya mengikuti pola bagian 19.

### Log yang tumpang tindih

SRS A-02 tidak melarang dua log di hari yang sama (mis. dua sesi kerja di
tanggal identik), jadi **tidak ada** aturan blocking overlap. Dua log dengan
`activity_date` sama tetap legal — total durasi per hari di dashboard
tetap benar karena dihitung `SUM` di SQL.

## 32. Agregasi durasi di SQL (`handlers.rs::dashboard`, `get_task`)

Prinsip brief §7: angka bisnis dihitung **di backend**, bukan di React.
Tiga bentuk agregasi yang dipakai:

```sql
-- Total menit per task (subquery skalar; COALESCE → 0 jika belum ada log)
SELECT t.*, COALESCE((SELECT SUM(dl.duration_minutes)
                      FROM work_logs dl WHERE dl.task_id = t.id), 0) AS total_minutes
FROM tasks t;

-- Aktivitas 7 hari terakhir (loop di Rust, satu query per hari)
SELECT COALESCE(SUM(duration_minutes), 0), COUNT(*)
FROM work_logs WHERE activity_date = ?;

-- Ringkasan proyek: total menit seluruh task di proyek
SELECT p.id AS project_id, p.name,
       COALESCE((SELECT SUM(dl.duration_minutes) FROM work_logs dl
                 JOIN tasks t2 ON t2.id = dl.task_id
                 WHERE t2.project_id = p.id), 0) AS total_minutes
FROM projects p;
```

- **`COALESCE(..., 0)`** — `SUM` atas himpunan kosong menghasilkan `NULL`,
  dan field `total_minutes` di Rust bertipe `i64` (bukan `Option`). Tanpa
  COALESCE, task tanpa log akan gagal decode.
- Loop 7 hari di Rust (bukan `GROUP BY` + `DATE`) dipilih karena mudah
  dibaca dan 7 query kecil itu murah (index di `activity_date` — lihat
  migrasi 003). Hari tanpa log tetap muncul dengan `0` (brief §7: grafik
  harus lengkap 7 titik).

## 33. Multipart upload (`handlers.rs::upload_attachment`)

Axum punya extractor `Multipart` (tidak menambah crate baru — `axum`
sudah memuatnya):

```rust
pub async fn upload_attachment(
    State(app): State<AppState>,
    Path(task_id): Path<i64>,
    mut multipart: axum::extract::Multipart,
) -> Result<(StatusCode, Json<Attachment>), AppError> {
    ...
    let mut data: Vec<u8> = Vec::with_capacity(1024);
    while let Some(mut field) = multipart.next_field().await? {
        if field.name().unwrap_or("") != "file" { continue; } // part lain diabaikan
        let filename = field.file_name().unwrap_or("").to_string();
        ...
        while let Some(chunk) = field.chunk().await? {
            data.extend_from_slice(&chunk);
            if data.len() > max_bytes {
                return Err(AppError::FileTooLarge); // 413, bytes dibuang
            }
        }
    }
```

Poin-poin penting:

- **`next_field()`** — body multipart adalah rangkaian part (`name`,
  `file`, dsb.). Kita cari part bernama `file`; yang lain diabaikan.
- **`field.chunk()`** — membaca byte per byte (streaming), bukan memuat
  seluruh body sekaligus. Cek ukuran dilakukan *setiap chunk*: begitu
  melewati batas (25 MB dari `app.config.limits`), berhenti membaca dan
  balas 413 — sisa body dibuang, tidak ada yang ditulis ke disk.
- **Eskalasi error** (tertulis di doc handler): task tidak ada → 404,
  field hilang → 422, batas 20 file → 409 CONFLICT, ekstensi tak dikenal
  → 415, ukuran → 413, disk error → 500 STORAGE_ERROR. Urutan pengecekan
  penting: 415 diputuskan dari *metadata* part, sebelum byte dibaca.

## 34. Nama file aman & path validation (`validate.rs`)

Tiga aturan keamanan (SRS FR-007, NFR-012):

**1. Nama di disk tidak pernah dari user.** Nama aslinya hanya metadata
yang di-sanitize; file disimpan dengan UUID v4 yang digenerate server:

```rust
pub fn new_storage_key(task_id: i64, extension: &str) -> String {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| std::io::Read::read_exact(&mut file, &mut bytes))
        .expect("read OS randomness (storage key)");
    bytes[6] = (bytes[6] & 0x0f) | 0x40; // bit versi 4 (RFC 4122)
    bytes[8] = (bytes[8] & 0x3f) | 0x80; // bit varian
    format!("{task_id}/{hex4(&bytes)}.{extension}")
    // → "2/9f2c…b1.png"
}
```

UUID dari entropi OS (tanpa dependensi `uuid` crate — bagian 21 menjelaskan
`/dev/urandom`) membuat path traversal **mustahil secara struktural**:
string yang kita tulis ke disk tidak pernah diturunkan dari input user.
Ekstensinya divalidasi terhadap allow-list 13 ekstensi
(`validate::ALLOWED_EXTENSIONS`), dan MIME type diturunkan dari ekstensi
yang valid itu — **bukan** dari header `Content-Type` client.

**2. Sanitasi nama asli** (`sanitize_filename`) — membuang path component
dan karakter kontrol:

```rust
pub fn sanitize_filename(name: &str) -> String {
    let last_component = name
        .rsplit(['/', '\\'])     // "../evil" atau "..\\evil" → tinggal "evil"
        .next()
        .filter(|c| !c.is_empty())
        .unwrap_or(name);
    last_component.chars().filter(|c| !c.is_control()).collect::<String>()
        .trim().to_string()
}
```

Nama ini hanya dipakai di DB (metadata) dan di header `Content-Disposition`
saat download.

**3. Download memverifikasi path tetap di dalam direktori storage:**

```rust
let base_dir = std::path::absolute(&app.config.attachment_dir)?;
let file_path = base_dir.join(&row.storage_key);
if !file_path.starts_with(&base_dir) {
    return Err(AppError::Storage("resolved path escapes the storage directory".into()));
}
```

`starts_with` di `Path` (bukan di string) membandingkan *komponen* path,
bukan prefix teks — jadi `data/attachments` tidak dianggap prefix dari
`data/attachments-evil`. Defense-in-depth: karena key-nya UUID, check ini
sebenarnya tidak akan pernah gagal, tapi biarkan guard-nya tetap ada.

## 35. Konsistensi file ↔ database (`db.rs::reconcile_orphan_attachments`)

Window kegagalan: file sudah ter-write ke disk, tapi INSERT-nya gagal
(power loss, disk penuh, constraint). Hasilnya "orphan file". Dua lapis
perlindungan:

**Lapis 1 — rollback di handler.** Jika INSERT gagal, file yang baru
ditulis langsung dihapus:

```rust
.execute(&app.db)
.await
.inspect_err(|_error| {
    // Database gagal: kembalikan filenya agar tidak ada orphan.
    let _ = std::fs::remove_file(&file_path);
})?;
```

`inspect_err` menjalankan closure hanya saat error (untuk *side effect*),
lalu error aslinya tetap dipropagasi dengan `?`. Beda dengan `map_err`
(yang *mengganti* nilai error) — di sini kita ingin error asli tetap
mengalir, sambil membersihkan file dulu.

**Lapis 2 — rekonsiliasi saat startup** (`db.rs`, dipanggil di `main.rs`
sebelum router dibangun):

```rust
pub async fn reconcile_orphan_attachments(pool: &SqlitePool, attachment_dir: &str) {
    let known_keys: Vec<String> =
        sqlx::query_scalar("SELECT storage_key FROM attachments").fetch_all(pool).await...;
    let known: HashSet<String> = known_keys.into_iter().collect();

    // Jalan dua level: <task_id>/<file>; lewati folder quarantine.
    for entry in std::fs::read_dir(base)? { /* task folder */ }
    for file in std::fs::read_dir(task_folder)? {
        if !known.contains(&file.name()) {
            // pindahkan (bukan hapus) ke orphan-quarantine/<file>-<unix_ts>
            std::fs::rename(&path, &quarantine_path);
        }
    }
}
```

Pilihannya: **pindahkan ke quarantine, jangan hapus** — data pengguna
tidak boleh hilang karena bug aplikasi. Gagal pindah hanya di-`tracing::warn!`
(tidak fatal). Direktori yang belum ada = no-op (belum ada upload).

## 36. Integration test untuk endpoint baru (`tests/`)

Pola dari `tests/common/mod.rs` (bagian 24 masih berlaku) — satu aplikasi
per test, di tempdir:

```rust
let tmp = tempfile::tempdir()?;
let app = build_test_app(tmp.path()).await;      // DB + attachment dir di tmp
let client = reqwest::Client::new();
```

Dua test file baru:

- `tests/work_logs.rs` (10 test) — CRUD + validasi (deskripsi kosong →
  422, tanggal `2026-02-30` → 422, durasi 0/1441 → 422, task 9999 → 404,
  log 9999 → 404, `task_id` di PUT → 422) + agregasi (3 log →
  `total_minutes` di `GET /api/tasks/:id` = jumlahannya).
- `tests/attachments.rs` (12 test) — upload PNG valid (201 + baris di DB +
  file di disk), file 26 MB (dibuat dengan `vec![0u8; 26 * 1024 * 1024]`)
  → 413 dan **tidak** ada file di disk, ekstensi `.exe` → 415, task tak
  dikenal → 404, batas 20 file → 409, download (content-type +
  `Content-Disposition` benar), hapus (baris + file hilang), file fisik
  dihapus manual → download 404 STORAGE tapi baris tetap, filename
  `../../etc/passwd.png` → metadata tersanitasi, dan storage key tak
  pernah mengandung `..`.

Aturan penting brief §9: **test tidak boleh menyentuh data produksi.**
Semua test memakai `tempfile::tempdir()` untuk DB dan attachment dir,
jadi `data/sdlc-tracker.sqlite` asli tidak pernah disentuh.

### Test multipart tanpa file asli

`reqwest` bisa mengirim multipart dari memori:

```rust
let form = reqwest::multipart::Form::new()
    .text("file", reqwest::multipart::Part::bytes(png_bytes).file_name("shot.png"))
    .to_string();
client.post(url)
    .header("content-type", format!("multipart/form-data; boundary={form}"))
    .body(form)
    .send().await
```

Untuk test 26 MB, membuat `Vec<u8>` kosong seukuran itu jauh lebih murah
daripada menulis file 26 MB ke disk.

---
## Fase 4 — Reporting & Export (bagian 37–40)

Semua kode di `backend/src/reports.rs` — satu modul untuk dataset +
tiga renderer + empat handler. Prinsip penting: **satu dataset,
tiga renderer** (FR-010: konten tiga format harus identik).

## 37. Dataset laporan + aturan inclusion A-06 (`reports.rs`)

Sebelum render apa pun, kita kumpulkan semua data menjadi struct biasa
(`ReportData`) — renderer tidak pernah menyentuh database.

```rust
/// A-06 sebagai SQL: task masuk scope bila punya log dalam periode
/// ATAU masih open (bukan COMPLETED/CANCELLED) dan dibuat/diupdate
/// dalam periode.
const A06_SCOPE: &str = "EXISTS (SELECT 1 FROM work_logs w WHERE w.task_id = t.id
                          AND w.activity_date BETWEEN ? AND ?)
                     OR (t.status NOT IN ('COMPLETED', 'CANCELLED')
                          AND (date(t.created_at) BETWEEN ? AND ?
                               OR date(t.updated_at) BETWEEN ? AND ?))";
```

Dua query kecil, tanpa N+1:

```sql
-- 1. task in-scope per proyek (urutan FR-010: proyek by name, task by nomor)
SELECT p.name AS project_name, ..., t.task_number, t.title, ...
  FROM tasks t JOIN projects p ON p.id = t.project_id
 WHERE <A06_SCOPE>
 ORDER BY p.name COLLATE NOCASE, t.task_number;

-- 2. log dalam periode milik task in-scope
SELECT w.activity_date, w.description, w.duration_minutes, t.task_number
  FROM work_logs w JOIN tasks t ON t.id = w.task_id
 WHERE w.activity_date BETWEEN ? AND ? AND <A06_SCOPE>
 ORDER BY w.activity_date, w.id;
```

Lalu grouping di Rust: log dikelompokkan per `task_number` dengan
`HashMap<String, Vec<ReportLog>>`, task dikelompokkan per proyek sambil
menjumlahkan `total_minutes`. Karena semua list sudah ter-`ORDER BY`,
grouping "ikut urutan insert" menghasilkan susunan yang sama dengan
FR-010 tanpa sort kedua.

Validasi range (`resolve_report_range`) memetakan aturan API-022:
tanpa parameter → default A-09 (Senin ISO minggu ini .. hari ini,
dihitung dengan `chrono::Local::now().date_naive()` +
`weekday().num_days_from_monday()`); `from > to` → 400; span > 370 hari
→ 400; tanggal tak valid (mis. `2026-02-30`) → 400. Semua memakai
`AppError::BadRequest` (baru di Phase 4 — lihat bagian 38).

## 38. Error baru: 400 dan 500-EXPORT (`errors.rs`)

Dua varian baru ditambahkan ke `AppError`:

```rust
AppError::BadRequest(String)   // 400, code "BAD_REQUEST" (report range buruk)
AppError::ExportFailed(String) // 500, code "EXPORT_FAILED" (render gagal)
```

Pola-nya sama dengan bagian 20: satu match arm di `IntoResponse`,
handler tetap hanya menulis `return Err(AppError::...)`.

## 39. Markdown & XLSX (string assembly + `rust_xlsxwriter`)

### Markdown — tanpa library apa pun (FR-010 eksplisit)

Hanya `String::push_str`. Dua aturan escape penting (brief §6):

```rust
fn md_cell(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', "<br>")
}
```

- `|` di dalam sel harus di-escape (`\|`) agar tabel tidak rusak.
- Newline di deskripsi diganti `<br>` — GitHub Markdown merender
  `<br>` di dalam sel, tapi newline mentah akan memecah baris tabel.

### XLSX — `rust_xlsxwriter` (ADR-005)

Tiga sheet sesuai API-023: **Summary, Tasks (project grouped), Work Logs**.
Hal-hal yang diminta brief §5:

```rust
let mut workbook = Workbook::new();
let summary = workbook.add_worksheet();
summary.write_string(0, 0, "Personal SDLC Tracker — Activity Report")?;

// Header tebal + abu-abu, beku di baris pertama, autofilter aktif.
let header = Format::new().set_bold().set_background_color("D9D9D9");
tasks_sheet.write_string_with_format(0, col, name, &header)?;
tasks_sheet.set_freeze_panes(1, 0)?;          // beku header row
tasks_sheet.autofilter(0, 0, last_row, 12)?; // filter di semua kolom
tasks_sheet.set_column_width(col, 36.0)?;    // lebar kolom wajar

// Tanggal sebagai NILAI tanggal (bukan teks): serial Excel + format tampilan.
let date_fmt = Format::new().set_num_format("yyyy-mm-dd");
sheet.write_datetime_with_format(row, col, &naive_date, &date_fmt)?;

// Durasi & progress sebagai ANGKA (bukan string).
sheet.write_number(row, col, minutes as f64)?;

// Serialisasi ke memori — endpoint langsung streaming, tidak ke disk.
let bytes: Vec<u8> = workbook.save_to_buffer()?;
```

Catatan: `NaiveDate` bisa masuk `write_datetime_with_format` karena kita
aktifkan feature `chrono` di Cargo.toml — tanggal jadi sel tanggal asli
(Excel/LibreOffice memperlakukannya sebagai date, bisa di-sort/di-filter).

## 40. PDF dengan `printpdf` + response download (bagian 40)

### Model printpdf (ADR-006)

printpdf itu low-level: sebuah halaman = daftar `Op` (operator konten).
Tidak ada "table" bawaan — tabel, wrap teks, dan pagination kita tulis
sendiri (itulah trade-off yang dicatat di ADR-006: *"PDF layout is
hand-rolled pagination"*).

```rust
let mut pdf = PdfDocument::new("Judul dokumen");
for ops in pages {
    let page = PdfPage::new(Mm(210.0), Mm(297.0), ops); // A4 portrait
    pdf.with_pages(vec![page]);
}
let bytes = pdf.save(&PdfSaveOptions::default(), &mut warnings);
```

Operasi yang dipakai di laporan (semua di `reports.rs::render_pdf`):

| Op | Fungsi di laporan |
|---|---|
| `Op::SetTextCursor` + `Op::SetFont` + `Op::ShowText` (dikelilingi `StartTextSection`/`EndTextSection`) | satu baris teks |
| `Op::DrawRectangle` | pita header tabel (isi abu-abu) |
| `Op::DrawLine` + `Op::SetOutlineThickness`/`SetOutlineColor` | garis pemisah tabel |
| `PdfFontHandle::Builtin(BuiltinFont::Helvetica / HelveticaBold)` | font base-14, TIDAK di-embed — file PDF tetap kecil |

Tiga keputusan desain penting:

1. **Koordinat dibalik.** printpdf mengukur `y` dari BAWAH halaman;
   layout kita lebih mudah ditulis dari ATAS. Solusi: `PAGE_H - y`
   setiap kali menempatkan teks.
2. **Tidak memotong baris tabel.** Setiap baris tabel dihitung dulu
   tingginya (`wrap_text` per sel, ambil max). Bila `y + tinggi >
   batas bawah`, halaman di-flush dan halaman baru dimulai dengan
   **header tabel di-gambar ulang** (aturan BACKEND_ARCH §1).
3. **Karakter non-Latin-1 jadi `?`.** Font base-14 tidak embed —
   Helvetica hanya bisa Latin-1. `pdf_safe()` mengganti karakter di
   luar rentang itu dengan `?`, jadi emoji/karakter aneh tidak merusak
   file PDF (brief §4).

### Response download (semua format)

Pola yang sama dengan `download_attachment` di bagian 24, tapi
body-nya hasil render di memori (bukan file di disk):

```rust
fn export_response(content_type: &str, filename: &str, bytes: Vec<u8>) -> Result<Response, AppError> {
    axum::response::Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_DISPOSITION, format!("attachment; filename=\"{filename}\""))
        .header(header::CONTENT_LENGTH, bytes.len().to_string())
        .body(axum::body::Body::from(bytes))
        ...
}
```

`Content-Disposition: attachment` + filename `sdlc-report_{from}_{to}.{ext}`
(API-022) membuat browser langsung menyimpan file, bukan membukanya.
Nama file aman karena `from`/`to` sudah divalidasi `YYYY-MM-DD` —
tidak ada input mentah yang masuk ke header.

## 41. Test export tanpa file di disk (`tests/reports.rs`)

13 test, semua di temp database (brief §9: jangan sentuh data produksi):

- **Range:** empty DB, multi-proyek/status, filter date range,
  aggregasi durasi, `from > to`, tanggal buruk, span 400 hari,
  hanya `from` tanpa `to` → semua 400 dengan `BAD_REQUEST`.
- **Markdown:** signature konten (header → summary → per-project →
  footer), escape `|`, newline jadi `<br>`, periode kosong tetap
  menghasilkan section "No recorded activity", default A-09 terlihat
  di label periode.
- **XLSX:** status 200, Content-Type `spreadsheetml`, body dimulai
  `PK\x03\x04` (signature ZIP — .xlsx memang ZIP), file tetap valid
  untuk periode kosong.
- **PDF:** signature `%PDF` + marker `%%EOF`; dataset 60 task
  menghasilkan **multi-page** (hitung jumlah `/Type /Page`);
  karakter unicode + deskripsi sangat panjang tidak merusak file.

Catatan untuk debug: konten xlsx/pdf tidak di-decode dalam test
(regresi tingkat signature sudah cukup di level Rust); validasi
mendalam "bisa dibuka" dilakukan lewat smoke test browser + membuka
file-nya (brief §14).
