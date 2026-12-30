//! What the owner asked an agent, what it did to find out, and what came of it.

use growthos_domain::{ActionId, AgentId, AnswerId, BusinessId, QuestionId};
use growthos_store::events::{self, Event};
use growthos_store::{Error, Work, jobs};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use sqlx::postgres::PgRow;
use sqlx::types::Json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::written::Need;

/// The kind of the job that looks for an answer. Its subject is the answer.
pub const ANSWER: &str = "answer.look";

/// Where it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Looking,
    Answered,
    /// Nobody knows, and somebody said how to find out (R-16).
    Unknown,
    /// Nobody looked it up, or not to the end.
    Failed,
}

impl State {
    const ALL: [Self; 4] = [Self::Looking, Self::Answered, Self::Unknown, Self::Failed];

    #[must_use]
    pub const fn stored(self) -> &'static str {
        match self {
            Self::Looking => "looking",
            Self::Answered => "answered",
            Self::Unknown => "unknown",
            Self::Failed => "failed",
        }
    }
}

/// Something that an agent did to find out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub agent: Uuid,
    pub text: String,
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
}

/// Where an answer comes from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub label: String,
    pub url: Option<String>,
    /// When it was read there, or since when it is known.
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
}

/// A question of the owner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    pub id: AnswerId,
    pub question: String,
    /// Nothing for whoever knows best.
    pub asked: Option<AgentId>,
    /// The one before it in the same talk.
    pub after: Option<AnswerId>,
    /// The question of this agent that the owner is about to answer.
    pub about: Option<QuestionId>,
    pub asked_at: OffsetDateTime,
    /// Who answers, once that is known.
    pub agent: Option<AgentId>,
    pub state: State,
    pub steps: Vec<Line>,
    /// The answer, or that nobody knows, or why there is none.
    pub text: Option<String>,
    /// How to find out, when nobody knows.
    pub way: Option<String>,
    pub sources: Vec<Source>,
    pub over_at: Option<OffsetDateTime>,
    /// The owner wants a task made of the one before it. Then `text` is the title of the task.
    pub makes_task: bool,
    /// What that task does that needs the owner's yes.
    pub needs: Vec<Need>,
    /// What the owner was asked to approve for it.
    pub action: Option<ActionId>,
}

/// How it ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum End {
    Answered {
        text: String,
        sources: Vec<Source>,
    },
    Unknown {
        text: String,
        way: String,
    },
    Failed {
        why: String,
    },
    /// A task was written. It started, or it waits for the owner.
    Task {
        title: String,
        needs: Vec<Need>,
        action: Option<ActionId>,
    },
}

/// What the owner asks, and whom.
#[derive(Clone, Copy, Debug)]
pub struct New<'a> {
    pub question: &'a str,
    /// Nothing for whoever knows best.
    pub asked: Option<AgentId>,
    pub after: Option<AnswerId>,
    /// The question that the owner asks about before answering it. Then `asked` is whoever asked it.
    pub about: Option<QuestionId>,
}

/// Asks. An agent looks for the answer as soon as a worker is free.
///
/// # Errors
///
/// The database refuses, for example because the question says nothing or there is no such agent.
pub async fn ask(work: &mut Work, new: New<'_>, now: OffsetDateTime) -> Result<AnswerId, Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into app.answers (id, question, asked_agent_id, after_id, asked_at, question_id)
         values ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(new.question)
    .bind(new.asked.map(Uuid::from))
    .bind(new.after.map(Uuid::from))
    .bind(now)
    .bind(new.about.map(Uuid::from))
    .execute(work.connection())
    .await?;
    jobs::add(work, ANSWER, &format!("{ANSWER}:{id}"), id, now).await?;
    Ok(id.into())
}

