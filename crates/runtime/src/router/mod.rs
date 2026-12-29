//! The model router: the only code that asks a model. It picks the model for the agent and the kind of
//! work, keeps personal data in the EU (R-20), stops at the monthly limit (R-26), and writes down every
//! call.

mod asking;
mod mind;

use std::sync::Arc;

use growthos_domain::models::{Away, Model, Models, Prompt, Silence};
use growthos_domain::{
    AgentId, AnswerId, BusinessId, Clock, Currency, ModelId, TaskId, WorkspaceId,
};
use growthos_store::{Error, Store, Work};
use sqlx::Row;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::asking as answers;
use crate::limit::{self, Room};
use crate::records;
use crate::run::NoAnswer;
use crate::tasks::{self, Task};

pub use asking::ASKING;

/// The kind of work of an agent that checks what others did.
pub const CHECKING: &str = "checking";

/// How long one model may think. With its backup that is well within the time that a worker has a job.
pub const PATIENCE: std::time::Duration = std::time::Duration::from_secs(120);

/// No provider wraps a prompt in more tokens than this.
const WRAPPING: u32 = 1_000;

/// Which model does one kind of work of an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice<'a> {
    pub agent: AgentId,
    /// As in the tasks, or [`CHECKING`].
    pub kind: &'a str,
    pub model: ModelId,
    /// Takes over when the first one does not answer.
    pub backup: ModelId,
    /// Whether this work holds personal data.
    pub personal_data: bool,
}

