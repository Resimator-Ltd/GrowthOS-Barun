//! The owner's own settings. The rest of the screen comes with step 1.9.

use axum::{Extension, Json};
use growthos_domain::WorkspaceId;
use serde::Serialize;
use utoipa::ToSchema;

use crate::Shared;
use crate::auth::Owner;
use crate::problem::Problem;

/// Day, night, or whichever it is outside.
#[derive(Clone, Copy, Serialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum Look {
    Day,
    Night,
    Auto,
}

#[derive(Clone, Copy, Serialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum Language {
    En,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OwnerSettings {
    look: Look,
    language: Language,
}

/// The settings of the signed in owner.
#[utoipa::path(get, path = "/settings", responses((status = 200, body = OwnerSettings)))]
pub(crate) async fn settings(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
) -> Result<Json<OwnerSettings>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let (look, language) = sqlx::query_as("select look, language from app.members where id = $1")
        .bind(owner.member)
        .fetch_one(work.connection())
        .await?;
    Ok(Json(OwnerSettings { look, language }))
}
