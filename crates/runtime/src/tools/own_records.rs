//! Growth OS's own records about one business.

use growthos_domain::{AgentId, BusinessId, Currency};
use growthos_gate::{self as gate, Became, Earlier, Progress, State as Asked};
use growthos_store::Work;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

use super::{Found, Refused};
use crate::records::{self, Agent};
use crate::still::Still;
use crate::tasks::{self, Proof, State};
use crate::{limit, router};

pub(super) const ABOUT: &str = "Reads what Growth OS itself knows about your business: the questions that \
its agents put to the owner, what the owner answered them, the tasks of the agents, and what their AI models cost.";

/// Where these numbers are from.
const SOURCE: &str = "Growth OS";
/// So many bytes of rows at most, the newest first.
const ROOM: usize = 30_000;

#[derive(Debug, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Arguments {
    /// What to read.
    about: About,
    /// How far back. What is still open is always there.
    since: Since,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum About {
    Questions,
    Answers,
    Tasks,
    AiCost,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Since {
    Day,
    Week,
    Month,
}

impl Since {
    const fn time(self) -> Duration {
        match self {
            Self::Day => Duration::hours(24),
            Self::Week => Duration::days(7),
            Self::Month => Duration::days(30),
        }
    }

    const fn words(self) -> &'static str {
        match self {
            Self::Day => "in the last 24 hours",
            Self::Week => "in the last 7 days",
            Self::Month => "in the last 30 days",
        }
    }
}

/// Everybody of the workspace, to name them, and to leave out what this agent may not see.
struct Staff {
    agents: Vec<Agent>,
    /// Whether the reader is an auditor itself.
    sees_auditors: bool,
}

impl Staff {
    fn name(&self, id: AgentId) -> Option<&str> {
        let agent = self.agents.iter().find(|agent| agent.id == id);
        agent.map(|agent| agent.name.as_str())
    }

    /// Auditors report to the owner alone, so nobody else reads what they found (R-10).
    fn may_see(&self, id: AgentId) -> bool {
        let agent = self.agents.iter().find(|agent| agent.id == id);
        self.sees_auditors || agent.is_some_and(|agent| !agent.is_auditor())
    }
}

pub(super) async fn read(
    work: &mut Work,
    who: &Agent,
    of_task: Option<BusinessId>,
    arguments: &Arguments,
    now: OffsetDateTime,
) -> Result<Found, Refused> {
    // Whoever works for one business reads about no other one, whatever the task is about.
    let Some(business) = who.business.or(of_task) else {
        let what = json!({
            "nothing": "This work is not for one business, so there is nothing to read.",
            "source": SOURCE,
            "read_at": at(now),
        });
        return Ok(Found {
            what,
            proof: Vec::new(),
        });
    };
    let staff = Staff {
        agents: records::agents(work).await?,
        sees_auditors: who.is_auditor(),
    };
    let from = now - arguments.since.time();
    let when = arguments.since.words();
    let (counted, rows) = match arguments.about {
        About::Questions => questions(work, &staff, business, from, now, when).await?,
        About::Answers => answers(work, &staff, business, from, now, when).await?,
        About::Tasks => finished(work, &staff, business, from, when).await?,
        About::AiCost => {
            cost(
                work,
                &staff,
                business,
                (from, now),
                who.monthly_limit.currency,
                when,
            )
            .await?
        }
    };
    let of = rows.len();
    let shown = super::as_many_as_fit(rows, ROOM);
    Ok(Found {
        what: json!({
            "source": SOURCE,
            "read_at": at(now),
            "shown": shown.len(),
            "of": of,
            "rows": shown,
        }),
        proof: counted
            .into_iter()
            .map(|(label, value)| Proof::Number {
                value,
                label,
                source: SOURCE.to_owned(),
                fetched_at: now,
            })
            .collect(),
    })
}

/// What was counted, and the rows, the newest first.
type Table = (Vec<(String, String)>, Vec<Value>);

fn at(time: OffsetDateTime) -> Option<String> {
    time.format(&Rfc3339).ok()
}

const fn how(state: &Asked) -> &'static str {
    match state {
        Asked::Open => "open",
        Asked::Expired(_) => "nobody answered in time",
        Asked::Answered(_) => "answered",
    }
}

const fn became(yes: bool, became: Became) -> &'static str {
    match became {
        Became::Counts(Progress::Done) => "it was done",
        Became::Counts(_) if yes => "it is not done yet",
        Became::Counts(_) => "it is not done",
        Became::NotDone | Became::GivenUp => "it was not done",
        Became::Unsure => "nobody knows whether it was done",
        Became::Stopped => "everything was stopped before it began",
        Became::Earlier(Earlier::BeingTakenBack) => "an earlier yes is not taken back yet",
        Became::Earlier(Earlier::Unsure) => "nobody knows whether an earlier yes was taken back",
        Became::Earlier(Earlier::StillThere) => "an earlier yes could not be taken back",
    }
}

async fn questions(
    work: &mut Work,
    staff: &Staff,
    business: BusinessId,
    from: OffsetDateTime,
    now: OffsetDateTime,
    when: &str,
) -> Result<Table, Refused> {
    let mut all = gate::of_business(work, business, from, now).await?;
    all.retain(|one| staff.may_see(one.agent));
    let open = all.iter().filter(|one| one.state == Asked::Open).count();
    let asked = all.iter().filter(|one| one.asked_at >= from).count();
    let rows = all
        .iter()
        .rev()
        .filter(|one| one.state == Asked::Open || one.asked_at >= from);
    let rows = rows.map(|one| {
        json!({
            "question": one.question,
            "why": one.why,
            "asked_by": staff.name(one.agent),
            "asked_at": at(one.asked_at),
            "state": how(&one.state),
        })
    });
    Ok((
        vec![
            (
                format!("Questions from agents of this business {when}"),
                asked.to_string(),
            ),
            (
                "Open questions from agents of this business".to_owned(),
                open.to_string(),
            ),
        ],
        rows.collect(),
    ))
}

