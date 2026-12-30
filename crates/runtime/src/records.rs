//! Industries, businesses, teams and agents. They hold data only: nothing here runs, and no
//! agent's permission is a yes. That is for the gate to decide.
//!
//! Everything works inside a [`Work`], so that it is saved together with what the caller does.

use growthos_domain::gate::Permission;
use growthos_domain::{AgentId, BusinessId, Currency, IndustryId, Money, TeamId};
use growthos_store::events::{self, Event};
use growthos_store::{Error, Work};
use sqlx::Row;
use sqlx::postgres::PgRow;
use time::OffsetDateTime;
use uuid::Uuid;

/// How far a business is. Every business goes through all of them in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Brief = 1,
    Validating,
    Designing,
    Building,
    Launching,
    Selling,
    Growing,
}

impl Stage {
    pub const ALL: [Self; 7] = [
        Self::Brief,
        Self::Validating,
        Self::Designing,
        Self::Building,
        Self::Launching,
        Self::Selling,
        Self::Growing,
    ];
}

/// How much of a business runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Running {
    None,
    Partly,
    Fully,
}

impl Running {
    pub const ALL: [Self; 3] = [Self::None, Self::Partly, Self::Fully];

    const fn stored(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Partly => "partly",
            Self::Fully => "fully",
        }
    }
}

/// How a business is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Good,
    Watch,
    Act,
}

impl Health {
    pub const ALL: [Self; 3] = [Self::Good, Self::Watch, Self::Act];

    const fn stored(self) -> &'static str {
        match self {
            Self::Good => "good",
            Self::Watch => "watch",
            Self::Act => "act",
        }
    }
}

const fn stored(permission: Permission) -> &'static str {
    match permission {
        Permission::Suggest => "suggest",
        Permission::Ask => "ask",
        Permission::ActAndReport => "report",
        Permission::Act => "act",
    }
}

/// A business to add.
#[derive(Clone, Copy, Debug)]
pub struct NewBusiness<'a> {
    pub industry: Option<IndustryId>,
    pub name: &'a str,
    pub stage: Stage,
    pub running: Running,
    /// Nothing until something measured it.
    pub health: Option<Health>,
}

/// A business as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Business {
    pub id: BusinessId,
    pub industry: Option<IndustryId>,
    pub industry_name: Option<String>,
    pub name: String,
    pub stage: Stage,
    pub running: Running,
    pub health: Option<Health>,
    /// Since when its agents begin nothing new. Nothing while it is not paused.
    pub paused_at: Option<OffsetDateTime>,
    /// What it does, in one line. Nothing until somebody wrote it.
    pub summary: Option<String>,
    /// The owner ended it.
    pub dropped: bool,
}

/// A team to add.
#[derive(Clone, Copy, Debug)]
pub struct NewTeam<'a> {
    /// Nothing for a shared team and for headquarters.
    pub business: Option<BusinessId>,
    pub name: &'a str,
    /// What it is about, in a few words.
    pub note: Option<&'a str>,
    /// Nothing until something measured it.
    pub health: Option<Health>,
    pub budget: Money,
}

/// A team as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Team {
    pub id: TeamId,
    pub business: Option<BusinessId>,
    pub name: String,
    pub note: Option<String>,
    pub health: Option<Health>,
}

/// An agent to add.
#[derive(Clone, Copy, Debug)]
pub struct NewAgent<'a> {
    pub team: TeamId,
    pub name: &'a str,
    pub role: &'a str,
    pub permission: Permission,
    /// Nothing for one that reports to the owner.
    pub reports_to: Option<AgentId>,
    /// Never the agent itself.
    pub checker: Option<AgentId>,
    pub monthly_limit: Money,
}

/// An agent as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Agent {
    pub id: AgentId,
    pub team: TeamId,
    /// The business of its team.
    pub business: Option<BusinessId>,
    pub name: String,
    pub role: String,
    /// Where the picture of its face is, when it has one.
    pub face: Option<String>,
    pub permission: Permission,
    /// Nothing for one that reports to the owner.
    pub reports_to: Option<AgentId>,
    /// Who checks its work.
    pub checker: Option<AgentId>,
    /// What it may spend on models in a month.
    pub monthly_limit: Money,
    /// Since when it works here.
    pub since: OffsetDateTime,
    /// Since when the owner lets it stand still.
    pub paused_at: Option<OffsetDateTime>,
}

