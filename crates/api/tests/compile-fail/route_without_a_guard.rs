// A route says who may use it, with `Guarded::open` or `Guarded::owner`, or it is not a route.
use growthos_api::routing::Api;

#[utoipa::path(get, path = "/secrets", responses((status = 200)))]
async fn secrets() -> &'static str {
    "for everyone, by accident"
}

fn main() {
    let _ = Api::new().route(utoipa_axum::routes!(secrets));
}