/// Why a choice was refused. Nothing was saved.
#[derive(Debug, thiserror::Error)]
pub enum Refused {
    #[error(transparent)]
    Store(#[from] Error),
    /// It cannot be looked up now.
    #[error("nobody can say which models there are")]
    Away,
    #[error("there is no such model")]
    Unknown(ModelId),
    /// It runs outside the EU, or is not allowed to see personal data (R-20).
    #[error("this model may not see personal data")]
    PersonalData(ModelId),
    /// It is paid in another currency than the limit of the agent, so nobody could say when that is
    /// reached.
    #[error("this model is paid in another currency")]
    Currency(ModelId),
    #[error("there is no such agent")]
    NoAgent,
}

impl From<Away> for Refused {
    fn from(_: Away) -> Self {
        Self::Away
    }
}

/// Sets which model does one kind of work of an agent, from its next step on.
///
/// # Errors
///
/// One of the two may not do this work, or the database refuses, for example because the backup is the
/// same model.
pub async fn choose(
    work: &mut Work,
    models: &dyn Models,
    choice: Choice<'_>,
) -> Result<(), Refused> {
    let agent = records::agent(work, choice.agent).await?;
    let currency = agent.ok_or(Refused::NoAgent)?.monthly_limit.currency;
    for id in [choice.model, choice.backup] {
        let model = models.about(id).await?.ok_or(Refused::Unknown(id))?;
        if choice.personal_data && !model.may_see_personal_data() {
            return Err(Refused::PersonalData(id));
        }
        if model.price.currency != currency {
            return Err(Refused::Currency(id));
        }
    }
    sqlx::query(
        "insert into app.agent_models
           (id, agent_id, task_kind, model_id, backup_model_id, personal_data)
         values ($1, $2, $3, $4, $5, $6)
         on conflict (workspace_id, agent_id, task_kind) do update
            set model_id = excluded.model_id, backup_model_id = excluded.backup_model_id,
                personal_data = excluded.personal_data",
    )
    .bind(Uuid::now_v7())
    .bind(Uuid::from(choice.agent))
    .bind(choice.kind)
    .bind(Uuid::from(choice.model))
    .bind(Uuid::from(choice.backup))
    .bind(choice.personal_data)
    .execute(work.connection())
    .await
    .map_err(Error::from)?;
    Ok(())
}

/// What the models of one agent cost for a business.
pub(crate) struct Cost {
    pub agent: AgentId,
    /// In millionths of a cent.
    pub parts: i64,
    pub currency: Currency,
    pub calls: i64,
}

/// What each agent used for the tasks of a business, and the agents of the business to answer the owner, since
/// then, the most expensive first. Nobody knows yet
/// what a call costs that is still going on, so it is left out.
pub(crate) async fn cost_of_business(
    work: &mut Work,
    business: BusinessId,
    since: OffsetDateTime,
    now: OffsetDateTime,
) -> Result<Vec<Cost>, Error> {
    let rows: Vec<(Uuid, i64, String, i64)> = sqlx::query_as(
        "select c.agent_id, sum(c.cost_millionths)::bigint as parts, c.currency::text, count(*)
           from app.model_calls c
           left join app.tasks t on t.id = c.task_id
           join app.agents a on a.id = c.agent_id
           join app.teams of on of.id = a.team_id
          where case when c.task_id is null then of.business_id else t.business_id end = $1 and c.at >= $2 and (c.state <> 'asked' or c.at <= $3)
          group by c.agent_id, c.currency order by parts desc, c.agent_id",
    )
    .bind(Uuid::from(business))
    .bind(since)
    .bind(now - limit::LONGEST_CALL)
    .fetch_all(work.connection())
    .await?;
    rows.into_iter()
        .map(|(agent, parts, currency, calls)| {
            let currency = Currency::parse(&currency)
                .ok_or_else(|| sqlx::Error::Decode("this is no currency".into()))?;
            Ok(Cost {
                agent: agent.into(),
                parts,
                currency,
                calls,
            })
        })
        .collect()
}

/// The model and its backup, and whether the work holds personal data.
async fn chosen(
    work: &mut Work,
    agent: AgentId,
    kind: &str,
) -> Result<Option<([ModelId; 2], bool)>, Error> {
    let row = sqlx::query(
        "select model_id, backup_model_id, personal_data from app.agent_models
          where agent_id = $1 and task_kind = $2",
    )
    .bind(Uuid::from(agent))
    .bind(kind)
    .fetch_optional(work.connection())
    .await?;
    row.map(|row| {
        let model = |column| Ok::<_, sqlx::Error>(row.try_get::<Uuid, _>(column)?.into());
        Ok((
            [model("model_id")?, model("backup_model_id")?],
            row.try_get("personal_data")?,
        ))
    })
    .transpose()
}

/// Asks models for agents, and thinks for them in the run loop.
pub struct Router {
    pub store: Store,
    pub workspace: WorkspaceId,
    pub clock: Arc<dyn Clock>,
    pub models: Arc<dyn Models>,
    /// See [`PATIENCE`].
    pub patience: std::time::Duration,
}

impl Router {
    /// Asks the model of `who` for this work, or its backup, and gives the words that came. A model in
    /// `silent` did not answer a moment ago. It is not waited for again, and one that is silent now is added.
    async fn ask(
        &self,
        of: Of<'_>,
        who: AgentId,
        prompt: Prompt<'_>,
        silent: &mut Vec<ModelId>,
    ) -> Result<String, NoAnswer> {
        let mut work = self.store.begin(self.workspace).await?;
        // As it is now. The work may have seen personal data since it was read.
        let (kept, of_work, of_who) = match of {
            Of::Task(task) => {
                let of_work = chosen(&mut work, task.agent, &task.kind).await?;
                let of_who = if who == task.agent {
                    of_work
                } else {
                    chosen(&mut work, who, CHECKING).await?
                };
                let kept = tasks::seen_personal_data(&mut work, task.id).await?;
                (kept, of_work, of_who)
            }
            Of::Answer(id) => {
                let of_who = chosen(&mut work, who, ASKING).await?;
                let kept = answers::seen_personal_data(&mut work, id).await?;
                (kept, of_who, of_who)
            }
        };
        let agent = records::agent(&mut work, who).await?;
        let currency = agent.ok_or(NoAnswer::NoModel)?.monthly_limit.currency;
        let (models, personal_data) = of_who.ok_or(NoAnswer::NoModel)?;
        // Whoever checks the work sees what is in it. When nobody said what that is, it counts as
        // personal.
        let of_kind = of_work.is_none_or(|(_, personal_data)| personal_data);
        let personal_data = personal_data || of_kind || kept;
        drop(work);

        let mut refused = NoAnswer::NoModel;
        let mut asked = false;
        let mut instead_of = None;
        for id in models {
            if silent.contains(&id) {
                (asked, instead_of) = (true, Some(id));
                continue;
            }
            let about = self
                .models
                .about(id)
                .await
                .map_err(|Away| NoAnswer::Silent)?;
            match about {
                Some(model) if personal_data && !model.may_see_personal_data() => {
                    refused = NoAnswer::NotForPersonalData;
                }
                Some(model) if model.price.currency == currency => {
                    asked = true;
                    let call = Call {
                        of,
                        who,
                        instead_of,
                        personal_data,
                    };
                    if let Some(text) = self.call(call, &model, prompt).await? {
                        return Ok(text);
                    }
                    silent.push(id);
                }
                Some(_) | None => {}
            }
            instead_of = Some(id);
        }
        Err(if asked { NoAnswer::Silent } else { refused })
    }

