//! Questions to the owner, and what the owner answers.

use growthos_domain::gate::{Act, MoneyAct, NeverARule, Scope, StandingRule};
use growthos_domain::{BudgetId, MemberId, Money, QuestionId};
use growthos_store::Work;
use serde::Serialize;
use serde_json::json;
use sqlx::Row;
use sqlx::postgres::PgRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::action::{Prepared, Stored, hash};
use crate::log::{self, Actor};
use crate::propose::{Yes, approve};
use crate::{Error, Outcome};

/// Everything that the owner reads before an answer (R-06). Every part is needed.
#[derive(Clone, Debug)]
pub struct NewQuestion<'a> {
    pub question: &'a str,
    pub recommendation: &'a str,
    pub why: &'a str,
    /// What it costs, in words.
    pub cost: &'a str,
    /// The words on the two buttons.
    pub yes: &'a str,
    pub no: &'a str,
    pub no_answer: NoAnswer<'a>,
    pub deadline: Deadline,
    /// When it starts after a yes. Nothing when at once.
    pub starts_at: Option<OffsetDateTime>,
    pub filter: Option<Filter>,
    /// What happens after a yes, step by step.
    pub plan: &'a [Step<'a>],
    pub proof: &'a [Proof<'a>],
    /// "Always do this", when it is offered.
    pub always: Option<Always<'a>>,
}

/// What happens when nobody answers in time.
#[derive(Clone, Debug)]
pub struct NoAnswer<'a> {
    pub text: &'a str,
    /// Nothing, or something that the agent may do without asking. Only with a deadline.
    pub then: Option<Prepared>,
}

/// By when the owner must answer. Having no deadline is said, never left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deadline {
    At(OffsetDateTime),
    None,
}

/// Which tab of the inbox shows the question, beside the one with all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Money,
    Start,
    Access,
}

/// One line of the plan, such as "Move €150 to search ads" and "Clara, next".
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Step<'a> {
    pub text: &'a str,
    pub who: &'a str,
}

/// Where a claim comes from, and how old it is.
#[derive(Clone, Copy, Debug)]
pub struct Proof<'a> {
    pub label: &'a str,
    pub url: &'a str,
    pub fetched_at: OffsetDateTime,
}

/// An offer of "Always do this", with the words that the owner reads beside it.
#[derive(Clone, Copy, Debug)]
pub struct Always<'a> {
    pub text: &'a str,
    pub scope: AlwaysFor,
    /// For money: moves inside this budget, up to this amount a month. For an ordinary action
    /// nothing, and then it covers the same kind of action.
    pub moves: Option<(BudgetId, Money)>,
}

/// For whom an "Always do this" would count: the agent that asks, its business or its role.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlwaysFor {
    Agent,
    Business,
    Role,
}

/// What the owner said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Yes { always: bool },
    No,
}

impl AlwaysFor {
    pub(crate) const fn stored(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Business => "business",
            Self::Role => "role",
        }
    }
}

/// Makes the rule that is offered with a question about `asked`.
///
/// It is offered only for what the question is about: the same kind of ordinary action, or moves
/// inside the budget that the question is about. Never for paying someone, publishing, a message or
/// a trade (R-05).
pub(crate) fn rule_for(
    asked: &Prepared,
    scope: Scope,
    moves: Option<(BudgetId, Money)>,
) -> Result<StandingRule, NeverARule> {
    match (&asked.act, moves) {
        (
            Act::Money(
                MoneyAct::MoveInside { budget: about, .. }
                | MoneyAct::RaiseBudget { budget: about },
            ),
            Some((budget, up_to)),
        ) if budget == *about && up_to.currency == asked.cost.currency => {
            let act = Act::Money(MoneyAct::MoveInside {
                budget,
                amount: up_to,
            });
            StandingRule::new(scope, &act, Some(up_to))
        }
        // A rule would not cover one that costs money, so it is not promised.
        (act @ Act::Ordinary(_), None) if asked.cost.cents == 0 => {
            StandingRule::new(scope, act, None)
        }
        _ => Err(NeverARule),
    }
}