impl Agent {
    /// Whether it is one of those who report to the owner and to no manager (R-10). The database knows
    /// them by the same names.
    #[must_use]
    pub fn is_auditor(&self) -> bool {
        let role = self.role.to_lowercase();
        let words: Vec<_> = role.split_whitespace().collect();
        matches!(words[..], ["guard" | "checker"] | ["security", "reviewer"])
    }
}

/// Adds an industry.
///
/// # Errors
///
/// Returns an error if the database refuses, for example because `name` is empty.
pub async fn add_industry(work: &mut Work, name: &str) -> Result<IndustryId, Error> {
    let id = Uuid::now_v7();
    sqlx::query("insert into app.industries (id, name) values ($1, $2)")
        .bind(id)
        .bind(name)
        .execute(work.connection())
        .await?;
    Ok(id.into())
}

/// Adds a business.
///
/// # Errors
///
/// Returns an error if the database refuses, for example because the industry is not known here.
pub async fn add_business(work: &mut Work, new: NewBusiness<'_>) -> Result<BusinessId, Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into app.businesses (id, industry_id, name, stage, running, health)
         values ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(new.industry.map(Uuid::from))
    .bind(new.name)
    .bind(new.stage as i16)
    .bind(new.running.stored())
    .bind(new.health.map(Health::stored))
    .execute(work.connection())
    .await?;
    Ok(id.into())
}

/// Sets the public sites that agents may read for a business, such as "example.com", instead of those before.
/// Only what the owner listed belongs here. No agent and no model may lead to this.
///
/// # Errors
///
/// One of them is no name of a site, the business is not known here, or the database cannot be reached.
pub async fn set_sites(
    work: &mut Work,
    business: BusinessId,
    sites: &[String],
) -> Result<(), Error> {
    sqlx::query(
        "update app.businesses set sites = $2, updated_at = now() where id = $1 returning id",
    )
    .bind(Uuid::from(business))
    .bind(sites)
    .fetch_one(work.connection())
    .await?;
    Ok(())
}

/// The public sites that agents may read for a business.
///
/// # Errors
///
/// The business is not known here, or the database cannot be reached.
pub async fn sites(work: &mut Work, business: BusinessId) -> Result<Vec<String>, Error> {
    let sites = sqlx::query_scalar("select sites from app.businesses where id = $1")
        .bind(Uuid::from(business))
        .fetch_one(work.connection())
        .await?;
    Ok(sites)
}

/// Adds a team.
///
/// # Errors
///
/// Returns an error if the database refuses, for example because the business is not known here.
pub async fn add_team(work: &mut Work, new: NewTeam<'_>) -> Result<TeamId, Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into app.teams (id, business_id, name, budget_cents, currency, note, health)
         values ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(new.business.map(Uuid::from))
    .bind(new.name)
    .bind(new.budget.cents)
    .bind(new.budget.currency.to_string())
    .bind(new.note)
    .bind(new.health.map(Health::stored))
    .execute(work.connection())
    .await?;
    Ok(id.into())
}

/// Adds an agent, who waits for work.
///
/// # Errors
///
/// Returns an error if the database refuses, for example because the team is not known here or the
/// agent would check itself.
pub async fn add_agent(
    work: &mut Work,
    new: NewAgent<'_>,
    now: OffsetDateTime,
) -> Result<AgentId, Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into app.agents (id, team_id, name, role, permission, reports_to, checker_id,
                                 monthly_limit_cents, currency, state, since)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'waiting', $10)",
    )
    .bind(id)
    .bind(Uuid::from(new.team))
    .bind(new.name)
    .bind(new.role)
    .bind(stored(new.permission))
    .bind(new.reports_to.map(Uuid::from))
    .bind(new.checker.map(Uuid::from))
    .bind(new.monthly_limit.cents)
    .bind(new.monthly_limit.currency.to_string())
    .bind(now)
    .execute(work.connection())
    .await?;
    Ok(id.into())
}

/// Finds an agent. Nothing if there is none with this id in this workspace.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn agent(work: &mut Work, id: AgentId) -> Result<Option<Agent>, Error> {
    let row = sqlx::query(
        "select a.id, a.team_id, t.business_id, a.name, a.role, a.face, a.permission,
                a.reports_to, a.checker_id, a.since, a.paused_at,
                a.monthly_limit_cents, a.currency
           from app.agents a join app.teams t on t.id = a.team_id
          where a.id = $1",
    )
    .bind(Uuid::from(id))
    .fetch_optional(work.connection())
    .await?;
    row.as_ref().map(read_agent).transpose()
}

