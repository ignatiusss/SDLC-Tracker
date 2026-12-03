//! Attachment tests (API-017…020): upload, listing, download, delete,
//! limits, safe filenames, path containment, failure cleanup.

mod common;
use common::app;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

/// Build a multipart/form-data body with a single `file` part.
fn multipart_body(boundary: &str, filename: &str, content_type: &str, contents: &[u8]) -> String {
    let head = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n"
    );
    let tail = format!("\r\n--{boundary}--\r\n");
    format!("{}{}{}", head, String::from_utf8_lossy(contents), tail)
}

async fn request(app: &axum::Router, method: &str, uri: &str, body: Value) -> (StatusCode, Value) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let parsed = if bytes.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&bytes).unwrap_or(json!({}))
    };
    (status, parsed)
}

async fn seed_task(app: &axum::Router) -> i64 {
    let (_, project) = request(
        app,
        "POST",
        "/api/projects",
        json!({ "name": "AttachHost" }),
    )
    .await;
    let project_id = project["id"].as_i64().unwrap();
    let (_, task) = request(
        app,
        "POST",
        "/api/tasks",
        json!({ "project_id": project_id, "title": "Seeded task" }),
    )
    .await;
    task["id"].as_i64().unwrap()
}

/// Upload helper: one `file` part, returned as (status, JSON body).
async fn upload(
    app: &axum::Router,
    task: i64,
    filename: &str,
    content_type: &str,
    contents: &[u8],
) -> (StatusCode, Value) {
    let boundary = "----sdlc-test-boundary";
    let body = multipart_body(boundary, filename, content_type, contents);
    let request = Request::builder()
        .method("POST")
        .uri(format!("/api/tasks/{task}/attachments"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let parsed = if bytes.is_empty() {
        json!({})
    } else {
        serde_json::from_slice(&bytes).unwrap_or(json!({}))
    };
    (status, parsed)
}

#[tokio::test]
async fn upload_list_download_delete_cycle() {
    let (app, dir) = app().await;
    let task = seed_task(&app).await;
    let attachment_root = std::path::Path::new(dir.path()).join("attachments");

    // 1. Upload a valid .txt file → 201 + metadata.
    let (status, created) = upload(&app, task, "notes.txt", "text/plain", b"hello tracker").await;
    assert_eq!(status, StatusCode::CREATED);
    let attachment_id = created["id"].as_i64().unwrap();
    assert_eq!(created["filename_original"], "notes.txt");
    assert_eq!(created["content_type"], "text/plain");
    // Storage key: `<task_id>/<32 hex>.txt` (server-generated, UUID v4).
    let key = created["storage_key"].as_str().unwrap();
    assert!(key.starts_with(&format!("{task}/")));
    assert!(key.ends_with(".txt"));
    let uuid_part = key
        .trim_start_matches(format!("{task}/").as_str())
        .trim_end_matches(".txt");
    assert_eq!(uuid_part.len(), 32, "UUID4 without dashes");
    assert!(uuid_part.bytes().all(|b| b.is_ascii_hexdigit()));

    // The physical file exists inside the task folder.
    let file_path = attachment_root.join(key);
    assert!(file_path.exists());

    // 2. List → the row is there.
    let (status, list) = request(
        &app,
        "GET",
        &format!("/api/tasks/{task}/attachments"),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list.as_array().unwrap().len(), 1);

    // 3. Download → bytes + content type + attachment disposition.
    let download = {
        let req = Request::builder()
            .uri(format!("/api/attachments/{attachment_id}"))
            .body(Body::empty())
            .unwrap();
        app.clone().oneshot(req).await.unwrap()
    };
    assert_eq!(download.status(), StatusCode::OK);
    assert_eq!(
        download.headers().get("content-type").unwrap(),
        "text/plain"
    );
    assert!(download
        .headers()
        .get("content-disposition")
        .unwrap()
        .to_str()
        .unwrap()
        .contains("filename=\"notes.txt\""));
    let bytes = axum::body::to_bytes(download.into_body(), usize::MAX)
        .await
        .unwrap();
    assert_eq!(&bytes[..], b"hello tracker");

    // 4. Delete → 204, row gone, file gone.
    let (status, _) = request(
        &app,
        "DELETE",
        &format!("/api/attachments/{attachment_id}"),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert!(!file_path.exists());
    let (status, _) = request(
        &app,
        "DELETE",
        &format!("/api/attachments/{attachment_id}"),
        json!({}),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // 5. Missing metadata → 404 NOT_FOUND (not STORAGE_ERROR).
    let (status, body) = request(&app, "GET", "/api/attachments/9999", json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "NOT_FOUND");
}

#[tokio::test]
async fn upload_rejects_bad_types_and_unknown_tasks() {
    let (app, _dir) = app().await;
    let task = seed_task(&app).await;

    // .exe (and extension-less files) are not on the allow list → 415.
    let (status, body) = upload(
        &app,
        task,
        "malware.exe",
        "application/octet-stream",
        b"MZ...",
    )
    .await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(body["error"]["code"], "UNSUPPORTED_TYPE");
    let (status, _) = upload(&app, task, "no-extension", "text/plain", b"x").await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);

    // Unknown task → 404 (before the body is even read).
    let (status, _) = upload(&app, 9999, "ok.txt", "text/plain", b"x").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // Missing `file` field (the part is named something else) → 422.
    let no_file_part =
        "--b\r\nContent-Disposition: form-data; name=\"other\"\r\n\r\nx\r\n--b--\r\n";
    let req = Request::builder()
        .method("POST")
        .uri(format!("/api/tasks/{task}/attachments"))
        .header("content-type", "multipart/form-data; boundary=b")
        .body(Body::from(no_file_part.to_string()))
        .unwrap();
    let response = app.clone().oneshot(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn oversized_upload_is_rejected_with_413() {
    // This test app lowers the limit to 1 MB via the temp config, so a
    // slightly-over-1-MiB body exercises the 413 path cheaply.
    let (app, dir) = app_with_upload_limit_mb(1).await;
    let task = seed_task(&app).await;

    let oversized = vec![b'x'; 1024 * 1024 + 1]; // 1 MiB + 1
    let (status, body) = upload(&app, task, "big.png", "image/png", &oversized).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(body["error"]["code"], "FILE_TOO_LARGE");

    // No row, no file on disk (partial upload discarded).
    let (_, list) = request(
        &app,
        "GET",
        &format!("/api/tasks/{task}/attachments"),
        json!({}),
    )
    .await;
    assert!(list.as_array().unwrap().is_empty());
    let task_files = std::fs::read_dir(dir.path().join("attachments").join(task.to_string())).ok();
    assert!(task_files
        .map(|entries| entries.count() == 0)
        .unwrap_or(true));
}

#[tokio::test]
async fn attachment_cap_is_enforced_with_409() {
    let (app, _dir) = app().await;
    let task = seed_task(&app).await;

    // Upload until the cap (max_attachments_per_task = 20 in the test config).
    for index in 0..20 {
        let (_, content) = (index, format!("file {index}"));
        let (status, _) = upload(
            &app,
            task,
            &format!("f{index}.txt"),
            "text/plain",
            content.as_bytes(),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "upload #{index}");
    }
    let (status, body) = upload(&app, task, "f20.txt", "text/plain", b"one too many").await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "CONFLICT");
}

#[tokio::test]
async fn malicious_filename_cannot_escape_storage() {
    let (app, dir) = app().await;
    let task = seed_task(&app).await;

    // A traversal-laden client name is stripped to its last component and
    // the file lands under the task folder with a UUID name.
    let (status, created) = upload(&app, task, "../../etc/evil.txt", "text/plain", b"nope").await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["filename_original"], "evil.txt", "path stripped");

    // The physical file must live inside the attachments dir.
    let key = created["storage_key"].as_str().unwrap();
    let file_path = dir.path().join("attachments").join(key);
    assert!(file_path.starts_with(dir.path().join("attachments")));
    assert!(file_path.exists());

    // And the download resolves safely too.
    let id = created["id"].as_i64().unwrap();
    let req = Request::builder()
        .uri(format!("/api/attachments/{id}"))
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(req).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn missing_physical_file_reports_storage_error() {
    let (app, dir) = app().await;
    let task = seed_task(&app).await;
    let (_, created) = upload(&app, task, "ghost.txt", "text/plain", b"boo").await;
    let id = created["id"].as_i64().unwrap();

    // Delete ONLY the file (the row stays) → download = 404 STORAGE_ERROR.
    let file_path = dir
        .path()
        .join("attachments")
        .join(created["storage_key"].as_str().unwrap());
    std::fs::remove_file(&file_path).unwrap();
    let (status, body) = request(&app, "GET", &format!("/api/attachments/{id}"), json!({})).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "STORAGE_ERROR");
}

// ---------------------------------------------------------------------------
// Oversized upload test (lowered limit via the common helper).
// ---------------------------------------------------------------------------

async fn app_with_upload_limit_mb(
    limit_mb: u32,
) -> (axum::Router, std::sync::Arc<tempfile::TempDir>) {
    common::app_with_limits(limit_mb, 20).await
}
