//! What the owner said "Always do this" to, and how the owner takes it back (R-05, F33).

use growthos_domain::gate::Scope;
use growthos_domain::{AgentId, MemberId, RuleId};
use growthos_store::Work;
use serde_json::json;
use sqlx::Row;
use sqlx::postgres::PgRow;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::log::{self, Actor};
use crate::{Error, stop};

/// A rule in the words that the owner said yes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: RuleId,
    pub text: String,
    pub scope: Scope,
    /// The agent whose question the owner answered.
    pub asked_by: AgentId,
    pub made_at: OffsetDateTime,
}

/// What became of taking a rule back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ending {
    /// It has ended just now.
    Ended(Rule),
    /// It had ended before, for example in another window.
    Before,
}

const RULES: &str = "select r.id, r.scope, r.agent_id, r.business_id, r.role, r.text, r.made_at,
                            a.agent_id as asked_by
                       from app.standing_rules r
                       join app.questions q on q.id = r.made_from_question_id
                       join app.actions a on a.id = q.action_id";

pub(crate) fn scope(row: &PgRow) -> Result<Scope, sqlx::Error> {
    Ok(match row.try_get("scope")? {
        "agent" => Scope::Agent(row.try_get::<Uuid, _>("agent_id")?.into()),
        "business" => Scope::Business(row.try_get::<Uuid, _>("business_id")?.into()),
        _ => Scope::Role(row.try_get("role")?),
    })
}

fn read(row: &PgRow) -> Result<Rule, sqlx::Error> {
    Ok(Rule {
        id: row.try_get::<Uuid, _>("id")?.into(),
        text: row.try_get("text")?,
        scope: scope(row)?,
        asked_by: row.try_get::<Uuid, _>("asked_by")?.into(),
        made_at: row.try_get("made_at")?,
    })
}

/// The rules that count, the newest first.
///
/// # Errors
///
/// The database cannot answer.
pub async fn rules_given(work: &mut Work) -> Result<Vec<Rule>, Error> {
    let sql = format!("{RULES} where r.revoked_at is null order by r.made_at desc, r.id desc");
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .fetch_all(work.connection())
        .await?;
    Ok(rows.iter().map(read).collect::<Result<_, _>>()?)
}

/// Takes a rule back. What it has let through and what has not started yet does not run: the agent has
/// to propose it again, and then the owner is asked, unless another rule covers it. What was done stays done.
///
/// # Errors
///
/// There is no such rule. Then nothing has changed.
pub async fn end_rule(
    work: &mut Work,
    rule: RuleId,
    member: MemberId,
    now: OffsetDateTime,
) -> Result<Ending, Error> {
    stop::hold_one(work).await?;
    // The action first and then the rule, as everywhere. An undo of the answer needs both too.
    let action: Uuid = sqlx::query_scalar(
        "select a.id from app.standing_rules r
           join app.questions q on q.id = r.made_from_question_id
           join app.actions a on a.id = q.action_id
          where r.id = $1 for no key update of a",
    )
    .bind(Uuid::from(rule))
    .fetch_optional(work.connection())
    .await?
    .ok_or(Error::Unknown)?;
    // Only one of two windows ends it.
    let ended = sqlx::query(
        "update app.standing_rules set revoked_at = $2 where id = $1 and revoked_at is null",
    )
    .bind(Uuid::from(rule))
    .bind(now)
    .execute(work.connection())
    .await?;
    let row = sqlx::query(sqlx::AssertSqlSafe(format!("{RULES} where r.id = $1")))
        .bind(Uuid::from(rule))
        .fetch_one(work.connection())
        .await?;
    if ended.rows_affected() == 0 {
        return Ok(Ending::Before);
    }
    let owner = Actor::Owner(member.into());
    let what = json!({ "rule": Uuid::from(rule) });
    log::write(work, now, owner, "rule_ended", action, &what).await?;
    Ok(Ending::Ended(read(&row)?))
}