async fn answers(
    work: &mut Work,
    staff: &Staff,
    business: BusinessId,
    from: OffsetDateTime,
    now: OffsetDateTime,
    when: &str,
) -> Result<Table, Refused> {
    let mut rows: Vec<_> = gate::of_business(work, business, from, now)
        .await?
        .into_iter()
        .filter(|one| staff.may_see(one.agent))
        .filter_map(|one| match one.state {
            Asked::Answered(answer) if answer.at >= from => Some((answer, one.question, one.agent)),
            _ => None,
        })
        .collect();
    rows.sort_by_key(|(answer, ..)| std::cmp::Reverse(answer.at));
    let count = rows.len().to_string();
    let rows = rows.into_iter().map(|(answer, question, agent)| {
        json!({
            "question": question,
            "asked_by": staff.name(agent),
            "answer": if answer.yes { "yes" } else { "no" },
            "answered_at": at(answer.at),
            "became": became(answer.yes, answer.became),
        })
    });
    Ok((
        vec![(format!("Answers to agents of this business {when}"), count)],
        rows.collect(),
    ))
}

async fn finished(
    work: &mut Work,
    staff: &Staff,
    business: BusinessId,
    from: OffsetDateTime,
    when: &str,
) -> Result<Table, Refused> {
    let mut all = tasks::of_business(work, business, from).await?;
    let still = Still::read(work).await?;
    all.retain(|one| staff.may_see(one.agent));
    let count = |state: fn(State) -> bool| {
        all.iter()
            .filter(|one| state(one.state))
            .count()
            .to_string()
    };
    let counted = vec![
        (
            format!("Tasks done {when}"),
            count(|state| state == State::Done),
        ),
        (
            format!("Tasks that failed {when}"),
            count(|state| state == State::Failed),
        ),
        (
            "Tasks that are not finished".to_owned(),
            count(|state| !matches!(state, State::Done | State::Failed)),
        ),
    ];
    let rows = all.iter().map(|one| {
        json!({
            "task": one.title,
            "agent": staff.name(one.agent),
            "state": match one.state {
                State::Running | State::Waiting if still.task(&one.upcoming) => "stopped or paused",
                State::Running => "running",
                State::Waiting => "waiting",
                State::Done => "done",
                State::Failed => "failed",
                State::SentBack => "sent back",
            },
            // An auditor who checked the work may have written it (R-10).
            "what_was_wrong": one.remark.as_deref().filter(|_| staff.may_see(one.checker)),
            "started_at": at(one.started_at),
            "finished_at": one.finished_at.and_then(at),
        })
    });
    Ok((counted, rows.collect()))
}

/// What the models cost. How much an auditor used is no finding, and a sum without it would be wrong.
async fn cost(
    work: &mut Work,
    staff: &Staff,
    business: BusinessId,
    (from, now): (OffsetDateTime, OffsetDateTime),
    of_reader: Currency,
    when: &str,
) -> Result<Table, Refused> {
    let all = router::cost_of_business(work, business, from, now).await?;
    let mut sums: Vec<(Currency, i64)> = Vec::new();
    for one in &all {
        match sums
            .iter_mut()
            .find(|(currency, _)| *currency == one.currency)
        {
            Some((_, sum)) => *sum = sum.saturating_add(one.parts),
            None => sums.push((one.currency, one.parts)),
        }
    }
    if sums.is_empty() {
        sums.push((of_reader, 0));
    }
    let counted = sums.into_iter().map(|(currency, parts)| {
        (
            format!("Cost of AI {when}"),
            limit::words(limit::whole_cents(parts), currency),
        )
    });
    let rows = all.iter().map(|one| {
        json!({
            "agent": staff.name(one.agent),
            "cost": limit::words(limit::whole_cents(one.parts), one.currency),
            "calls": one.calls,
        })
    });
    Ok((counted.collect(), rows.collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_became_of_an_answer_is_said_as_it_is() {
        for (yes, what, said) in [
            (true, Became::Counts(Progress::Next), "it is not done yet"),
            (true, Became::Counts(Progress::Doing), "it is not done yet"),
            (true, Became::Counts(Progress::Done), "it was done"),
            (false, Became::Counts(Progress::Next), "it is not done"),
            (true, Became::NotDone, "it was not done"),
            (true, Became::GivenUp, "it was not done"),
            (true, Became::Unsure, "nobody knows whether it was done"),
            (
                true,
                Became::Stopped,
                "everything was stopped before it began",
            ),
            (
                false,
                Became::Earlier(Earlier::BeingTakenBack),
                "an earlier yes is not taken back yet",
            ),
            (
                false,
                Became::Earlier(Earlier::Unsure),
                "nobody knows whether an earlier yes was taken back",
            ),
            (
                false,
                Became::Earlier(Earlier::StillThere),
                "an earlier yes could not be taken back",
            ),
        ] {
            assert_eq!(became(yes, what), said);
        }
        assert_eq!(how(&Asked::Open), "open");
        let over = Asked::Expired(OffsetDateTime::UNIX_EPOCH);
        assert_eq!(how(&over), "nobody answered in time");
    }
}