/// The business of the task for which an agent asked what this answer is about. Nothing when it is about no
/// question, or that came from no task for a business.
///
/// # Errors
///
/// The database cannot answer.
pub async fn business_asked_about(
    work: &mut Work,
    id: AnswerId,
) -> Result<Option<BusinessId>, Error> {
    let business: Option<Option<Uuid>> = sqlx::query_scalar(
        "select t.business_id from app.answers a
           join app.questions q on q.id = a.question_id
           join app.task_steps s on s.action_id = q.action_id
           join app.tasks t on t.id = s.task_id
          where a.id = $1",
    )
    .bind(Uuid::from(id))
    .fetch_optional(work.connection())
    .await?;
    Ok(business.flatten().map(BusinessId::from))
}

/// The words that stand for the question when the owner wants a task.
const MAKE_A_TASK: &str = "Turn this into a task";

/// Asks for a task made of `from`, which was answered. Whoever answered writes it. Pressed again, it is the same
/// one, unless nothing came of it.
///
/// # Errors
///
/// The database refuses, for example because nobody answered.
pub async fn make_task(
    work: &mut Work,
    from: &Answer,
    now: OffsetDateTime,
) -> Result<AnswerId, Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into app.answers (id, question, asked_agent_id, after_id, asked_at, makes_task)
         values ($1, $2, $3, $4, $5, true)",
    )
    .bind(id)
    .bind(MAKE_A_TASK)
    .bind(from.agent.map(Uuid::from))
    .bind(Uuid::from(from.id))
    .bind(now)
    .execute(work.connection())
    .await?;
    jobs::add(work, ANSWER, &format!("{ANSWER}:{id}"), id, now).await?;
    Ok(id.into())
}

/// Holds an answer until `work` ends, so that no task is made of it meanwhile.
///
/// # Errors
///
/// The database cannot answer.
pub async fn hold(work: &mut Work, id: AnswerId) -> Result<(), Error> {
    sqlx::query("select from app.answers where id = $1 for update")
        .bind(Uuid::from(id))
        .fetch_optional(work.connection())
        .await?;
    Ok(())
}

/// Holds the answer that a written task is made of, and says which one that is.
pub(crate) async fn hold_what_it_is_made_of(
    work: &mut Work,
    written: AnswerId,
) -> Result<Option<AnswerId>, Error> {
    let from: Option<Uuid> =
        sqlx::query_scalar("select after_id from app.answers where id = $1 and makes_task")
            .bind(Uuid::from(written))
            .fetch_optional(work.connection())
            .await?;
    let from = from.map(AnswerId::from);
    if let Some(from) = from {
        hold(work, from).await?;
    }
    Ok(from)
}

/// The tasks that were made of an answer or are being made, the last one first.
///
/// # Errors
///
/// The database cannot answer.
pub async fn tasks_of(work: &mut Work, id: AnswerId) -> Result<Vec<Answer>, Error> {
    let found = sqlx::query(sqlx::AssertSqlSafe(format!(
        "{COLUMNS} where after_id = $1 and makes_task order by id desc"
    )))
    .bind(Uuid::from(id))
    .fetch_all(work.connection())
    .await?;
    found.iter().map(read).collect()
}

const COLUMNS: &str =
    "select id, question, asked_agent_id, after_id, asked_at, agent_id, state, steps, text,
        way, sources, over_at, question_id, makes_task, needs, action_id from app.answers";

/// Finds one. Nothing if there is none with this id in this workspace.
///
/// # Errors
///
/// The database cannot answer.
pub async fn answer(work: &mut Work, id: AnswerId) -> Result<Option<Answer>, Error> {
    let found = sqlx::query(sqlx::AssertSqlSafe(format!("{COLUMNS} where id = $1")))
        .bind(Uuid::from(id))
        .fetch_optional(work.connection())
        .await?;
    found.as_ref().map(read).transpose()
}

/// This one and those before it in the same talk, the oldest first, and never more than `count`. Empty if
/// there is none with this id in this workspace.
///
/// # Errors
///
/// The database cannot answer.
pub async fn talk(work: &mut Work, id: AnswerId, count: i32) -> Result<Vec<Answer>, Error> {
    let found = sqlx::query(sqlx::AssertSqlSafe(format!(
        "with recursive talk (one, before, back) as (
           select id, after_id, 1 from app.answers where id = $1
           union all
           select a.id, a.after_id, back + 1 from app.answers a join talk on a.id = before where back < $2
         )
         {COLUMNS} join talk on id = one order by back desc"
    )))
    .bind(Uuid::from(id))
    .bind(count)
    .fetch_all(work.connection())
    .await?;
    found.iter().map(read).collect()
}

