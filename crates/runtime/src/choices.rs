//! Which model does which kind of work of an agent, how the owner chooses another one, and what the models
//! cost.
//!
//! Everything works inside a [`Work`], so that it is saved together with what the caller does.

use std::collections::HashMap;

use growthos_domain::models::{Away, Models};
use growthos_domain::{AgentId, ChoiceId, Currency, ModelId};
use growthos_store::{Error, Work};
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, Row};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::limit;
use crate::records::{self, optional_id};
use crate::router::{ASKING, CHECKING};

/// So long the owner can take a choice back, like an answer (R-08).
pub const UNDO: Duration = Duration::minutes(10);

/// Which model does one kind of work of an agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice<'a> {
    pub agent: AgentId,
    /// As in the tasks, or [`CHECKING`] or [`ASKING`].
    pub kind: &'a str,
    pub model: ModelId,
    /// Takes over when the first one does not answer.
    pub backup: ModelId,
    /// Whether this work holds personal data.
    pub personal_data: bool,
}

/// A choice that counts now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chosen {
    pub id: ChoiceId,
    pub agent: AgentId,
    pub kind: String,
    pub model: ModelId,
    pub backup: ModelId,
    pub personal_data: bool,
    pub chosen_at: OffsetDateTime,
    /// The one before, when the owner took this one in its place.
    pub instead_of: Option<ChoiceId>,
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
    /// A backup that is the same model is none.
    #[error("the backup is the same model")]
    SameModel,
    #[error("there is no such agent")]
    NoAgent,
    /// Another choice counts since the owner looked, or the time to take it back is over.
    #[error("this choice does not count any more")]
    Changed,
    #[error("the time to take this choice back is over")]
    TooLate,
}

impl From<Away> for Refused {
    fn from(_: Away) -> Self {
        Self::Away
    }
}

/// Sets which model does one kind of work of an agent, from its next task on.
///
/// # Errors
///
/// One of the two may not do this work, or the database refuses.
pub async fn choose(
    work: &mut Work,
    models: &dyn Models,
    choice: Choice<'_>,
    now: OffsetDateTime,
) -> Result<ChoiceId, Refused> {
    hold(work, choice.agent).await?;
    let before = current(work, choice.agent, choice.kind).await?;
    save(work, models, choice, before, None, now).await
}

/// The owner takes other models for the work that `seen` is about, from the next task on. Whether it holds
/// personal data stays as it is.
///
/// # Errors
///
/// As [`choose`], and when `seen` does not count any more.
pub async fn change(
    work: &mut Work,
    models: &dyn Models,
    seen: ChoiceId,
    (model, backup): (ModelId, ModelId),
    now: OffsetDateTime,
) -> Result<ChoiceId, Refused> {
    let before = counting(work, seen).await?;
    let choice = Choice {
        agent: before.agent,
        kind: &before.kind.clone(),
        model,
        backup,
        personal_data: before.personal_data,
    };
    save(work, models, choice, Some(before), Some(seen), now).await
}

/// Brings back the choice that `made` took the place of. A task that began meanwhile goes on with what it
/// began with.
///
/// # Errors
///
/// `made` does not count any more, took the place of none, or is older than [`UNDO`]. Also as [`choose`].
pub async fn undo(
    work: &mut Work,
    models: &dyn Models,
    made: ChoiceId,
    now: OffsetDateTime,
) -> Result<ChoiceId, Refused> {
    let made = counting(work, made).await?;
    let before = made.instead_of.ok_or(Refused::Changed)?;
    if made.chosen_at + UNDO <= now {
        return Err(Refused::TooLate);
    }
    let before = by_id(work, before).await?.ok_or(Refused::Changed)?;
    let choice = Choice {
        agent: before.agent,
        kind: &before.kind,
        model: before.model,
        backup: before.backup,
        personal_data: made.personal_data,
    };
    save(work, models, choice, Some(made), None, now).await
}

/// The choice that counts, held until the work ends.
async fn counting(work: &mut Work, id: ChoiceId) -> Result<Chosen, Refused> {
    let found = by_id(work, id).await?.ok_or(Refused::Changed)?;
    hold(work, found.agent).await?;
    let current = current(work, found.agent, &found.kind).await?;
    current.filter(|one| one.id == id).ok_or(Refused::Changed)
}

/// Two windows at once would both take the place of the same choice.
async fn hold(work: &mut Work, agent: AgentId) -> Result<(), Error> {
    sqlx::query(
        "select pg_advisory_xact_lock(
                  hashtextextended('models ' || app.current_workspace() || ' ' || $1::text, 0))",
    )
    .bind(Uuid::from(agent))
    .execute(work.connection())
    .await?;
    Ok(())
}

