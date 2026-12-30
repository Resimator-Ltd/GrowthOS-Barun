//! The model router: the only code that asks a model. It picks the model for the agent and the kind of
//! work, keeps personal data in the EU (R-20), stops at the monthly limit (R-26), and writes down every
//! call.

mod asking;
mod mind;
mod writing;

use std::sync::Arc;

use growthos_domain::models::{Away, Model, Models, Prompt, Silence};
use growthos_domain::pages::Pages;
use growthos_domain::{
    AgentId, AnswerId, BusinessId, Clock, Currency, ModelId, TaskId, WorkspaceId,
};
use growthos_store::{Error, Store, Work};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::asking as answers;
use crate::choices;
use crate::limit::{self, ProviderRoom, Room};
use crate::records;
use crate::run::NoAnswer;
use crate::tasks::{self, State, Task};

pub use asking::ASKING;

/// The kind of work of an agent that checks what others did.
pub const CHECKING: &str = "checking";

/// How long one model may think. With its backup that is well within the time that a worker has a job.
pub const PATIENCE: std::time::Duration = std::time::Duration::from_secs(120);

/// No provider wraps a prompt in more tokens than this.
const WRAPPING: u32 = 1_000;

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

/// Asks models for agents, and thinks for them in the run loop.
pub struct Router {
    pub store: Store,
    pub workspace: WorkspaceId,
    pub clock: Arc<dyn Clock>,
    pub models: Arc<dyn Models>,
    /// Reads public pages for the agents that may.
    pub pages: Arc<dyn Pages>,
    /// See [`PATIENCE`].
    pub patience: std::time::Duration,
}

/// What a model said.
struct Answered {
    text: String,
    /// Whether it was given what the agent remembers.
    saw_memory: bool,
}

