//! The models that can be asked: who runs them, where, and for how much. The router knows them only
//! through [`Models`].

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Arc;

use growthos_domain::models::{Away, Model, Models, Offer, Price, Prompt, Reply, Silence};
use growthos_domain::{Currency, ModelId, ProviderId, WorkspaceId};
use growthos_store::{Error, Store, Work};
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Row};
use uuid::Uuid;

type Later<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The adapter of one provider. Asking a model changes nothing in the world, so it needs no approval, but
/// it costs money, so only the router asks.
pub trait Provider: Send + Sync {
    /// Asks the model that the provider calls `name`, once.
    fn ask<'a>(&'a self, name: &'a str, prompt: Prompt<'a>) -> Later<'a, Result<Reply, Silence>>;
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

/// The models of one workspace, and an adapter for each provider that can be asked.
pub struct Connected {
    pub store: Store,
    pub workspace: WorkspaceId,
    /// By the name of the provider.
    pub providers: HashMap<String, Arc<dyn Provider>>,
}

// A model is in the EU only when its provider is too.
const OFFERS: &str = "select m.id, m.name, m.kind = 'language' as writes, p.name as provider,
        m.hosted_in_eu and p.hosted_in_eu as hosted_in_eu, m.allowed_for_personal_data,
        m.input_cents, m.output_cents, m.currency::text as currency
   from app.models m join app.providers p on p.id = m.provider_id";

fn read_offer(row: &PgRow) -> Result<Offer, Error> {
    let unknown = || sqlx::Error::Decode("currency holds an unknown word".into());
    Ok(Offer {
        model: Model {
            id: row.try_get::<Uuid, _>("id")?.into(),
            hosted_in_eu: row.try_get("hosted_in_eu")?,
            allowed_for_personal_data: row.try_get("allowed_for_personal_data")?,
            price: Price {
                input_cents: row.try_get("input_cents")?,
                output_cents: row.try_get("output_cents")?,
                currency: Currency::parse(row.try_get("currency")?).ok_or_else(unknown)?,
            },
        },
        name: row.try_get("name")?,
        provider: row.try_get("provider")?,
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

    /// The names of the provider and of the model.
    async fn names(&self, id: ModelId) -> Result<Option<(String, String)>, Error> {
        let mut work = self.store.begin(self.workspace).await?;
        Ok(sqlx::query_as(
            "select p.name, m.name from app.models m join app.providers p on p.id = m.provider_id
              where m.id = $1",
        )
        .bind(Uuid::from(id))
        .fetch_optional(work.connection())
        .await?)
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
            let names = self.names(model).await.map_err(|_| Silence::Free)?;
            let (provider, name) = names.ok_or(Silence::Free)?;
            let provider = self.providers.get(&provider).ok_or(Silence::Free)?;
            provider.ask(&name, prompt).await
        })
    }
}