/// All agents, the oldest first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn agents(work: &mut Work) -> Result<Vec<Agent>, Error> {
    let rows = sqlx::query(
        "select a.id, a.team_id, t.business_id, a.name, a.role, a.face, a.permission,
                a.reports_to, a.checker_id, a.since, a.paused_at,
                a.monthly_limit_cents, a.currency
           from app.agents a join app.teams t on t.id = a.team_id
          order by a.id",
    )
    .fetch_all(work.connection())
    .await?;
    rows.iter().map(read_agent).collect()
}

fn read_agent(row: &PgRow) -> Result<Agent, Error> {
    Ok(Agent {
        id: row.try_get::<Uuid, _>("id")?.into(),
        team: row.try_get::<Uuid, _>("team_id")?.into(),
        business: optional_id(row, "business_id")?,
        name: row.try_get("name")?,
        role: row.try_get("role")?,
        face: Some(row.try_get("face")?).filter(|face: &String| !face.is_empty()),
        permission: read(row, "permission", Permission::ALL, stored)?,
        reports_to: optional_id(row, "reports_to")?,
        checker: optional_id(row, "checker_id")?,
        monthly_limit: Money {
            cents: row.try_get("monthly_limit_cents")?,
            currency: Currency::parse(row.try_get("currency")?)
                .ok_or_else(|| unknown("currency"))?,
        },
        since: row.try_get("since")?,
        paused_at: row.try_get("paused_at")?,
    })
}

/// All businesses, the oldest first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn businesses(work: &mut Work) -> Result<Vec<Business>, Error> {
    let rows = sqlx::query(
        "select b.id, b.industry_id, i.name as industry_name, b.name, b.stage, b.running, b.health,
                nullif(b.summary, '') as summary, b.paused_at, b.dropped_at is not null as dropped
           from app.businesses b left join app.industries i on i.id = b.industry_id order by b.id",
    )
    .fetch_all(work.connection())
    .await?;
    rows.iter()
        .map(|row| {
            let stage: i16 = row.try_get("stage")?;
            Ok(Business {
                id: row.try_get::<Uuid, _>("id")?.into(),
                industry: optional_id(row, "industry_id")?,
                industry_name: row.try_get("industry_name")?,
                name: row.try_get("name")?,
                stage: Stage::ALL
                    .into_iter()
                    .find(|known| *known as i16 == stage)
                    .ok_or_else(|| unknown("stage"))?,
                running: read(row, "running", Running::ALL, Running::stored)?,
                health: health(row)?,
                summary: row.try_get("summary")?,
                paused_at: row.try_get("paused_at")?,
                dropped: row.try_get("dropped")?,
            })
        })
        .collect()
}

/// Whether there is no industry, business, team or agent at all.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn is_empty(work: &mut Work) -> Result<bool, Error> {
    // An agent always has a team.
    Ok(sqlx::query_scalar(
        "select not exists (select from app.industries)
            and not exists (select from app.businesses)
            and not exists (select from app.teams)",
    )
    .fetch_one(work.connection())
    .await?)
}

/// Lets nobody else add an industry, a business or a team until this work ends. Waits for work that
/// is adding one.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub(crate) async fn keep_others_out(work: &mut Work) -> Result<(), Error> {
    sqlx::query("lock table app.industries, app.businesses, app.teams in share row exclusive mode")
        .execute(work.connection())
        .await?;
    Ok(())
}

/// All teams, the oldest first.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn teams(work: &mut Work) -> Result<Vec<Team>, Error> {
    let rows = sqlx::query("select id, business_id, name, note, health from app.teams order by id")
        .fetch_all(work.connection())
        .await?;
    rows.iter()
        .map(|row| {
            Ok(Team {
                id: row.try_get::<Uuid, _>("id")?.into(),
                business: optional_id(row, "business_id")?,
                name: row.try_get("name")?,
                note: row.try_get("note")?,
                health: health(row)?,
            })
        })
        .collect()
}

fn health(row: &PgRow) -> Result<Option<Health>, Error> {
    let known: Option<&str> = row.try_get("health")?;
    known
        .map(|_| read(row, "health", Health::ALL, Health::stored))
        .transpose()
}

/// How much there is, for Overview.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    /// Without those that were dropped.
    pub businesses: i64,
    /// Those of a business that is still there, or of headquarters. One that waits for its next task is
    /// among them. One that is paused, or whose team stands still, is not.
    pub agents_working: i64,
    pub chief: Option<Chief>,
}

/// Which teams work.
#[derive(Clone, Copy, Debug)]
pub enum Working<'a> {
    Every,
    Only(&'a [TeamId]),
}

