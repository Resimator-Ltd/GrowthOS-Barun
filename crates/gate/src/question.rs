//! Questions to the owner, and what the owner answers.

use growthos_domain::gate::{Act, MoneyAct, NeverARule, Scope, StandingRule};
use growthos_domain::{BudgetId, MemberId, Money, QuestionId};
use growthos_store::events::{self, Event};
use growthos_store::{Work, jobs};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;
use sqlx::postgres::PgRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::action::{Prepared, Stored, hash, stored};
use crate::log::{self, Actor};
use crate::propose::{Yes, approve};
use crate::{DEADLINE, Error, Outcome, stop};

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
    /// What the owner reads after each of them.
    pub after_yes: Decided<'a>,
    pub after_no: Decided<'a>,
    pub no_answer: NoAnswer<'a>,
    pub deadline: Deadline,
    /// When it starts after a yes. Nothing when at once.
    pub starts_at: Option<OffsetDateTime>,
    pub filter: Option<Filter>,
    /// What happens after a yes, step by step.
    pub plan: &'a [Step<'a>],
    pub proof: &'a [Proof<'a>],
    /// What came of the same question before, when it was ever asked.
    /// Without it there is no "Always do this", because the first time is no repeat (R-05).
    pub last_time: Option<&'a str>,
    /// "Always do this", when it is offered.
    pub always: Option<Always<'a>>,
}

/// What an answer decides, such as "Ad budget raised to €600." The short words are for a list,
/// without a full stop. Neither says when the action starts, because an answer can come later than
/// that. The owner is told the real time beside them.
#[derive(Clone, Copy, Debug)]
pub struct Decided<'a> {
    pub short: &'a str,
    pub text: &'a str,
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

impl Filter {
    const ALL: [Self; 3] = [Self::Money, Self::Start, Self::Access];

    const fn stored(self) -> &'static str {
        match self {
            Self::Money => "money",
            Self::Start => "start",
            Self::Access => "access",
        }
    }

    pub(crate) fn read(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.stored() == word)
    }
}

/// A [`Step`] that was read back.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PlanStep {
    pub text: String,
    pub who: String,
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
    after_yes: (String, String),
    after_no: (String, String),
    last_time: Option<String>,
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

fn at(micros: i128) -> Result<OffsetDateTime, Error> {
    OffsetDateTime::from_unix_timestamp_nanos(micros * 1_000).map_err(|_| Error::TooLate)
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
            after_yes: (
                new.after_yes.short.to_owned(),
                new.after_yes.text.to_owned(),
            ),
            after_no: (new.after_no.short.to_owned(), new.after_no.text.to_owned()),
            last_time: new.last_time.map(str::to_owned),
            if_no_answer: new.no_answer.text.to_owned(),
            no_answer_action,
            expires_at: match new.deadline {
                Deadline::At(at) => Some(micros(at)),
                Deadline::None => None,
            },
            starts_at: new.starts_at.map(micros),
            filter: new.filter.map(|filter| filter.stored().to_owned()),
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
        q.yes_short, q.yes_text, q.no_short, q.no_text, q.last_time,
        q.always_budget_id, q.always_up_to_cents, q.shown_hash, q.asked_at,
        q.answered_at, q.state as question_state";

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
            after_yes: (row.try_get("yes_short")?, row.try_get("yes_text")?),
            after_no: (row.try_get("no_short")?, row.try_get("no_text")?),
            last_time: row.try_get("last_time")?,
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
    let shown = Shown::new(Uuid::now_v7(), new, then.map(|then| then.id))?;
    insert(work, asked, then, &shown, now).await
}

/// Asks the same question a second time. It has as long for an answer as the first had, and the
/// time it named to start is over.
pub(crate) async fn again(
    work: &mut Work,
    asked: &Stored,
    before: Read,
    now: OffsetDateTime,
) -> Result<QuestionId, Error> {
    sqlx::query("update app.questions set replaced_at = $2 where id = $1")
        .bind(before.shown.id)
        .bind(now)
        .execute(work.connection())
        .await?;
    let then = match before.shown.no_answer_action {
        Some(then) => {
            sqlx::query("update app.actions set state = 'proposed' where id = $1")
                .bind(then)
                .execute(work.connection())
                .await?;
            Some(stored(work, then).await?)
        }
        None => None,
    };
    let mut shown = before.shown;
    shown.id = Uuid::now_v7();
    shown.starts_at = None;
    shown.expires_at = shown
        .expires_at
        .map(|at| micros(now) + at - micros(before.asked_at));
    insert(work, asked, then.as_ref(), &shown, now).await
}