async fn save(
    work: &mut Work,
    models: &dyn Models,
    choice: Choice<'_>,
    before: Option<Chosen>,
    instead_of: Option<ChoiceId>,
    now: OffsetDateTime,
) -> Result<ChoiceId, Refused> {
    let agent = records::agent(work, choice.agent).await?;
    let currency = agent.ok_or(Refused::NoAgent)?.monthly_limit.currency;
    if choice.model == choice.backup {
        return Err(Refused::SameModel);
    }
    for id in [choice.model, choice.backup] {
        let model = models.about(id).await?.ok_or(Refused::Unknown(id))?;
        if choice.personal_data && !model.may_see_personal_data() {
            return Err(Refused::PersonalData(id));
        }
        if model.price.currency != currency {
            return Err(Refused::Currency(id));
        }
    }
    // Also when the clock was set back, one choice follows the other.
    let now = before.as_ref().map_or(now, |one| now.max(one.chosen_at));
    if let Some(before) = before {
        let is = (before.model, before.backup, before.personal_data);
        if is == (choice.model, choice.backup, choice.personal_data) {
            return Ok(before.id);
        }
        sqlx::query("update app.agent_models set replaced_at = $2 where id = $1")
            .bind(Uuid::from(before.id))
            .bind(now)
            .execute(work.connection())
            .await
            .map_err(Error::from)?;
    }
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into app.agent_models
           (id, agent_id, task_kind, model_id, backup_model_id, personal_data, chosen_at, instead_of)
         values ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(Uuid::from(choice.agent))
    .bind(choice.kind)
    .bind(Uuid::from(choice.model))
    .bind(Uuid::from(choice.backup))
    .bind(choice.personal_data)
    .bind(now)
    .bind(instead_of.map(Uuid::from))
    .execute(work.connection())
    .await
    .map_err(Error::from)?;
    Ok(id.into())
}

const COLUMNS: &str =
    "select id, agent_id, task_kind, model_id, backup_model_id, personal_data, chosen_at,
        instead_of from app.agent_models";

fn read(row: &PgRow) -> Result<Chosen, Error> {
    Ok(Chosen {
        id: row.try_get::<Uuid, _>("id")?.into(),
        agent: row.try_get::<Uuid, _>("agent_id")?.into(),
        kind: row.try_get("task_kind")?,
        model: row.try_get::<Uuid, _>("model_id")?.into(),
        backup: row.try_get::<Uuid, _>("backup_model_id")?.into(),
        personal_data: row.try_get("personal_data")?,
        chosen_at: row.try_get("chosen_at")?,
        instead_of: optional_id(row, "instead_of")?,
    })
}

async fn by_id(work: &mut Work, id: ChoiceId) -> Result<Option<Chosen>, Error> {
    let row = sqlx::query(AssertSqlSafe(format!("{COLUMNS} where id = $1")))
        .bind(Uuid::from(id))
        .fetch_optional(work.connection())
        .await?;
    row.as_ref().map(read).transpose()
}

async fn current(work: &mut Work, agent: AgentId, kind: &str) -> Result<Option<Chosen>, Error> {
    let sql = format!("{COLUMNS} where agent_id = $1 and task_kind = $2 and replaced_at is null");
    let row = sqlx::query(AssertSqlSafe(sql))
        .bind(Uuid::from(agent))
        .bind(kind)
        .fetch_optional(work.connection())
        .await?;
    row.as_ref().map(read).transpose()
}

/// Every choice that counts now, by the kind of work.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn all(work: &mut Work) -> Result<Vec<Chosen>, Error> {
    let sql = format!("{COLUMNS} where replaced_at is null order by task_kind, id");
    let rows = sqlx::query(AssertSqlSafe(sql))
        .fetch_all(work.connection())
        .await?;
    rows.iter().map(read).collect()
}

/// The model and its backup for work that began at `since`, and whether it holds personal data. What was
/// chosen later counts for later work. Only when it is said later that this kind of work holds personal
/// data, that counts at once (R-20).
pub(crate) async fn for_work(
    work: &mut Work,
    agent: AgentId,
    kind: &str,
    since: OffsetDateTime,
) -> Result<Option<([ModelId; 2], bool)>, Error> {
    let row = sqlx::query(
        "select model_id, backup_model_id,
                personal_data or exists (
                  select from app.agent_models n
                   where n.agent_id = $1 and n.task_kind = $2 and n.replaced_at is null
                     and n.personal_data) as personal_data
           from app.agent_models
          where agent_id = $1 and task_kind = $2
          -- The last one until then. Work that is older than every choice takes the first.
          order by chosen_at <= $3 desc,
                   case when chosen_at <= $3 then chosen_at end desc,
                   case when chosen_at <= $3 then id end desc, chosen_at, id
          limit 1",
    )
    .bind(Uuid::from(agent))
    .bind(kind)
    .bind(since)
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

/// What one model did for one kind of work of an agent since the month began in Helsinki.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used {
    pub agent: AgentId,
    pub kind: String,
    pub model: ModelId,
    /// In millionths of a cent, as in the calls. So many of them add up to what is stored.
    pub millionths: i64,
    pub currency: Currency,
    pub input_tokens: i64,
    pub output_tokens: i64,
}

