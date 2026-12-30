//! What the owner reads: the questions, and what became of the answers.

use growthos_domain::{ActionId, AgentId, BusinessId, QuestionId, TeamId};
use growthos_store::Work;
use sqlx::FromRow;
use sqlx::types::Json;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::propose::UNDO;
use crate::question::{Filter, PlanStep};
use crate::{Error, stop};

/// How long the inbox still shows a question whose time ran out.
const EXPIRED: Duration = Duration::days(1);

/// How many of the last answers are looked at for one that holds.
const DECISIONS: i64 = 20;

/// A question with everything that the owner may read about it.
#[derive(Clone, Debug)]
pub struct Shown {
    pub id: QuestionId,
    pub agent: AgentId,
    pub team: TeamId,
    pub business: Option<BusinessId>,
    pub filter: Option<Filter>,
    pub question: String,
    pub recommendation: String,
    pub why: String,
    pub cost: String,
    pub yes: String,
    pub no: String,
    pub if_no_answer: String,
    pub plan: Vec<PlanStep>,
    /// What "Always do this" would allow, when it is offered.
    pub always: Option<String>,
    /// What came of the same question before, as the agent told it.
    pub last_time: Option<String>,
    /// What an earlier yes did and an undo did not take back, or not yet.
    pub earlier: Option<Earlier>,
    pub asked_at: OffsetDateTime,
    pub expires_at: Option<OffsetDateTime>,
    pub state: State,
}

/// An earlier yes was done and then undone, and it is not certain that it is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Earlier {
    /// It is still to be taken back, or that is going on. After a stop this waits for the team.
    BeingTakenBack,
    /// Nobody heard whether it was taken back.
    Unsure,
    /// It could not be taken back.
    StillThere,
}

/// Where a question is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Open,
    /// Nobody answered in time.
    Expired(OffsetDateTime),
    Answered(Answered),
}

/// An answer, and what became of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answered {
    pub at: OffsetDateTime,
    pub undo_until: OffsetDateTime,
    pub yes: bool,
    /// A rule was made with it, and it counts.
    pub always: bool,
    pub became: Became,
    /// What was decided, in a few words, as it was written before the answer.
    pub short: String,
    /// The same in whole sentences, with what happens now.
    pub text: String,
    /// When the action starts, if the question named a time and that is still to come.
    pub starts_at: Option<OffsetDateTime>,
}

/// What became of an answer. The words that were written before it are only true when
/// it counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Became {
    /// It holds. After a yes, the action waits, runs or is done.
    Counts(Step),
    /// The action was tried and not done.
    NotDone,
    /// The action was started, and nobody heard whether it was done.
    Unsure,
    /// Everything was stopped before the action started. It is asked again.
    Stopped,
    /// The action was given up before it started.
    GivenUp,
    /// What an earlier yes did is not taken back, so this answer is not how things are.
    Earlier(Earlier),
}

/// How far the action of a question is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Next,
    Doing,
    Done,
}

/// Where a claim of a question comes from.
#[derive(Clone, Debug, PartialEq, Eq, FromRow)]
pub struct Source {
    pub label: String,
    pub url: String,
    pub fetched_at: OffsetDateTime,
}

#[derive(FromRow)]
struct Row {
    id: Uuid,
    agent_id: Uuid,
    team_id: Uuid,
    business_id: Option<Uuid>,
    filter: Option<String>,
    question: String,
    recommendation: String,
    why: String,
    cost_text: String,
    yes_label: String,
    no_label: String,
    if_no_answer: String,
    plan: Json<Vec<PlanStep>>,
    always_text: Option<String>,
    last_time: Option<String>,
    reversal: Option<String>,
    asked_at: OffsetDateTime,
    expires_at: Option<OffsetDateTime>,
    state: String,
    answer: Option<String>,
    answered_at: Option<OffsetDateTime>,
    kept: bool,
    action_state: String,
    stopped: bool,
    starts_at: Option<OffsetDateTime>,
    yes_short: String,
    yes_text: String,
    no_short: String,
    no_text: String,
}

