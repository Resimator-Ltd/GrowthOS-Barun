//! One adapter for each provider of models that Growth OS can connect to, and how the owner connects one.

pub mod anthropic;
mod chat;
pub mod deepseek;
pub mod google;
pub mod mistral;
pub mod openai;

use std::pin::Pin;
use std::sync::Arc;

use growthos_domain::models::Price;
use growthos_domain::{MemberId, Money, ProviderId};
use growthos_gate as gate;
use growthos_store::Work;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::fetch::NoAuthorities;
use crate::models::{Kind, NewModel, Provider, add_model, add_provider, give_key, set_limit};
use crate::vault::{self, Secret, Vault};
use anthropic::Anthropic;
use deepseek::DeepSeek;
use google::Google;
use mistral::Mistral;
use openai::OpenAi;

/// What Growth OS knows of a provider. None of it is typed in: a wrong place would let personal data out of the EU,
/// and a wrong address would give a key away (R-20, F72).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Known {
    pub name: &'static str,
    /// Whether personal data may go there (R-20).
    pub hosted_in_eu: bool,
    /// It runs in Norway, Iceland, Liechtenstein or Switzerland too, which counts as in the EU (F24).
    pub also_in_efta: bool,
    /// What the provider calls each one, and what it costs.
    pub models: &'static [(&'static str, Price)],
}

/// Why a key was not taken. Never in the words of the provider, because they can repeat the key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotTaken {
    /// It is wrong, or no longer valid.
    Refused,
    /// The key is right, but there is no money in the account, or a limit there is reached.
    NoMoney,
    /// The key is right, but may not do this.
    NotAllowed,
    /// The key is right, and works only together with the name of a workspace, for which there is no place here.
    ForManyWorkspaces,
    /// The provider did not answer, or not clearly. That says nothing about the key.
    NoAnswer,
}

/// A provider that the owner can connect.
pub trait Connects: Provider {
    fn known(&self) -> Known;

    /// Tries a key. It asks no model, so it costs nothing.
    fn try_key<'a>(
        &'a self,
        key: &'a Secret,
    ) -> Pin<Box<dyn Future<Output = Result<(), NotTaken>> + Send + 'a>>;
}

/// Every provider that Growth OS can connect to, by name.
///
/// # Errors
///
/// This machine has no list of trusted authorities.
pub fn all() -> Result<Vec<Arc<dyn Connects>>, NoAuthorities> {
    Ok(vec![
        Arc::new(Mistral::new()?),
        Arc::new(OpenAi::new()?),
        Arc::new(Anthropic::new()?),
        Arc::new(DeepSeek::new()?),
        Arc::new(Google::new()?),
    ])
}

/// Connects a provider whose key was tried: the key goes into the vault, its models can be chosen, and the log says
/// who did it. That is the yes itself (F74). Nothing when it has a key already, because another one takes its
/// place in a step of its own (3.5).
///
/// # Errors
///
/// The master key is another one, or the database refuses.
pub async fn connect(
    work: &mut Work,
    vault: &Vault,
    known: Known,
    (key, limit): (&Secret, Money),
    (member, now): (MemberId, OffsetDateTime),
) -> Result<Option<ProviderId>, Error> {
    // Two windows at once: the second one waits here, and then finds the key.
    sqlx::query("select pg_advisory_xact_lock(hashtextextended('connect ' || $1, 0))")
        .bind(known.name)
        .execute(work.connection())
        .await?;
    let there: Option<(Uuid, bool)> =
        sqlx::query_as("select id, secret_id is not null from app.providers where name = $1")
            .bind(known.name)
            .fetch_optional(work.connection())
            .await?;
    let provider = match there {
        Some((_, true)) => return Ok(None),
        Some((id, false)) => id.into(),
        None => add_provider(work, known.name, known.hosted_in_eu).await?,
    };
    write_down(work, provider, known).await?;
    give_key(work, vault, provider, key).await?;
    gate::note_provider_connected(work, member, provider, now).await?;
    set_limit(work, member, provider, limit, now).await?;
    Ok(Some(provider))
}

/// Writes down what is known of a provider. Whoever wrote it down before may have said something else, or knew less, and
/// only what the program knows counts: where it runs (R-20), and its prices, or its limit would count wrong (R-26).
async fn write_down(work: &mut Work, provider: ProviderId, known: Known) -> Result<(), Error> {
    sqlx::query("update app.providers set hosted_in_eu = $2 where id = $1")
        .bind(Uuid::from(provider))
        .bind(known.hosted_in_eu)
        .execute(work.connection())
        .await?;
    for (name, price) in known.models {
        let corrected = sqlx::query(
            "update app.models
                set input_cents = $3, output_cents = $4, currency = $5, hosted_in_eu = $6, allowed_for_personal_data = $6
              where provider_id = $1 and name = $2",
        )
        .bind(Uuid::from(provider))
        .bind(name)
        .bind(price.input_cents)
        .bind(price.output_cents)
        .bind(price.currency.to_string())
        .bind(known.hosted_in_eu)
        .execute(work.connection())
        .await?;
        if corrected.rows_affected() == 0 {
            let model = NewModel {
                provider,
                name,
                kind: Kind::Language,
                hosted_in_eu: known.hosted_in_eu,
                allowed_for_personal_data: known.hosted_in_eu,
                price: *price,
            };
            add_model(work, model).await?;
        }
    }
    // Nobody can say anything about one that the program does not know, so it sees no personal data (R-20).
    let names: Vec<_> = known.models.iter().map(|(name, _)| *name).collect();
    sqlx::query(
        "update app.models set allowed_for_personal_data = false
          where provider_id = $1 and name <> all($2)",
    )
    .bind(Uuid::from(provider))
    .bind(names)
    .execute(work.connection())
    .await?;
    Ok(())
}

/// Puts a key that was tried in the place of the one that a connected provider has, which is deleted. The log says who
/// did it. That is the yes itself (F74). What is known of the provider is written down anew. Says whether it is still connected.
///
/// # Errors
///
/// The master key is another one, or the database refuses.
pub async fn replace_key(
    work: &mut Work,
    vault: &Vault,
    (provider, known): (ProviderId, Known),
    key: &Secret,
    (member, now): (MemberId, OffsetDateTime),
) -> Result<bool, Error> {
    // Held until `work` ends, so that nobody removes it meanwhile.
    let is_connected: Option<bool> = sqlx::query_scalar(
        "select secret_id is not null from app.providers where id = $1 for update",
    )
    .bind(Uuid::from(provider))
    .fetch_optional(work.connection())
    .await?;
    if is_connected != Some(true) {
        return Ok(false);
    }
    write_down(work, provider, known).await?;
    give_key(work, vault, provider, key).await?;
    gate::note_provider_key_replaced(work, member, provider, now).await?;
    Ok(true)
}

/// Why a provider was not connected. None of these says anything about a key.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Vault(#[from] vault::Error),
    #[error(transparent)]
    Gate(#[from] gate::Error),
    #[error(transparent)]
    Store(#[from] growthos_store::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}
