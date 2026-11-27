use std::collections::HashMap;

use axum::extract::State;
use axum::Extension;
use minijinja::context;

use crate::error::HResult;
use crate::render::Page;
use crate::services::analytics;
use crate::session::Session;
use crate::state::AppState;

pub async fn index(State(st): State<AppState>, Extension(sess): Extension<Session>) -> HResult {
    let data = {
        let conn = st.db();
        analytics::dashboard_stats(&conn)?
    };
    let args = HashMap::new();
    Page { state: &st, session: &sess, endpoint: "dashboard.index", args: &args }.render(
        "dashboard.html",
        context! {
            stats => data.stats,
            recent_bills => data.recent_bills,
            top_products => data.top_products,
            daily_revenue => data.daily_revenue,
        },
    )
}
