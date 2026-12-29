//! What an agent may read. Each has a short list in the database, and nothing that a model says makes it
//! longer (R-22). A tool only reads. Whatever acts goes through the gate.

mod own_records;
pub(crate) mod public_pages;

use growthos_domain::{AgentId, BusinessId};
use growthos_store::{Error, Work};
use schemars::{JsonSchema, schema_for};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::records::{self, Agent};
use crate::tasks::Proof;

/// Something that an agent can read with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    /// What Growth OS itself knows about the business of the agent.
    OwnRecords,
    /// Public pages of the sites that the owner listed for the business (F26).
    PublicPages,
}

impl Tool {
    pub const ALL: [Self; 2] = [Self::OwnRecords, Self::PublicPages];

    /// As it is stored, and as a model asks for it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::OwnRecords => "own_records",
            Self::PublicPages => "public_pages",
        }
    }

    /// What a model is told about it.
    pub(crate) const fn about(self) -> &'static str {
        match self {
            Self::OwnRecords => own_records::ABOUT,
            Self::PublicPages => public_pages::ABOUT,
        }
    }

    /// What the owner reads while an agent uses it.
    pub(crate) const fn doing(self) -> &'static str {
        match self {
            Self::OwnRecords => "Looking through the records of Growth OS",
            Self::PublicPages => "Reading public pages",
        }
    }

    /// The arguments that it takes. Made from the type that they are read into, so that both say the same.
    pub(crate) fn schema(self) -> Value {
        match self {
            Self::OwnRecords => schema::<own_records::Arguments>(),
            Self::PublicPages => schema::<public_pages::Arguments>(),
        }
    }
}

fn schema<T: JsonSchema>() -> Value {
    schema_for!(T).to_value()
}

/// Reads arguments. Anything that is missing, unknown or of another kind is refused, and nothing is guessed.
///
/// Some types can also be read from another form than the schema names, such as a list instead of an object. So
/// what was read has to be the same again when it is written.
fn arguments<T: DeserializeOwned + Serialize>(with: &Value) -> Result<T, Refused> {
    let read = T::deserialize(with).map_err(|_| Refused::Arguments)?;
    let same = serde_json::to_value(&read).is_ok_and(|again| again == *with);
    same.then_some(read).ok_or(Refused::Arguments)
}

/// What a tool found.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Found {
    /// For the model. Much of it was written by others.
    pub what: Value,
    /// Numbers that the tool counted itself, with their source and time (R-16, R-17). Only these can prove
    /// something: a model names one, and cannot write one.
    pub proof: Vec<Proof>,
}

/// The first ones that fit into so many bytes. One that does not fit is left out, and smaller ones after
/// it are not.
pub(crate) fn as_many_as_fit(rows: Vec<Value>, mut room: usize) -> Vec<Value> {
    rows.into_iter()
        .filter(|row| {
            let size = row.to_string().len();
            let fits = size <= room;
            if fits {
                room -= size;
            }
            fits
        })
        .collect()
}

/// Why nothing was read.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Refused {
    #[error("the agent may not use this")]
    NotOnTheList,
    #[error("the arguments do not fit")]
    Arguments,
    #[error(transparent)]
    Gate(#[from] growthos_gate::Error),
}

impl From<Error> for Refused {
    fn from(error: Error) -> Self {
        Self::Gate(error.into())
    }
}

/// Puts a tool on the list of an agent.
///
/// # Errors
///
/// There is no such agent, or the database cannot be reached.
pub async fn allow(work: &mut Work, agent: AgentId, tool: Tool) -> Result<(), Error> {
    sqlx::query(
        "insert into app.agent_tools (id, agent_id, tool) values ($1, $2, $3)
         on conflict (workspace_id, agent_id, tool) do nothing",
    )
    .bind(Uuid::now_v7())
    .bind(Uuid::from(agent))
    .bind(tool.name())
    .execute(work.connection())
    .await?;
    Ok(())
}

/// Takes a tool off the list of an agent, from its next use on.
///
/// # Errors
///
/// The database cannot be reached.
pub async fn forbid(work: &mut Work, agent: AgentId, tool: Tool) -> Result<(), Error> {
    sqlx::query("delete from app.agent_tools where agent_id = $1 and tool = $2")
        .bind(Uuid::from(agent))
        .bind(tool.name())
        .execute(work.connection())
        .await?;
    Ok(())
}

/// The list of an agent.
///
/// # Errors
///
/// The database cannot answer.
pub async fn of(work: &mut Work, agent: AgentId) -> Result<Vec<Tool>, Error> {
    let names: Vec<String> =
        sqlx::query_scalar("select tool from app.agent_tools where agent_id = $1")
            .bind(Uuid::from(agent))
            .fetch_all(work.connection())
            .await?;
    Ok(Tool::ALL
        .into_iter()
        .filter(|tool| names.iter().any(|name| name == tool.name()))
        .collect())
}

/// What came of a wish to read.
pub(crate) enum Reading {
    /// It is read.
    Done(Found),
    /// Pages are to be read, which takes longer than a transaction may: these addresses, of these sites only.
    Pages {
        sites: Vec<String>,
        addresses: Vec<String>,
    },
}

/// Reads something for an agent, if that is on its list now and the arguments fit.
pub(crate) async fn read(
    work: &mut Work,
    who: &Agent,
    of_task: Option<BusinessId>,
    (name, with): (&str, &Value),
    now: OffsetDateTime,
) -> Result<Reading, Refused> {
    let list = of(work, who.id).await?;
    let tool = list.into_iter().find(|tool| tool.name() == name);
    match tool.ok_or(Refused::NotOnTheList)? {
        Tool::OwnRecords => {
            let found = own_records::read(work, who, of_task, &arguments(with)?, now).await?;
            Ok(Reading::Done(found))
        }
        Tool::PublicPages => {
            let addresses = arguments::<public_pages::Arguments>(with)?.addresses()?;
            // As with the records: its own business, whatever the task is about.
            let sites = match who.business.or(of_task) {
                Some(business) => records::sites(work, business).await?,
                None => Vec::new(),
            };
            Ok(Reading::Pages { sites, addresses })
        }
    }
}