/// A question as its row holds it: all that the owner is shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Shown {
    id: Uuid,
    question: String,
    recommendation: String,
    why: String,
    cost: String,
    yes: String,
    no: String,
    if_no_answer: String,
    no_answer_action: Option<Uuid>,
    /// Times are in microseconds, which is what Postgres keeps.
    expires_at: Option<i128>,
    starts_at: Option<i128>,
    filter: Option<String>,
    plan: String,
    always: Option<Offer>,
    proof: Vec<(String, String, i128)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Offer {
    text: String,
    scope: String,
    budget: Option<Uuid>,
    up_to_cents: Option<i64>,
}

const fn micros(at: OffsetDateTime) -> i128 {
    at.unix_timestamp_nanos() / 1_000
}

impl Shown {
    fn new(id: Uuid, new: &NewQuestion<'_>, no_answer_action: Option<Uuid>) -> Result<Self, Error> {
        Ok(Self {
            id,
            question: new.question.to_owned(),
            recommendation: new.recommendation.to_owned(),
            why: new.why.to_owned(),
            cost: new.cost.to_owned(),
            yes: new.yes.to_owned(),
            no: new.no.to_owned(),
            if_no_answer: new.no_answer.text.to_owned(),
            no_answer_action,
            expires_at: match new.deadline {
                Deadline::At(at) => Some(micros(at)),
                Deadline::None => None,
            },
            starts_at: new.starts_at.map(micros),
            filter: new.filter.map(|filter| {
                match filter {
                    Filter::Money => "money",
                    Filter::Start => "start",
                    Filter::Access => "access",
                }
                .to_owned()
            }),
            plan: serde_json::to_string(new.plan)?,
            always: new.always.map(|always| Offer {
                text: always.text.to_owned(),
                scope: always.scope.stored().to_owned(),
                budget: always.moves.map(|(budget, _)| budget.into()),
                up_to_cents: always.moves.map(|(_, up_to)| up_to.cents),
            }),
            proof: new
                .proof
                .iter()
                .map(|proof| {
                    (
                        proof.label.to_owned(),
                        proof.url.to_owned(),
                        micros(proof.fetched_at),
                    )
                })
                .collect(),
        })
    }

    /// The columns that [`Shown::read`] needs, of `app.questions q`.
    const COLUMNS: &'static str = "q.id as question_id, q.question, q.recommendation, q.why,
        q.cost_text, q.yes_label, q.no_label, q.if_no_answer, q.no_answer_action_id, q.expires_at,
        q.starts_at, q.filter, q.plan::text as plan, q.always_text, q.always_scope,
        q.always_budget_id, q.always_up_to_cents, q.shown_hash, q.state as question_state";

    fn read(row: &PgRow, proof: Vec<(String, String, OffsetDateTime)>) -> Result<Self, Error> {
        let time = |column| -> Result<_, sqlx::Error> {
            Ok(row
                .try_get::<Option<OffsetDateTime>, _>(column)?
                .map(micros))
        };
        Ok(Self {
            id: row.try_get("question_id")?,
            question: row.try_get("question")?,
            recommendation: row.try_get("recommendation")?,
            why: row.try_get("why")?,
            cost: row.try_get("cost_text")?,
            yes: row.try_get("yes_label")?,
            no: row.try_get("no_label")?,
            if_no_answer: row.try_get("if_no_answer")?,
            no_answer_action: row.try_get("no_answer_action_id")?,
            expires_at: time("expires_at")?,
            starts_at: time("starts_at")?,
            filter: row.try_get("filter")?,
            plan: row.try_get("plan")?,
            always: match row.try_get("always_text")? {
                Some(text) => Some(Offer {
                    text,
                    scope: row.try_get("always_scope")?,
                    budget: row.try_get("always_budget_id")?,
                    up_to_cents: row.try_get("always_up_to_cents")?,
                }),
                None => None,
            },
            proof: proof
                .into_iter()
                .map(|(label, url, at)| (label, url, micros(at)))
                .collect(),
        })
    }
}

