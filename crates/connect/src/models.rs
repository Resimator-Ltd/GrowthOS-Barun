//! The models that can be asked: who runs them, where, and for how much. The router knows them only
//! through [`Models`].

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Arc;

use growthos_domain::models::{
    Away, Model, Models, Offer, Price, Prompt, Provider as Runs, Reply, Silence,
};
use growthos_domain::{Currency, MemberId, ModelId, Money, ProviderId, WorkspaceId};
use growthos_gate::{self as gate, Approved, RaiseProviderLimit, Reversal};
use growthos_store::{Error, Store, Work};
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Row};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::vault::{self, Of, Secret, Vault};

type Later<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The adapter of one provider. Asking a model changes nothing in the world, so it needs no approval, but
/// it costs money, so only the router asks.
pub trait Provider: Send + Sync {
    /// Asks the model that the provider calls `name`, once, with the key of the owner.
    fn ask<'a>(
        &'a self,
        key: &'a Secret,
        name: &'a str,
        prompt: Prompt<'a>,
    ) -> Later<'a, Result<Reply, Silence>>;
}

/// What a model does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// It writes.
    Language,
    /// It answers one typed question, and says how sure it is.
    Decision,
}

impl Kind {
    const fn stored(self) -> &'static str {
        match self {
            Self::Language => "language",
            Self::Decision => "decision",
        }
    }
}

/// A model to add.
#[derive(Clone, Copy, Debug)]
pub struct NewModel<'a> {
    pub provider: ProviderId,
    /// As the provider calls it.
    pub name: &'a str,
    pub kind: Kind,
    pub hosted_in_eu: bool,
    pub allowed_for_personal_data: bool,
    pub price: Price,
}

/// Adds somebody who runs models.
///
/// # Errors
///
/// The database refuses, for example because the name is there already.
pub async fn add_provider(
    work: &mut Work,
    name: &str,
    hosted_in_eu: bool,
) -> Result<ProviderId, Error> {
    let id = Uuid::now_v7();
    sqlx::query("insert into app.providers (id, name, hosted_in_eu) values ($1, $2, $3)")
        .bind(id)
        .bind(name)
        .bind(hosted_in_eu)
        .execute(work.connection())
        .await?;
    Ok(id.into())
}

/// Puts the key of a provider into the vault, and deletes the one that it had. Without one it is never asked. Says
/// whether there is such a provider.
///
/// # Errors
///
/// The master key is another one, or the database refuses.
pub async fn give_key(
    work: &mut Work,
    vault: &Vault,
    provider: ProviderId,
    key: &Secret,
) -> Result<bool, vault::Error> {
    let before: Option<Option<Uuid>> =
        sqlx::query_scalar("select secret_id from app.providers where id = $1 for update")
            .bind(Uuid::from(provider))
            .fetch_optional(work.connection())
            .await?;
    let Some(before) = before else {
        return Ok(false);
    };
    let secret = vault.store(work, Of::Provider(provider), key).await?;
    sqlx::query("update app.providers set secret_id = $2 where id = $1")
        .bind(Uuid::from(provider))
        .bind(Uuid::from(secret))
        .execute(work.connection())
        .await?;
    if let Some(before) = before {
        Vault::forget(work, before.into()).await?;
    }
    Ok(true)
}

/// The providers that have a key, and since when.
///
/// # Errors
///
/// The database cannot answer.
pub async fn with_a_key(work: &mut Work) -> Result<Vec<(ProviderId, OffsetDateTime)>, Error> {
    let all: Vec<(Uuid, OffsetDateTime)> = sqlx::query_as(
        "select p.id, s.created_at from app.providers p join app.secrets s on s.id = p.secret_id",
    )
    .fetch_all(work.connection())
    .await?;
    Ok(all.into_iter().map(|(id, at)| (id.into(), at)).collect())
}

/// What a provider that has a key is called.
///
/// # Errors
///
/// The database cannot answer.
pub async fn connected_name(
    work: &mut Work,
    provider: ProviderId,
) -> Result<Option<String>, Error> {
    Ok(
        sqlx::query_scalar(
            "select name from app.providers where id = $1 and secret_id is not null",
        )
        .bind(Uuid::from(provider))
        .fetch_optional(work.connection())
        .await?,
    )
}