/// What the models cost since the month began in Helsinki, for each agent, kind of work and model. Nobody
/// knows yet what a call costs that is still going on, so it is left out.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn used_this_month(work: &mut Work, now: OffsetDateTime) -> Result<Vec<Used>, Error> {
    let rows = sqlx::query(
        "select c.agent_id,
                -- A call is about a task or about a question of the owner.
                case when c.task_id is null then $4 when c.agent_id = t.agent_id then t.kind
                     else $3 end as kind, c.model_id,
                sum(c.cost_millionths)::bigint as millionths, c.currency::text as currency,
                coalesce(sum(c.input_tokens), 0)::bigint as input_tokens,
                coalesce(sum(c.output_tokens), 0)::bigint as output_tokens
           from app.model_calls c left join app.tasks t on t.id = c.task_id
          where c.at >= date_trunc('month', $1 at time zone 'Europe/Helsinki')
                        at time zone 'Europe/Helsinki'
            and (c.state <> 'asked' or c.at <= $2)
          group by 1, 2, 3, 5 order by 1, 2, 3, 5",
    )
    .bind(now)
    .bind(now - limit::LONGEST_CALL)
    .bind(CHECKING)
    .bind(ASKING)
    .fetch_all(work.connection())
    .await?;
    rows.iter()
        .map(|row| {
            let currency = Currency::parse(row.try_get("currency")?)
                .ok_or_else(|| sqlx::Error::Decode("this is no currency".into()))?;
            Ok(Used {
                agent: row.try_get::<Uuid, _>("agent_id")?.into(),
                kind: row.try_get("kind")?,
                model: row.try_get::<Uuid, _>("model_id")?.into(),
                millionths: row.try_get("millionths")?,
                currency,
                input_tokens: row.try_get("input_tokens")?,
                output_tokens: row.try_get("output_tokens")?,
            })
        })
        .collect()
}

/// Models that do not answer, since when, and for whom others did their work since.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quiet {
    pub since: OffsetDateTime,
    pub agents: Vec<AgentId>,
}

/// Which of these groups of models do not answer: one was asked without an answer, and none of the group
/// answered since. A group is one model, or all of a provider.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn quiet(work: &mut Work, groups: &[Vec<ModelId>]) -> Result<Vec<Option<Quiet>>, Error> {
    let (mut places, mut models) = (Vec::<i32>::new(), Vec::<Uuid>::new());
    for (place, group) in (0..).zip(groups) {
        places.extend(group.iter().map(|_| place));
        models.extend(group.iter().map(|id| Uuid::from(*id)));
    }
    let rows: Vec<(i32, OffsetDateTime, Vec<Uuid>)> = sqlx::query_as(
        "with member as (select * from unnest($1::int[], $2::uuid[]) as m (place, model_id)),
              answered as (
                select m.place, max((select max(c.at) from app.model_calls c
                                      where c.model_id = m.model_id and (c.state = 'answered' or c.refused))) as at
                  from member m group by m.place),
              silent as (
                select m.place, min(c.at) as since
                  from member m
                  join app.model_calls c on c.model_id = m.model_id and c.state in ('silent', 'unsure') and not c.refused
                  left join answered a on a.place = m.place
                 where a.at is null or c.at > a.at
                 group by m.place)
         select s.place, s.since,
                coalesce((select array_agg(distinct c.agent_id)
                            from member m
                            join app.model_calls c on c.instead_of_model_id = m.model_id
                           where m.place = s.place and c.state = 'answered' and c.at >= s.since), '{}')
           from silent s",
    )
    .bind(places)
    .bind(models)
    .fetch_all(work.connection())
    .await?;
    let mut quiet: HashMap<i32, Quiet> = rows
        .into_iter()
        .map(|(place, since, agents)| {
            let agents = agents.into_iter().map(AgentId::from).collect();
            (place, Quiet { since, agents })
        })
        .collect();
    Ok((0..)
        .zip(groups)
        .map(|(place, _)| quiet.remove(&place))
        .collect())
}
