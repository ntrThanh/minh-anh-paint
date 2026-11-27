use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::Extension;
use minijinja::context;

use crate::error::HResult;
use crate::render::Page;
use crate::services::analytics;
use crate::session::Session;
use crate::state::AppState;

pub async fn index(
    State(st): State<AppState>,
    Extension(sess): Extension<Session>,
    Query(args): Query<HashMap<String, String>>,
) -> HResult {
    let now = crate::util::now_local();
    let date_from = args
        .get("date_from")
        .cloned()
        .unwrap_or_else(|| (now - chrono::Duration::days(30)).format("%Y-%m-%d").to_string());
    let date_to = args.get("date_to").cloned().unwrap_or_else(|| now.format("%Y-%m-%d").to_string());
    let data = {
        let conn = st.db();
        analytics::range(&conn, &date_from, &date_to)?
    };
    Page { state: &st, session: &sess, endpoint: "analytics.index", args: &args }.render(
        "analytics.html",
        context! {
            date_from, date_to,
            daily => data.daily,
            top_products => data.top_products,
            summary => data.summary,
        },
    )
}