    /// Asks one model once. Nothing when no answer came.
    async fn call(
        &self,
        call: Call<'_>,
        model: &Model,
        prompt: Prompt<'_>,
    ) -> Result<Option<String>, NoAnswer> {
        let began = self.clock.now();
        // No token is shorter than a byte.
        let bytes = prompt
            .instructions
            .len()
            .saturating_add(prompt.content.len());
        let input = u32::try_from(bytes)
            .unwrap_or(u32::MAX)
            .saturating_add(WRAPPING);
        let most = model.price.of(input, prompt.max_output);

        let mut work = self.store.begin(self.workspace).await?;
        match limit::has_room(&mut work, call.who, most, began).await? {
            Room::Enough => {}
            Room::MaybeSoon => return Err(NoAnswer::Busy),
            Room::None => {
                work.commit().await?;
                return Err(NoAnswer::AtLimit);
            }
        }
        if call.personal_data {
            // What comes back may hold some, also from a checker. So it stays personal for whoever goes on
            // with it, also when the owner says later that this kind of work has none.
            call.of.has_seen_personal_data(&mut work).await?;
        }
        let id = Uuid::now_v7();
        sqlx::query(
            "insert into app.model_calls
               (id, agent_id, task_id, answer_id, model_id, instead_of_model_id, personal_data, region, at,
                cost_millionths, currency)
             values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
        )
        .bind(id)
        .bind(Uuid::from(call.who))
        .bind(call.of.task().map(Uuid::from))
        .bind(call.of.answer().map(Uuid::from))
        .bind(Uuid::from(model.id))
        .bind(call.instead_of.map(Uuid::from))
        .bind(call.personal_data)
        .bind(if model.hosted_in_eu {
            "eu"
        } else {
            "outside_eu"
        })
        .bind(began)
        .bind(most)
        .bind(model.price.currency.to_string())
        .execute(work.connection())
        .await
        .map_err(Error::from)?;
        work.commit().await?;

        let answer = tokio::time::timeout(self.patience, self.models.ask(model.id, prompt)).await;
        let answer = answer.unwrap_or(Err(Silence::Unsure));

        let (state, tokens, cost) = match &answer {
            Ok(reply) => (
                "answered",
                Some((reply.input_tokens, reply.output_tokens)),
                model.price.of(reply.input_tokens, reply.output_tokens),
            ),
            Err(Silence::Free) => ("silent", None, 0),
            Err(Silence::Unsure) => ("unsure", None, most),
        };
        let took = (self.clock.now() - began).whole_milliseconds().max(0);
        let mut work = self.store.begin(self.workspace).await?;
        sqlx::query(
            "update app.model_calls
                set state = $2, input_tokens = $3, output_tokens = $4, cost_millionths = $5, ms = $6
              where id = $1",
        )
        .bind(id)
        .bind(state)
        .bind(tokens.map(|(input, _)| i64::from(input)))
        .bind(tokens.map(|(_, output)| i64::from(output)))
        .bind(cost)
        .bind(i64::try_from(took).unwrap_or(i64::MAX))
        .execute(work.connection())
        .await
        .map_err(Error::from)?;
        // Added up again each time, so that parts of a cent are not lost one by one. An answer has no task.
        sqlx::query(
            "update app.tasks t
                set ai_cost_cents = (select ceil(coalesce(sum(c.cost_millionths), 0) / 1000000)
                                       from app.model_calls c
                                      where c.task_id = t.id and c.currency = t.currency)
              where t.id = $1",
        )
        .bind(call.of.task().map(Uuid::from))
        .execute(work.connection())
        .await
        .map_err(Error::from)?;
        work.commit().await?;
        Ok(answer.ok().map(|reply| reply.text))
    }
}

/// What a model thinks about.
#[derive(Clone, Copy)]
enum Of<'a> {
    Task(&'a Task),
    /// A question of the owner.
    Answer(AnswerId),
}

impl Of<'_> {
    const fn task(self) -> Option<TaskId> {
        match self {
            Self::Task(task) => Some(task.id),
            Self::Answer(_) => None,
        }
    }

    const fn answer(self) -> Option<AnswerId> {
        match self {
            Self::Task(_) => None,
            Self::Answer(id) => Some(id),
        }
    }

    async fn has_seen_personal_data(self, work: &mut Work) -> Result<(), Error> {
        match self {
            Self::Task(task) => tasks::has_seen_personal_data(work, task.id).await,
            Self::Answer(id) => answers::has_seen_personal_data(work, id).await,
        }
    }
}

/// Who asks, and for what.
#[derive(Clone, Copy)]
struct Call<'a> {
    of: Of<'a>,
    who: AgentId,
    /// The model that should have answered, when this is its backup.
    instead_of: Option<ModelId>,
    personal_data: bool,
}