/// The last one that the owner asked about a question of an agent. Until `work` ends nobody else asks about
/// it, so that two at once do not both go on from the same one.
///
/// # Errors
///
/// The database cannot answer.
pub async fn hold_last_about(
    work: &mut Work,
    question: QuestionId,
) -> Result<Option<Answer>, Error> {
    sqlx::query("select pg_advisory_xact_lock(hashtextextended('ask back ' || $1, 0))")
        .bind(Uuid::from(question).to_string())
        .execute(work.connection())
        .await?;
    last_about(work, question).await
}

/// The last one that the owner asked about a question of an agent.
///
/// # Errors
///
/// The database cannot answer.
pub async fn last_about(work: &mut Work, question: QuestionId) -> Result<Option<Answer>, Error> {
    // By the id, which is made while the question is held. The time was read before that.
    let found = sqlx::query(sqlx::AssertSqlSafe(format!(
        "{COLUMNS} where question_id = $1 order by id desc limit 1"
    )))
    .bind(Uuid::from(question))
    .fetch_optional(work.connection())
    .await?;
    found.as_ref().map(read).transpose()
}

/// The last ones that the owner asked, the newest first, without those about a question of an agent, and without the tasks.
///
/// # Errors
///
/// The database cannot answer.
pub async fn lately(work: &mut Work, count: i64) -> Result<Vec<Answer>, Error> {
    let found = sqlx::query(sqlx::AssertSqlSafe(format!(
        "{COLUMNS} where question_id is null and not makes_task order by asked_at desc, id desc limit $1"
    )))
    .bind(count)
    .fetch_all(work.connection())
    .await?;
    found.iter().map(read).collect()
}

fn read(row: &PgRow) -> Result<Answer, Error> {
    let agent = |column| row.try_get::<Option<Uuid>, _>(column);
    let state: &str = row.try_get("state")?;
    let state = State::ALL.into_iter().find(|one| one.stored() == state);
    let Json(steps) = row.try_get("steps")?;
    let Json(sources) = row.try_get("sources")?;
    let needs: Vec<String> = row.try_get("needs")?;
    let needs: Option<Vec<_>> = needs.iter().map(|need| Need::read(need)).collect();
    Ok(Answer {
        id: row.try_get::<Uuid, _>("id")?.into(),
        question: row.try_get("question")?,
        asked: agent("asked_agent_id")?.map(Into::into),
        after: agent("after_id")?.map(Into::into),
        about: row
            .try_get::<Option<Uuid>, _>("question_id")?
            .map(Into::into),
        asked_at: row.try_get("asked_at")?,
        agent: agent("agent_id")?.map(Into::into),
        state: state.ok_or_else(|| sqlx::Error::Decode("this is no state of an answer".into()))?,
        steps,
        text: row.try_get("text")?,
        way: row.try_get("way")?,
        sources,
        over_at: row.try_get("over_at")?,
        makes_task: row.try_get("makes_task")?,
        needs: needs.ok_or_else(|| sqlx::Error::Decode("this is nothing a task does".into()))?,
        action: row.try_get::<Option<Uuid>, _>("action_id")?.map(Into::into),
    })
}

/// Whether the question before this one in the talk is still looked at.
pub(crate) async fn waits(work: &mut Work, id: AnswerId) -> Result<bool, Error> {
    Ok(sqlx::query_scalar(
        "select exists (select from app.answers a join app.answers b on b.id = a.after_id
                         where a.id = $1 and b.state = 'looking')",
    )
    .bind(Uuid::from(id))
    .fetch_one(work.connection())
    .await?)
}