async fn insert(
    work: &mut Work,
    asked: &Stored,
    then: Option<&Stored>,
    shown: &Shown,
    now: OffsetDateTime,
) -> Result<QuestionId, Error> {
    let id = shown.id;
    let expires_at = shown.expires_at.map(at).transpose()?;
    sqlx::query(
        "insert into app.questions (id, action_id, question, recommendation, why, cost_text,
                                    yes_label, no_label, if_no_answer, no_answer_action_id,
                                    no_deadline, expires_at, starts_at, filter, plan, always_text,
                                    always_scope, always_budget_id, always_up_to_cents, shown_hash,
                                    asked_at, yes_short, yes_text, no_short, no_text, last_time)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15::text::json, $16,
                 $17, $18, $19, $20, $21, $22, $23, $24, $25, $26)",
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
    .bind(expires_at.is_none())
    .bind(expires_at)
    .bind(shown.starts_at.map(at).transpose()?)
    .bind(&shown.filter)
    .bind(&shown.plan)
    .bind(shown.always.as_ref().map(|offer| &offer.text))
    .bind(shown.always.as_ref().map(|offer| &offer.scope))
    .bind(shown.always.as_ref().and_then(|offer| offer.budget))
    .bind(shown.always.as_ref().and_then(|offer| offer.up_to_cents))
    .bind(hash(&(asked, then, shown))?)
    .bind(now)
    .bind(&shown.after_yes.0)
    .bind(&shown.after_yes.1)
    .bind(&shown.after_no.0)
    .bind(&shown.after_no.1)
    .bind(&shown.last_time)
    .execute(work.connection())
    .await?;
    for (label, url, fetched_at) in &shown.proof {
        sqlx::query(
            "insert into app.question_proof (id, question_id, label, url, fetched_at)
             values ($1, $2, $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(label)
        .bind(url)
        .bind(at(*fetched_at)?)
        .execute(work.connection())
        .await?;
    }
    if let Some(at) = expires_at {
        jobs::add(work, DEADLINE, &format!("deadline {id}"), id, at).await?;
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
    events::tell(work, Event::QuestionCreated(id.into())).await?;
    Ok(id.into())
}

/// A question that was read back, with the hash of what is there now.
pub(crate) struct Read {
    shown: Shown,
    starts_at: Option<OffsetDateTime>,
    asked_at: OffsetDateTime,
    pub expires_at: Option<OffsetDateTime>,
    pub answered_at: Option<OffsetDateTime>,
    pub state: String,
    /// The hash of what the owner was shown when it was asked.
    pub asked_hash: Vec<u8>,
    /// The hash of what the rows say now.
    pub hash: Vec<u8>,
}

impl Read {
    pub const fn id(&self) -> Uuid {
        self.shown.id
    }

    pub const fn no_answer_action(&self) -> Option<Uuid> {
        self.shown.no_answer_action
    }
}

/// The action that a question is about.
pub(crate) async fn action_of(work: &mut Work, question: QuestionId) -> Result<Uuid, Error> {
    sqlx::query_scalar("select action_id from app.questions where id = $1")
        .bind(Uuid::from(question))
        .fetch_optional(work.connection())
        .await?
        .ok_or(Error::Unknown)
}

/// Reads the last question about an action, if there is one, and holds it until the work ends.
pub(crate) async fn about(work: &mut Work, asked: &Stored) -> Result<Option<Read>, Error> {
    let row = sqlx::query(sqlx::AssertSqlSafe(format!(
        "select {} from app.questions q where q.action_id = $1 and q.replaced_at is null
            for update",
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
        asked_at: row.try_get("asked_at")?,
        expires_at: row.try_get("expires_at")?,
        answered_at: row.try_get("answered_at")?,
        state: row.try_get("question_state")?,
        asked_hash: row.try_get("shown_hash")?,
        shown,
    }))
}

/// Stores the owner's answer. A yes approves exactly what was shown, and nothing else.
///
/// # Errors
///
/// The question is unknown, asked again since, answered or expired, it is no longer what was shown, or "Always do
/// this" was not offered. While the team is stopped only a no is taken, because a yes could not do
/// what it says. Then the caller must drop `work` without saving it.
pub async fn answer(
    work: &mut Work,
    question: QuestionId,
    member: MemberId,
    answer: Answer,
    now: OffsetDateTime,
) -> Result<Outcome, Error> {
    stop::hold_one(work).await?;
    let action = action_of(work, question).await?;
    // The action first and then its question, as everywhere here. In another order two could each
    // wait for the other.
    let asked = stored(work, action).await?;
    let read = about(work, &asked).await?.ok_or(Error::Unknown)?;
    if read.id() != Uuid::from(question) {
        // It was asked again since, and that one counts.
        return Err(Error::Unknown);
    }
    match read.state.as_str() {
        "open" => {}
        "expired" => return Err(Error::Expired),
        _ => return Err(Error::NotOpen),
    }
    // Its deadline does not count while its team stands still.
    let stopped = stop::is_stopped(work, asked.from.team).await?;
    if !stopped && read.expires_at.is_some_and(|at| at <= now) {
        return Err(Error::Expired);
    }
    if read.hash != read.asked_hash {
        return Err(Error::Changed);
    }
    if stopped && answer != Answer::No {
        return Err(Error::Stopped);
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
    events::tell(work, Event::QuestionAnswered(question)).await?;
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
        let rule = make_rule(work, &asked, question, offer, owner, now).await?;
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
/// was shown has changed since. It takes the place of one for the same thing, so that the last word of the
/// owner counts, also when it allows less.
async fn make_rule(
    work: &mut Work,
    asked: &Stored,
    question: QuestionId,
    offer: &Offer,
    owner: Actor,
    now: OffsetDateTime,
) -> Result<Uuid, Error> {
    // Two answers at once would not see the rule of each other.
    sqlx::query(
        "select pg_advisory_xact_lock(hashtextextended('rule ' || app.current_workspace(), 0))",
    )
    .execute(work.connection())
    .await?;
    let id = Uuid::now_v7();
    let replaced: Vec<Uuid> = sqlx::query_scalar(
        "update app.standing_rules set revoked_at = $7
          where revoked_at is null
            and case $1 when 'agent' then agent_id = $2 when 'business' then business_id = $3
                        else role = $4 end
            and case when $6::uuid is null then kind = $5 else budget_id = $6 end
          returning id",
    )
    .bind(&offer.scope)
    .bind(asked.from.agent)
    .bind(asked.from.business)
    .bind(&asked.from.role)
    .bind(&asked.facts.kind)
    .bind(offer.budget)
    .bind(now)
    .fetch_all(work.connection())
    .await?;
    for rule in replaced {
        let what = json!({ "rule": rule, "replaced_by": id });
        log::write(work, now, owner, "rule_ended", asked.id, &what).await?;
    }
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