/// Stores the question about `asked`, which must be stored already.
pub(crate) async fn ask(
    work: &mut Work,
    asked: &Stored,
    new: &NewQuestion<'_>,
    then: Option<&Stored>,
    now: OffsetDateTime,
) -> Result<QuestionId, Error> {
    let id = Uuid::now_v7();
    let shown = Shown::new(id, new, then.map(|then| then.id))?;
    let expires_at = match new.deadline {
        Deadline::At(at) => Some(at),
        Deadline::None => None,
    };
    sqlx::query(
        "insert into app.questions (id, action_id, question, recommendation, why, cost_text,
                                    yes_label, no_label, if_no_answer, no_answer_action_id,
                                    no_deadline, expires_at, starts_at, filter, plan, always_text,
                                    always_scope, always_budget_id, always_up_to_cents, shown_hash,
                                    asked_at)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15::text::json, $16,
                 $17, $18, $19, $20, $21)",
    )
    .bind(id)
    .bind(asked.id)
    .bind(&shown.question)
    .bind(&shown.recommendation)
    .bind(&shown.why)
    .bind(&shown.cost)
    .bind(&shown.yes)
    .bind(&shown.no)
    .bind(&shown.if_no_answer)
    .bind(shown.no_answer_action)
    .bind(new.deadline == Deadline::None)
    .bind(expires_at)
    .bind(new.starts_at)
    .bind(&shown.filter)
    .bind(&shown.plan)
    .bind(shown.always.as_ref().map(|offer| &offer.text))
    .bind(shown.always.as_ref().map(|offer| &offer.scope))
    .bind(shown.always.as_ref().and_then(|offer| offer.budget))
    .bind(shown.always.as_ref().and_then(|offer| offer.up_to_cents))
    .bind(hash(&(asked, then, &shown))?)
    .bind(now)
    .execute(work.connection())
    .await?;
    for proof in new.proof {
        sqlx::query(
            "insert into app.question_proof (id, question_id, label, url, fetched_at)
             values ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(proof.label)
        .bind(proof.url)
        .bind(proof.fetched_at)
        .execute(work.connection())
        .await?;
    }
    log::write(
        work,
        now,
        Actor::Agent(asked.from.agent),
        "asked",
        asked.id,
        &json!({ "question": id }),
    )
    .await?;
    Ok(id.into())
}

/// A question that was read back, with the hash of what is there now.
pub(crate) struct Read {
    shown: Shown,
    starts_at: Option<OffsetDateTime>,
    expires_at: Option<OffsetDateTime>,
    state: String,
    /// The hash of what the owner was shown when it was asked.
    asked_hash: Vec<u8>,
    /// The hash of what the rows say now.
    pub hash: Vec<u8>,
}

/// Reads the question about an action, if there is one.
pub(crate) async fn about(work: &mut Work, asked: &Stored) -> Result<Option<Read>, Error> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "select {} from app.questions q where q.action_id = $1 for update",
        Shown::COLUMNS
    )))
    .bind(asked.id)
    .fetch_optional(work.connection())
    .await?;
    let Some(row) = row else { return Ok(None) };
    let proof = sqlx::query_as(
        "select label, url, fetched_at from app.question_proof where question_id = $1 order by id",
    )
    .bind(row.try_get::<Uuid, _>("question_id")?)
    .fetch_all(work.connection())
    .await?;
    let shown = Shown::read(&row, proof)?;
    let then = match shown.no_answer_action {
        Some(then) => Some(stored(work, then).await?),
        None => None,
    };
    Ok(Some(Read {
        hash: hash(&(asked, then.as_ref(), &shown))?,
        starts_at: row.try_get("starts_at")?,
        expires_at: row.try_get("expires_at")?,
        state: row.try_get("question_state")?,
        asked_hash: row.try_get("shown_hash")?,
        shown,
    }))
}

