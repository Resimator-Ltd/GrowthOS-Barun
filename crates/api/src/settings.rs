//! The owner's own settings.

use axum::{Extension, Json};
use growthos_domain::WorkspaceId;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::Shared;
use crate::auth::Owner;
use crate::body::Body;
use crate::problem::Problem;

/// Day, night, or whichever it is outside.
#[derive(Clone, Copy, Deserialize, Serialize, sqlx::Type, ToSchema)]
#[serde(rename_all = "lowercase")]
#[sqlx(type_name = "text", rename_all = "lowercase")]
pub(crate) enum Look {
    Day,
    Night,
    Auto,
}

#[derive(Clone, Copy, Deserialize, Serialize, sqlx::Type, ToSchema)]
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
    /// Who is signed in.
    email: String,
}

/// The settings of the signed in owner.
#[utoipa::path(get, path = "/settings", responses((status = 200, body = OwnerSettings)))]
pub(crate) async fn settings(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
) -> Result<Json<OwnerSettings>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let (look, language, email) =
        sqlx::query_as("select look, language, email::text from app.members where id = $1")
            .bind(owner.member)
            .fetch_one(work.connection())
            .await?;
    Ok(Json(OwnerSettings {
        look,
        language,
        email,
    }))
}

/// What should change. What is not named stays as it is.
#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SettingsChange {
    look: Option<Look>,
    language: Option<Language>,
}

/// Changes the settings of the signed in owner, at once.
#[utoipa::path(patch, path = "/settings", request_body = SettingsChange, responses((status = 200, body = OwnerSettings)))]
pub(crate) async fn change_settings(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
    Body(change): Body<SettingsChange>,
) -> Result<Json<OwnerSettings>, Problem> {
    let mut work = shared.store.begin(WorkspaceId::FIRST).await?;
    let (look, language, email) = sqlx::query_as(
        "update app.members set look = coalesce($2, look), language = coalesce($3, language)
          where id = $1 returning look, language, email::text",
    )
    .bind(owner.member)
    .bind(change.look)
    .bind(change.language)
    .fetch_one(work.connection())
    .await?;
    work.commit().await?;
    Ok(Json(OwnerSettings {
        look,
        language,
        email,
    }))
}