/// The agent that plans the owner's day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chief {
    pub name: String,
    pub role: String,
    /// Where its picture is, if it has one.
    pub face: Option<String>,
}

/// Counts what is there. `working` says which teams work: all of them, or only these, after an
/// emergency stop.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn facts(work: &mut Work, working: Working<'_>) -> Result<Facts, Error> {
    let teams: Option<Vec<Uuid>> = match working {
        Working::Every => None,
        Working::Only(teams) => Some(teams.iter().map(|id| Uuid::from(*id)).collect()),
    };
    let (businesses, agents_working) = sqlx::query_as(
        "select (select count(*) from app.businesses where dropped_at is null),
                (select count(*)
                   from app.agents a
                   join app.teams t on t.id = a.team_id
                   left join app.businesses b on b.id = t.business_id
                  where a.state <> 'paused' and b.dropped_at is null and b.paused_at is null
                    and ($1::uuid[] is null or a.team_id = any($1)))",
    )
    .bind(teams)
    .fetch_one(work.connection())
    .await?;
    // The Chief of headquarters, which belongs to no business. The first one, if there are more.
    let chief = sqlx::query_as(
        "select a.name, a.role, nullif(a.face, '')
           from app.agents a join app.teams t on t.id = a.team_id
          where a.role = 'Chief' and a.state <> 'paused' and t.business_id is null
          order by a.id limit 1",
    )
    .fetch_optional(work.connection())
    .await?
    .map(|(name, role, face)| Chief { name, role, face });
    Ok(Facts {
        businesses,
        agents_working,
        chief,
    })
}

pub(crate) fn optional_id<Id: From<Uuid>>(row: &PgRow, column: &str) -> Result<Option<Id>, Error> {
    Ok(row.try_get::<Option<Uuid>, _>(column)?.map(Id::from))
}

/// Reads a word that was stored for one of `all`.
pub(crate) fn read<T: Copy, const N: usize>(
    row: &PgRow,
    column: &'static str,
    all: [T; N],
    stored: fn(T) -> &'static str,
) -> Result<T, Error> {
    let word: &str = row.try_get(column)?;
    all.into_iter()
        .find(|known| stored(*known) == word)
        .ok_or_else(|| unknown(column))
}

/// The database holds something that this program does not know. Nothing is guessed from it.
pub(crate) fn unknown(column: &str) -> Error {
    sqlx::Error::Decode(format!("{column} holds an unknown word").into()).into()
}

/// Changes what an agent may do alone, and gives what it could do before. Nothing if there is no such
/// agent.
///
/// # Errors
///
/// Returns an error if the database refuses or cannot be reached.
pub async fn set_permission(
    work: &mut Work,
    id: AgentId,
    to: Permission,
) -> Result<Option<Permission>, Error> {
    let row = sqlx::query("select permission from app.agents where id = $1 for update")
        .bind(Uuid::from(id))
        .fetch_optional(work.connection())
        .await?;
    let Some(row) = row else { return Ok(None) };
    let from = read(&row, "permission", Permission::ALL, stored)?;
    if from != to {
        sqlx::query("update app.agents set permission = $2 where id = $1")
            .bind(Uuid::from(id))
            .bind(stored(to))
            .execute(work.connection())
            .await?;
        events::tell(work, Event::AgentState(id)).await?;
    }
    Ok(Some(from))
}

/// Lets an agent begin no more steps. Says whether that is new.
///
/// # Errors
///
/// Returns an error if the database refuses or cannot be reached.
pub async fn pause(work: &mut Work, id: AgentId, now: OffsetDateTime) -> Result<bool, Error> {
    let paused = sqlx::query(
        "update app.agents set state = 'paused', paused_at = $2
          where id = $1 and state <> 'paused'",
    )
    .bind(Uuid::from(id))
    .bind(now)
    .execute(work.connection())
    .await?;
    told(work, id, paused.rows_affected()).await
}

/// Ends the pause that began at `paused_at`, and no later one. Says whether that is new.
///
/// # Errors
///
/// Returns an error if the database refuses or cannot be reached.
pub async fn resume(
    work: &mut Work,
    id: AgentId,
    paused_at: OffsetDateTime,
) -> Result<bool, Error> {
    let resumed = sqlx::query(
        "update app.agents set state = 'waiting', paused_at = null
          where id = $1 and paused_at = $2",
    )
    .bind(Uuid::from(id))
    .bind(paused_at)
    .execute(work.connection())
    .await?;
    told(work, id, resumed.rows_affected()).await
}