async fn stored(work: &mut Work, id: Uuid) -> Result<Stored, Error> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "select {} from app.actions a where a.id = $1 for update",
        Stored::COLUMNS
    )))
    .bind(id)
    .fetch_optional(work.connection())
    .await?
    .ok_or(Error::Unknown)?;
    Ok(Stored::read(&row)?)
}

/// Stores the owner's answer. A yes approves exactly what was shown, and nothing else.
///
/// # Errors
///
/// The question is unknown, answered or expired, it is no longer what was shown, or "Always do
/// this" was not offered. Then the caller must drop `work` without saving it.
pub async fn answer(
    work: &mut Work,
    question: QuestionId,
    member: MemberId,
    answer: Answer,
    now: OffsetDateTime,
) -> Result<Outcome, Error> {
    let action: Uuid = sqlx::query_scalar("select action_id from app.questions where id = $1")
        .bind(Uuid::from(question))
        .fetch_optional(work.connection())
        .await?
        .ok_or(Error::Unknown)?;
    // The action first and then its question, as everywhere here. In another order two could each
    // wait for the other.
    let asked = stored(work, action).await?;
    let read = about(work, &asked).await?.ok_or(Error::Unknown)?;
    if read.state != "open" {
        return Err(Error::NotOpen);
    }
    if read.expires_at.is_some_and(|at| at <= now) {
        return Err(Error::Expired);
    }
    if read.hash != read.asked_hash {
        return Err(Error::Changed);
    }
    sqlx::query(
        "update app.questions
            set state = 'answered', answer = $2, answered_at = $3, answered_by = $4 where id = $1",
    )
    .bind(Uuid::from(question))
    .bind(if answer == Answer::No { "no" } else { "yes" })
    .bind(now)
    .bind(Uuid::from(member))
    .execute(work.connection())
    .await?;
    // It was answered, so what happens with no answer never does.
    sqlx::query("update app.actions set state = 'refused' where id = $1")
        .bind(read.shown.no_answer_action)
        .execute(work.connection())
        .await?;
    let owner = Actor::Owner(member.into());
    let Answer::Yes { always } = answer else {
        sqlx::query("update app.actions set state = 'refused' where id = $1")
            .bind(action)
            .execute(work.connection())
            .await?;
        log::write(work, now, owner, "declined", action, &json!({})).await?;
        return Ok(Outcome::Refused(asked.action()));
    };
    if always {
        let offer = read.shown.always.as_ref().ok_or(Error::NotOffered)?;
        let rule = make_rule(work, &asked, question, offer, now).await?;
        log::write(
            work,
            now,
            owner,
            "rule_made",
            action,
            &json!({ "rule": rule }),
        )
        .await?;
    }
    approve(
        work,
        &asked,
        Yes::Owner(member),
        &read.hash,
        read.starts_at,
        now,
    )
    .await?;
    Ok(Outcome::Approved(asked.action()))
}

/// Stores the rule that was offered. It was checked when the question was asked, and nothing that
/// was shown has changed since.
async fn make_rule(
    work: &mut Work,
    asked: &Stored,
    question: QuestionId,
    offer: &Offer,
    now: OffsetDateTime,
) -> Result<Uuid, Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into app.standing_rules (id, scope, agent_id, business_id, role, kind, budget_id,
                                         up_to_cents, currency, text, made_from_question_id,
                                         made_at)
         values ($1, $2, case when $2 = 'agent' then $3 end, case when $2 = 'business' then $4 end,
                 case when $2 = 'role' then $5 end, case when $7 is null then $6 end, $7, $8,
                 case when $7 is not null then $9 end, $10, $11, $12)",
    )
    .bind(id)
    .bind(&offer.scope)
    .bind(asked.from.agent)
    .bind(asked.from.business)
    .bind(&asked.from.role)
    .bind(&asked.facts.kind)
    .bind(offer.budget)
    .bind(offer.up_to_cents)
    .bind(&asked.facts.currency)
    .bind(&offer.text)
    .bind(Uuid::from(question))
    .bind(now)
    .execute(work.connection())
    .await?;
    Ok(id)
}