/// Begins to look, also again after a worker was gone. What an agent wrote to the owner in a
/// question can be personal. Nothing when it is over.
pub(crate) async fn begin(work: &mut Work, id: AnswerId) -> Result<Option<Answer>, Error> {
    sqlx::query(
        "update app.answers
            set steps = '[]', agent_id = null,
                has_personal_data = has_personal_data or question_id is not null
          where id = $1 and state = 'looking'",
    )
    .bind(Uuid::from(id))
    .execute(work.connection())
    .await?;
    let answer = answer(work, id).await?;
    Ok(answer.filter(|answer| answer.state == State::Looking))
}

/// What was said before in a talk.
pub(crate) struct Before {
    pub answer: Answer,
    /// The title of the task that was made of it last.
    pub task: Option<String>,
}

/// What was said last before this one in the talk. Where there was no answer, or the answer became a task, it
/// is the one before that. If one of them saw personal data, this one has seen it too.
pub(crate) async fn before(work: &mut Work, of: &Answer) -> Result<Option<Before>, Error> {
    let mut at = of.after;
    let mut task = None;
    while let Some(id) = at {
        let one = answer(work, id).await?;
        if seen_personal_data(work, id).await? {
            has_seen_personal_data(work, of.id).await?;
        }
        match one {
            Some(one) if one.state == State::Failed => at = one.after,
            Some(one) if one.makes_task => {
                at = one.after;
                task = task.or(one.text);
            }
            found => return Ok(found.map(|answer| Before { answer, task })),
        }
    }
    Ok(None)
}

/// Tells the owner what an agent does to find out.
pub(crate) async fn say(work: &mut Work, id: AnswerId, line: &Line) -> Result<(), Error> {
    sqlx::query(
        "update app.answers set agent_id = $2, steps = steps || $3 where id = $1 and state = 'looking'",
    )
    .bind(Uuid::from(id))
    .bind(line.agent)
    .bind(Json([line]))
    .execute(work.connection())
    .await?;
    events::tell(work, Event::TalkLine(id)).await
}

/// Says what came of it. `agent` is whoever found out. A second end changes nothing.
pub(crate) async fn end(
    work: &mut Work,
    id: AnswerId,
    agent: Option<AgentId>,
    end: &End,
    now: OffsetDateTime,
) -> Result<(), Error> {
    let (state, text, way, sources) = match end {
        End::Answered { text, sources } => (State::Answered, text, None, sources.as_slice()),
        End::Unknown { text, way } => (State::Unknown, text, Some(way), &[][..]),
        End::Failed { why } => (State::Failed, why, None, &[][..]),
        End::Task { title, .. } => (State::Answered, title, None, &[][..]),
    };
    let (needs, action) = match end {
        End::Task { needs, action, .. } => (needs.as_slice(), *action),
        _ => (&[][..], None),
    };
    let needs: Vec<_> = needs.iter().map(|need| need.stored()).collect();
    sqlx::query(
        "update app.answers
            set state = $2, text = $3, way = $4, sources = $5, agent_id = coalesce($6, agent_id), over_at = $7,
                needs = $8, action_id = $9
          where id = $1 and state = 'looking'",
    )
    .bind(Uuid::from(id))
    .bind(state.stored())
    .bind(text)
    .bind(way)
    .bind(Json(sources))
    .bind(agent.map(Uuid::from))
    .bind(now)
    .bind(needs)
    .bind(action.map(Uuid::from))
    .execute(work.connection())
    .await?;
    events::tell(work, Event::TalkLine(id)).await
}

/// Notes that this answer has seen personal data.
pub(crate) async fn has_seen_personal_data(work: &mut Work, id: AnswerId) -> Result<(), Error> {
    sqlx::query(
        "update app.answers set has_personal_data = true where id = $1 and not has_personal_data",
    )
    .bind(Uuid::from(id))
    .execute(work.connection())
    .await?;
    Ok(())
}

/// Whether this answer has seen personal data.
pub(crate) async fn seen_personal_data(work: &mut Work, id: AnswerId) -> Result<bool, Error> {
    Ok(
        sqlx::query_scalar("select has_personal_data from app.answers where id = $1")
            .bind(Uuid::from(id))
            .fetch_one(work.connection())
            .await?,
    )
}