/// The owner sets what a provider may cost in a month. That is the yes itself (F74), so it goes into the log,
/// and no agent has a way to this. Says whether there is such a provider.
///
/// # Errors
///
/// The database refuses, for example an amount below zero.
pub async fn set_limit(
    work: &mut Work,
    member: MemberId,
    provider: ProviderId,
    limit: Money,
    now: OffsetDateTime,
) -> Result<bool, gate::Error> {
    let row = sqlx::query(
        "select limit_cents, limit_currency::text as limit_currency from app.providers
          where id = $1 for update",
    )
    .bind(Uuid::from(provider))
    .fetch_optional(work.connection())
    .await
    .map_err(Error::from)?;
    let Some(row) = row else { return Ok(false) };
    let before = read_limit(&row)?;
    if before == Some(limit) {
        return Ok(true);
    }
    sqlx::query("update app.providers set limit_cents = $2, limit_currency = $3 where id = $1")
        .bind(Uuid::from(provider))
        .bind(limit.cents)
        .bind(limit.currency.to_string())
        .execute(work.connection())
        .await
        .map_err(Error::from)?;
    gate::note_provider_limit(work, member, provider, (before, limit), now).await?;
    Ok(true)
}

/// Raises the limit as the owner approved it. Says whether it did: not when the limit was changed meanwhile.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn raise_limit(
    work: &mut Work,
    approved: Approved<RaiseProviderLimit>,
) -> Result<bool, Error> {
    let raise = approved.into_action();
    let change = "update app.providers set limit_cents = $3
                   where id = $1 and limit_cents = $2 and limit_currency = $4";
    change_limit(work, &raise, change).await
}

/// Takes that back, as long as the limit is still the one that was approved. What the owner set meanwhile stays,
/// and so does what was spent.
///
/// # Errors
///
/// As [`raise_limit`].
pub async fn take_limit_back(
    work: &mut Work,
    approved: Approved<Reversal<RaiseProviderLimit>>,
) -> Result<bool, Error> {
    let Reversal(raise) = approved.into_action();
    let change = "update app.providers set limit_cents = $2
                   where id = $1 and limit_cents = $3 and limit_currency = $4";
    change_limit(work, &raise, change).await
}

async fn change_limit(
    work: &mut Work,
    raise: &RaiseProviderLimit,
    change: &'static str,
) -> Result<bool, Error> {
    let changed = sqlx::query(change)
        .bind(Uuid::from(raise.provider()))
        .bind(raise.from_cents())
        .bind(raise.to_cents())
        .bind(raise.currency().to_string())
        .execute(work.connection())
        .await?;
    Ok(changed.rows_affected() == 1)
}

/// Adds a model.
///
/// # Errors
///
/// The database refuses, for example a model outside the EU that may see personal data (R-20).
pub async fn add_model(work: &mut Work, new: NewModel<'_>) -> Result<ModelId, Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into app.models (id, provider_id, name, kind, hosted_in_eu,
                                 allowed_for_personal_data, input_cents, output_cents, currency)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(Uuid::from(new.provider))
    .bind(new.name)
    .bind(new.kind.stored())
    .bind(new.hosted_in_eu)
    .bind(new.allowed_for_personal_data)
    .bind(new.price.input_cents)
    .bind(new.price.output_cents)
    .bind(new.price.currency.to_string())
    .execute(work.connection())
    .await?;
    Ok(id.into())
}

/// The models of one workspace.
pub struct Connected {
    pub store: Store,
    pub workspace: WorkspaceId,
    /// Nothing for whoever only shows them, such as the web server. Then no model is asked and no key is opened.
    pub asks: Option<Asks>,
}

/// What it takes to ask a model.
pub struct Asks {
    /// By the name of the provider.
    pub providers: HashMap<String, Arc<dyn Provider>>,
    pub vault: Arc<Vault>,
}

// A model is in the EU only when its provider is too.
const OFFERS: &str = "select m.id, m.name, m.kind = 'language' as writes,
        p.id as provider_id, p.name as provider, p.limit_cents,
        p.limit_currency::text as limit_currency,
        array(select o.id from app.models o
               where o.provider_id = p.id and o.currency = p.limit_currency) as counted,
        m.hosted_in_eu and p.hosted_in_eu as hosted_in_eu, m.allowed_for_personal_data,
        m.input_cents, m.output_cents, m.currency::text as currency
   from app.models m join app.providers p on p.id = m.provider_id";

