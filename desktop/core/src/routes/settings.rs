use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Json};
use axum::Extension;
use serde_json::{json, Value as J};

use crate::error::HResult;
use crate::services::prefs;
use crate::session::Session;
use crate::state::AppState;

pub async fn get_ui(State(st): State<AppState>) -> HResult {
    Ok(Json(st.ui_prefs()).into_response())
}

/// Lưu thiết lập giao diện. Body: { "zoom"?: số, "dashboard"?: {...} }
pub async fn save_ui(
    State(st): State<AppState>,
    Extension(sess): Extension<Session>,
    headers: HeaderMap,
    body: Bytes,
) -> HResult {
    if let Err(r) = sess.check_csrf_header(&headers) {
        return Ok(r);
    }
    let Some(patch) = serde_json::from_slice::<J>(&body).ok().filter(J::is_object) else {
        return Ok((StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": "Dữ liệu không hợp lệ." }))).into_response());
    };
    let current = st.ui_prefs();
    let saved = prefs::merge_and_save(&st.db(), &current, &patch)?;
    st.set_ui_prefs(saved.clone());

    // Trong app: phóng cả cửa sổ bằng zoom gốc của WebView (bố cục tự sắp xếp lại đúng)
    if patch.get("zoom").is_some() {
        if let Some(window) = &st.window {
            window.set_zoom(prefs::zoom_of(&saved));
        }
    }
    Ok(Json(json!({ "ok": true, "prefs": saved, "native_zoom": st.window.is_some() })).into_response())
}