const ROWS: &str = "select q.id, a.agent_id, a.team_id, a.business_id, q.filter, q.question,
        q.recommendation, q.why, q.cost_text, q.yes_label, q.no_label, q.if_no_answer, q.plan,
        q.always_text, q.last_time, q.asked_at, q.expires_at, q.state, q.answer, q.answered_at,
        q.yes_short, q.yes_text, q.no_short, q.no_text,
        a.state as action_state, a.refused_by_stop is not null as stopped,
        case when q.starts_at is not null then a.run_after end as starts_at,
        (select r.state from app.actions r
          where r.reverses_action_id = a.id and r.state <> 'done'
          order by r.id desc limit 1) as reversal,
        exists (select from app.standing_rules r where r.made_from_question_id = q.id
                                                   and r.revoked_at is null) as kept
   from app.questions q join app.actions a on a.id = q.action_id
  where q.replaced_at is null";

impl Row {
    fn earlier(&self) -> Result<Option<Earlier>, Error> {
        Ok(match self.reversal.as_deref() {
            None => None,
            Some("approved" | "running") => Some(Earlier::BeingTakenBack),
            Some("lost") => Some(Earlier::Unsure),
            Some("failed" | "refused") => Some(Earlier::StillThere),
            Some(_) => return Err(Error::Payload),
        })
    }

    fn into_shown(self, stands_still: bool, now: OffsetDateTime) -> Result<Shown, Error> {
        let earlier = self.earlier()?;
        let state = match (self.state.as_str(), self.answered_at, self.expires_at) {
            ("answered", Some(at), _) => {
                let yes = self.answer.as_deref() == Some("yes");
                // A new yes waits until the old one is taken back, and then it counts.
                let waits = yes && earlier == Some(Earlier::BeingTakenBack);
                let became = if let Some(earlier) = earlier.filter(|_| !waits) {
                    Became::Earlier(earlier)
                } else if yes {
                    match self.action_state.as_str() {
                        // The stop holds already, and the action is refused in a moment.
                        "approved" if stands_still => Became::Stopped,
                        "approved" => Became::Counts(Step::Next),
                        "running" => Became::Counts(Step::Doing),
                        "done" => Became::Counts(Step::Done),
                        "failed" => Became::NotDone,
                        "lost" => Became::Unsure,
                        "refused" if self.stopped => Became::Stopped,
                        "refused" => Became::GivenUp,
                        _ => return Err(Error::Payload),
                    }
                } else {
                    Became::Counts(Step::Next)
                };
                let (short, text) = if yes {
                    (self.yes_short, self.yes_text)
                } else {
                    (self.no_short, self.no_text)
                };
                State::Answered(Answered {
                    at,
                    undo_until: at + UNDO,
                    yes,
                    always: self.kept,
                    became,
                    short,
                    text,
                    starts_at: self
                        .starts_at
                        .filter(|at| *at > now && became == Became::Counts(Step::Next)),
                })
            }
            ("expired", _, Some(at)) => State::Expired(at),
            // Nobody can answer it any more, also when that is not written down yet.
            ("open", _, Some(at)) if at <= now && !stands_still => State::Expired(at),
            ("open", ..) => State::Open,
            _ => return Err(Error::Payload),
        };
        Ok(Shown {
            id: self.id.into(),
            agent: self.agent_id.into(),
            team: self.team_id.into(),
            business: self.business_id.map(BusinessId::from),
            filter: self
                .filter
                .map(|word| Filter::read(&word).ok_or(Error::Payload))
                .transpose()?,
            question: self.question,
            recommendation: self.recommendation,
            why: self.why,
            cost: self.cost_text,
            yes: self.yes_label,
            no: self.no_label,
            if_no_answer: self.if_no_answer,
            plan: self.plan.0,
            always: self.always_text,
            last_time: self.last_time,
            earlier,
            asked_at: self.asked_at,
            expires_at: self.expires_at,
            state,
        })
    }
}

async fn shown(work: &mut Work, rows: Vec<Row>, now: OffsetDateTime) -> Result<Vec<Shown>, Error> {
    let stop = stop::last_stop(work).await?;
    rows.into_iter()
        .map(|row| {
            let still = stop
                .as_ref()
                .is_some_and(|stop| stop.holds(row.team_id.into()));
            row.into_shown(still, now)
        })
        .collect()
}