fn read_currency(row: &PgRow, column: &str) -> Result<Currency, Error> {
    let unknown = || sqlx::Error::Decode("currency holds an unknown word".into());
    Ok(Currency::parse(row.try_get(column)?).ok_or_else(unknown)?)
}

fn read_limit(row: &PgRow) -> Result<Option<Money>, Error> {
    let cents: Option<i64> = row.try_get("limit_cents")?;
    let limit = |cents| {
        let currency = read_currency(row, "limit_currency")?;
        Ok(Money { cents, currency })
    };
    cents.map(limit).transpose()
}

fn read_offer(row: &PgRow) -> Result<Offer, Error> {
    Ok(Offer {
        model: Model {
            id: row.try_get::<Uuid, _>("id")?.into(),
            provider: Runs {
                id: row.try_get::<Uuid, _>("provider_id")?.into(),
                name: row.try_get("provider")?,
                limit: read_limit(row)?,
                counted: {
                    let counted: Vec<Uuid> = row.try_get("counted")?;
                    counted.into_iter().map(ModelId::from).collect()
                },
            },
            hosted_in_eu: row.try_get("hosted_in_eu")?,
            allowed_for_personal_data: row.try_get("allowed_for_personal_data")?,
            price: Price {
                input_cents: row.try_get("input_cents")?,
                output_cents: row.try_get("output_cents")?,
                currency: read_currency(row, "currency")?,
            },
        },
        name: row.try_get("name")?,
        writes: row.try_get("writes")?,
    })
}

impl Connected {
    async fn read(&self, id: ModelId) -> Result<Option<Model>, Error> {
        let mut work = self.store.begin(self.workspace).await?;
        let row = sqlx::query(AssertSqlSafe(format!(
            "{OFFERS} where m.id = $1 and m.kind = 'language'"
        )))
        .bind(Uuid::from(id))
        .fetch_optional(work.connection())
        .await?;
        row.map(|row| Ok(read_offer(&row)?.model)).transpose()
    }

    async fn read_all(&self) -> Result<Vec<Offer>, Error> {
        let mut work = self.store.begin(self.workspace).await?;
        let rows = sqlx::query(AssertSqlSafe(format!("{OFFERS} order by p.name, m.name")))
            .fetch_all(work.connection())
            .await?;
        rows.iter().map(read_offer).collect()
    }

    /// Whoever can ask it, what the provider calls it, and the key of the owner. Nothing when one of them is not there.
    async fn with_key(
        &self,
        id: ModelId,
    ) -> Result<Option<(&dyn Provider, String, Secret)>, vault::Error> {
        let Some(asks) = &self.asks else {
            return Ok(None);
        };
        let mut work = self.store.begin(self.workspace).await?;
        let row: Option<(Uuid, String, String, Uuid)> = sqlx::query_as(
            "select p.id, p.name, m.name, p.secret_id
               from app.models m join app.providers p on p.id = m.provider_id
              where m.id = $1 and p.secret_id is not null",
        )
        .bind(Uuid::from(id))
        .fetch_optional(work.connection())
        .await?;
        let Some((id, provider, model, secret)) = row else {
            return Ok(None);
        };
        // First whoever would use it, and only then the key.
        let Some(provider) = asks.providers.get(&provider) else {
            return Ok(None);
        };
        let of = Of::Provider(id.into());
        let key = asks.vault.open(&mut work, secret.into(), of).await?;
        Ok(key.map(|key| (&**provider, model, key)))
    }
}

impl Models for Connected {
    fn all(&self) -> Later<'_, Result<Vec<Offer>, Away>> {
        Box::pin(async move { self.read_all().await.map_err(|_| Away) })
    }

    fn about(&self, model: ModelId) -> Later<'_, Result<Option<Model>, Away>> {
        Box::pin(async move { self.read(model).await.map_err(|_| Away) })
    }

    fn ask<'a>(&'a self, model: ModelId, prompt: Prompt<'a>) -> Later<'a, Result<Reply, Silence>> {
        Box::pin(async move {
            // Nobody was asked until the provider is.
            let found = self.with_key(model).await.map_err(|_| Silence::Free)?;
            let (provider, name, key) = found.ok_or(Silence::Free)?;
            provider.ask(&key, &name, prompt).await
        })
    }
}