/// Lets nobody begin another step for a business: not its own agents, and no shared team. Says whether that is
/// new. An agent that is paused by itself stays so when the business goes on.
///
/// # Errors
///
/// Returns an error if the database refuses or cannot be reached.
pub async fn pause_business(
    work: &mut Work,
    id: BusinessId,
    now: OffsetDateTime,
) -> Result<bool, Error> {
    let paused =
        sqlx::query("update app.businesses set paused_at = $2 where id = $1 and paused_at is null")
            .bind(Uuid::from(id))
            .bind(now)
            .execute(work.connection())
            .await?;
    told_all(work, id, paused.rows_affected()).await
}

/// Ends the pause that began at `paused_at`, and no later one. Says whether that is new.
///
/// # Errors
///
/// Returns an error if the database refuses or cannot be reached.
pub async fn resume_business(
    work: &mut Work,
    id: BusinessId,
    paused_at: OffsetDateTime,
) -> Result<bool, Error> {
    let resumed =
        sqlx::query("update app.businesses set paused_at = null where id = $1 and paused_at = $2")
            .bind(Uuid::from(id))
            .bind(paused_at)
            .execute(work.connection())
            .await?;
    told_all(work, id, resumed.rows_affected()).await
}

/// Each of its agents stands somewhere else now.
async fn told_all(work: &mut Work, id: BusinessId, changed: u64) -> Result<bool, Error> {
    if changed == 0 {
        return Ok(false);
    }
    let own = agents(work).await?.into_iter();
    for agent in own.filter(|agent| agent.business == Some(id)) {
        events::tell(work, Event::AgentState(agent.id)).await?;
    }
    Ok(true)
}

async fn told(work: &mut Work, id: AgentId, changed: u64) -> Result<bool, Error> {
    if changed > 0 {
        events::tell(work, Event::AgentState(id)).await?;
    }
    Ok(changed > 0)
}

/// Whether `manager` stands above another agent, directly or through others. Only then may it change,
/// pause or read about that one. Nobody but the owner stands above an auditor (R-10), and the database
/// keeps that.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn is_above(work: &mut Work, manager: AgentId, other: AgentId) -> Result<bool, Error> {
    // `union` also ends a circle of agents that report to each other.
    Ok(sqlx::query_scalar(
        "with recursive above as (
           select reports_to from app.agents where id = $2
           union
           select a.reports_to from app.agents a join above on a.id = above.reports_to
         )
         select exists (select from above where reports_to = $1) and $1 <> $2",
    )
    .bind(Uuid::from(manager))
    .bind(Uuid::from(other))
    .fetch_one(work.connection())
    .await?)
}

/// Everybody who stands still, because the agent or the business of its team is paused.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn paused(work: &mut Work) -> Result<Vec<AgentId>, Error> {
    let paused: Vec<Uuid> = sqlx::query_scalar(
        "select a.id from app.agents a
           join app.teams t on t.id = a.team_id
           left join app.businesses b on b.id = t.business_id
          where a.state = 'paused' or b.paused_at is not null",
    )
    .fetch_all(work.connection())
    .await?;
    Ok(paused.into_iter().map(AgentId::from).collect())
}

/// The businesses that are paused as a whole.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn paused_businesses(work: &mut Work) -> Result<Vec<BusinessId>, Error> {
    let paused: Vec<Uuid> =
        sqlx::query_scalar("select id from app.businesses where paused_at is not null")
            .fetch_all(work.connection())
            .await?;
    Ok(paused.into_iter().map(BusinessId::from).collect())
}

/// Whether an agent, the business of its team, or `business` is paused. It stays so until `work`
/// ends. An agent that is gone counts as paused.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn is_paused(
    work: &mut Work,
    agent: AgentId,
    business: Option<BusinessId>,
) -> Result<bool, Error> {
    let of: Option<(String, Option<Uuid>)> = sqlx::query_as(
        "select a.state, t.business_id from app.agents a join app.teams t on t.id = a.team_id
          where a.id = $1 for share of a",
    )
    .bind(Uuid::from(agent))
    .fetch_optional(work.connection())
    .await?;
    let Some((state, own)) = of else {
        return Ok(true);
    };
    if state == "paused" {
        return Ok(true);
    }
    let paused: Vec<bool> = sqlx::query_scalar(
        "select paused_at is not null from app.businesses where id = any($1) order by id for share",
    )
    .bind(
        [own, business.map(Uuid::from)]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>(),
    )
    .fetch_all(work.connection())
    .await?;
    Ok(paused.contains(&true))
}