/// Every question that is open, whose time ran out in the last day, or that was answered after
/// `since` or can still be undone. The one that waits the longest comes first.
///
/// # Errors
///
/// The database cannot answer.
pub async fn inbox(
    work: &mut Work,
    since: OffsetDateTime,
    now: OffsetDateTime,
) -> Result<Vec<Shown>, Error> {
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{ROWS} and (q.state = 'open' or (q.state = 'expired' and q.expires_at > $1)
                  or (q.state = 'answered' and q.answered_at >= $2))
          order by q.asked_at, q.id"
    )))
    .bind(now - EXPIRED)
    .bind(since.min(now - UNDO))
    .fetch_all(work.connection())
    .await?;
    let mut all = shown(work, rows, now).await?;
    // One that was open the whole time can have run out long ago.
    all.retain(|one| !matches!(one.state, State::Expired(at) if at <= now - EXPIRED));
    Ok(all)
}

/// The questions about a business that are open, or were asked or answered after `since`. The oldest comes
/// first. One whose time is over can be among them until that is written down.
///
/// # Errors
///
/// The database cannot answer.
pub async fn of_business(
    work: &mut Work,
    business: BusinessId,
    since: OffsetDateTime,
    now: OffsetDateTime,
) -> Result<Vec<Shown>, Error> {
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{ROWS} and a.business_id = $1
            and (q.state = 'open' or q.asked_at >= $2 or q.answered_at >= $2)
          order by q.asked_at, q.id"
    )))
    .bind(Uuid::from(business))
    .bind(since)
    .fetch_all(work.connection())
    .await?;
    shown(work, rows, now).await
}

/// What the owner decided last about a business, of what still holds: no yes that was not done, and none that
/// is being taken back.
///
/// # Errors
///
/// The database cannot answer.
pub async fn last_decision(
    work: &mut Work,
    business: BusinessId,
    now: OffsetDateTime,
) -> Result<Option<Answered>, Error> {
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{ROWS} and a.business_id = $1 and q.state = 'answered'
            and (q.answer = 'no' or a.state in ('approved', 'running', 'done'))
          order by q.answered_at desc, q.id desc limit $2"
    )))
    .bind(Uuid::from(business))
    .bind(DECISIONS)
    .fetch_all(work.connection())
    .await?;
    let all = shown(work, rows, now).await?.into_iter();
    let mut holds = all.filter_map(|one| match one.state {
        State::Answered(answer) if matches!(answer.became, Became::Counts(_)) => Some(answer),
        _ => None,
    });
    Ok(holds.next())
}

/// One question, whatever became of it, with where its claims come from. Nothing when there is
/// none with this id, or when it was asked again since.
///
/// # Errors
///
/// The database cannot answer.
pub async fn question(
    work: &mut Work,
    id: QuestionId,
    now: OffsetDateTime,
) -> Result<Option<(Shown, Vec<Source>)>, Error> {
    let id = Uuid::from(id);
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!("{ROWS} and q.id = $1")))
        .bind(id)
        .fetch_all(work.connection())
        .await?;
    let Some(found) = shown(work, rows, now).await?.pop() else {
        return Ok(None);
    };
    let sources = sqlx::query_as(
        "select label, url, fetched_at from app.question_proof where question_id = $1 order by id",
    )
    .bind(id)
    .fetch_all(work.connection())
    .await?;
    Ok(Some((found, sources)))
}

/// The last question about an action, whatever became of it. Nothing when none was asked.
///
/// # Errors
///
/// The database cannot answer.
pub async fn question_about(
    work: &mut Work,
    action: ActionId,
    now: OffsetDateTime,
) -> Result<Option<Shown>, Error> {
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!("{ROWS} and q.action_id = $1")))
        .bind(Uuid::from(action))
        .fetch_all(work.connection())
        .await?;
    Ok(shown(work, rows, now).await?.pop())
}

/// How many answers are kept as rules.
///
/// # Errors
///
/// The database cannot answer.
pub async fn count_rules(work: &mut Work) -> Result<i64, Error> {
    Ok(
        sqlx::query_scalar("select count(*) from app.standing_rules where revoked_at is null")
            .fetch_one(work.connection())
            .await?,
    )
}

/// The question of an agent that has waited longest for the owner, if one can be answered now.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn oldest_question(
    work: &mut Work,
    agent: AgentId,
    now: OffsetDateTime,
) -> Result<Option<Shown>, Error> {
    // `inbox` gives the oldest first, and says of each whether its time is over.
    let all = inbox(work, now, now).await?;
    Ok(all
        .into_iter()
        .find(|one| one.agent == agent && matches!(one.state, State::Open)))
}