impl Router {
    /// Asks the model of `who` for this work, or its backup, and gives the words that came. A model in
    /// `silent` did not answer a moment ago. It is not waited for again, and one that is silent now is added.
    async fn ask(
        &self,
        of: Of<'_>,
        who: AgentId,
        [with_memory, without]: [Prompt<'_>; 2],
        silent: &mut Vec<ModelId>,
    ) -> Result<Answered, NoAnswer> {
        let now = self.clock.now();
        let mut work = self.store.begin(self.workspace).await?;
        // As it is now. The work may have seen personal data since it was read.
        let (kept, of_work, of_who) = match of {
            Of::Task(task) => {
                // Whoever asks where to begin again begins another try with that.
                let since = match task.state {
                    State::SentBack | State::Failed => now,
                    State::Running | State::Waiting | State::Done => task.tried_at,
                };
                let of_work = choices::for_work(&mut work, task.agent, &task.kind, since).await?;
                let of_who = if who == task.agent {
                    of_work
                } else {
                    choices::for_work(&mut work, who, CHECKING, since).await?
                };
                let kept = tasks::seen_personal_data(&mut work, task.id).await?;
                (kept, of_work, of_who)
            }
            Of::Answer(id) => {
                let of_who = choices::for_work(&mut work, who, ASKING, now).await?;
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
        let refusals = refusals(&mut work, of, who).await?;
        drop(work);

        let mut refused = NoAnswer::NoModel;
        let mut asked = false;
        // A model does not want to do this, now or a while ago.
        let mut unwilling = false;
        // Why a provider that is at its limit was not asked.
        let mut full: Option<NoAnswer> = None;
        let mut instead_of = None;
        for id in models {
            if refusals.contains(&id) {
                (unwilling, instead_of) = (true, Some(id));
                continue;
            }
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
                Some(model) if model.price.currency == currency && model.counts() => {
                    let saw_memory = model.may_see_personal_data();
                    // What it says can repeat a memory. So from then on the work counts as personal, and whoever
                    // goes on with it is a model that may see it.
                    let has_memory = with_memory.content != without.content;
                    let call = Call {
                        of,
                        who,
                        instead_of,
                        personal_data: personal_data || saw_memory && has_memory,
                    };
                    let prompt = if saw_memory { with_memory } else { without };
                    match self.call(call, &model, prompt).await? {
                        Called::Answered(text) => return Ok(Answered { text, saw_memory }),
                        Called::Silent => {
                            asked = true;
                            silent.push(id);
                        }
                        Called::Refused => unwilling = true,
                        // The backup can be of another provider.
                        Called::NoRoom(room) => full = first_to_change(full, room),
                    }
                }
                Some(_) | None => {}
            }
            instead_of = Some(id);
        }
        Err(match full {
            // The owner can let this work go on, also when another model stays silent.
            Some(waits @ NoAnswer::AtProviderLimit(_)) => waits,
            // The one that is silent may come back. Whoever refused is not asked again.
            _ if asked => NoAnswer::Silent,
            Some(why) => why,
            None if unwilling => NoAnswer::Unusable,
            None => refused,
        })
    }

    /// Asks one model once, if that stays inside the limit of its provider.
    async fn call(
        &self,
        call: Call<'_>,
        model: &Model,
        prompt: Prompt<'_>,
    ) -> Result<Called, NoAnswer> {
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
        let room =
            limit::provider_has_room(&mut work, call.who, &model.provider, most, began).await?;
        let no_room = match room {
            ProviderRoom::Enough => None,
            ProviderRoom::MaybeSoon => Some(NoAnswer::Busy),
            ProviderRoom::Asked(asked) => Some(NoAnswer::AtProviderLimit(asked)),
            ProviderRoom::Kept => Some(NoAnswer::LimitKept),
        };
        if let Some(why) = no_room {
            // With the question to the owner, when this is the first that did not fit.
            work.commit().await?;
            return Ok(Called::NoRoom(why));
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
        let called = match &answer {
            // What it cost is known, and it says nothing.
            Ok(reply) if reply.text.trim().is_empty() => Called::Refused,
            Ok(reply) => Called::Answered(reply.text.clone()),
            Err(Silence::Refused) => Called::Refused,
            Err(Silence::Free | Silence::Unsure) => Called::Silent,
        };

        let (state, tokens, cost) = match &answer {
            Ok(reply) => (
                "answered",
                Some((reply.input_tokens, reply.output_tokens)),
                model.price.of(reply.input_tokens, reply.output_tokens),
            ),
            Err(Silence::Free) => ("silent", None, 0),
            Err(Silence::Unsure | Silence::Refused) => ("unsure", None, most),
        };
        let took = (self.clock.now() - began).whole_milliseconds().max(0);
        let mut work = self.store.begin(self.workspace).await?;
        sqlx::query(
            "update app.model_calls
                set state = $2, input_tokens = $3, output_tokens = $4, cost_millionths = $5, ms = $6, refused = $7
              where id = $1",
        )
        .bind(id)
        .bind(state)
        .bind(tokens.map(|(input, _)| i64::from(input)))
        .bind(tokens.map(|(_, output)| i64::from(output)))
        .bind(cost)
        .bind(i64::try_from(took).unwrap_or(i64::MAX))
        .bind(matches!(called, Called::Refused))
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
        Ok(called)
    }
}

/// The models that did not want to do this for `who`, in this try of a task or for this answer. Asked again, they would say
/// the same and cost the same (R-26). Another try asks them anew, because the owner or the checker said something new.
async fn refusals(work: &mut Work, of: Of<'_>, who: AgentId) -> Result<Vec<ModelId>, NoAnswer> {
    let since = match of {
        Of::Task(task) => match task.state {
            State::SentBack | State::Failed => task.sent_back_at.or(task.finished_at),
            State::Running | State::Waiting | State::Done => Some(task.tried_at),
        },
        Of::Answer(_) => None,
    };
    let models: Vec<Uuid> = sqlx::query_scalar(
        "select distinct model_id from app.model_calls
          where refused and agent_id = $1 and (task_id = $2 or answer_id = $3)
            and ($4::timestamptz is null or at >= $4)",
    )
    .bind(Uuid::from(who))
    .bind(of.task().map(Uuid::from))
    .bind(of.answer().map(Uuid::from))
    .bind(since)
    .fetch_all(work.connection())
    .await
    .map_err(Error::from)?;
    Ok(models.into_iter().map(ModelId::from).collect())
}

/// What came of asking one model.
enum Called {
    Answered(String),
    Silent,
    /// It does not want to do this.
    Refused,
    /// It was not asked, because it could pass the limit of its provider.
    NoRoom(NoAnswer),
}

/// Of two providers at their limits, the one that may have room first says how the work goes on.
fn first_to_change(before: Option<NoAnswer>, now: NoAnswer) -> Option<NoAnswer> {
    let order = |why: &NoAnswer| match why {
        NoAnswer::Busy => 0,
        NoAnswer::AtProviderLimit(_) => 1,
        _ => 2,
    };
    Some(match before {
        Some(before) if order(&before) <= order(&now) => before,
        _ => now,
    })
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
