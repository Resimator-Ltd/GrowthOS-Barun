//! A task that an agent wrote because the owner said "Turn this into a task". One that moves money, publishes,
//! writes to a real person or trades becomes a question first (R-01).
//!
//! The yes is for starting it, and for nothing in it: whatever the task does later asks the gate again.

use growthos_domain::gate::{Act, MoneyAct};
use growthos_domain::{AgentId, AnswerId, Currency, Money, TaskId, WorkspaceId};
use growthos_gate::{
    self as gate, Action, Approved, Became, Deadline, Decided, Filter, NewQuestion, NoAnswer,
    Outcome, Progress, Proof, Proposer, State, Step,
};
use growthos_store::{Error, Store, Work};
use serde::{Deserialize, Serialize};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use crate::asking::{self, Answer, End, Source};
use crate::records::{self, Agent};
use crate::run;
use crate::tasks::{self, NewStep, NewTask};

/// How long the question waits for the owner.
const WAITS: Duration = Duration::days(7);

const ALREADY: &str = "This answer is a task already.";

/// What a task does that always waits for the owner. The first one that a task has is what the gate is asked
/// about, and the owner reads all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Need {
    Money,
    LiveTrade,
    Message,
    Publish,
}

impl Need {
    pub const ALL: [Self; 4] = [Self::Money, Self::LiveTrade, Self::Message, Self::Publish];

    pub(crate) const fn stored(self) -> &'static str {
        match self {
            Self::Money => "money",
            Self::LiveTrade => "live_trade",
            Self::Message => "message",
            Self::Publish => "publish",
        }
    }

    pub(crate) fn read(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|need| need.stored() == word)
    }

    /// As in "It needs your yes because it moves money."
    const fn words(self) -> &'static str {
        match self {
            Self::Money => "moves money",
            Self::LiveTrade => "trades with real money",
            Self::Message => "writes to real people",
            Self::Publish => "publishes something",
        }
    }
}

/// Starts the task that an agent wrote.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartTask {
    pub(crate) answer: Uuid,
    pub(crate) agent: Uuid,
    pub(crate) business: Option<Uuid>,
    pub(crate) kind: String,
    pub(crate) title: String,
    pub(crate) why: String,
    pub(crate) steps: Vec<String>,
    /// Each once, in their order.
    pub(crate) needs: Vec<Need>,
}

impl Action for StartTask {
    const KIND: &'static str = "task.start";
    /// The start waits until the yes can no longer be taken back.
    const REVERSIBLE: bool = false;

    fn act(&self) -> Act {
        match self.needs.first() {
            Some(Need::Money) => Act::Money(MoneyAct::Pay),
            Some(Need::LiveTrade) => Act::LiveTrade,
            Some(Need::Message) => Act::Message,
            Some(Need::Publish) => Act::Publish,
            None => Act::Ordinary(Self::KIND.to_owned()),
        }
    }

    /// Starting it is free. What the task pays later is asked about then.
    fn cost(&self) -> Money {
        Money {
            cents: 0,
            currency: Currency::EUR,
        }
    }
}

/// Starts the task as the owner approved it. Says whether it did: not when the answer became a task before, or
/// when its agent can no longer do it.
///
/// # Errors
///
/// The database refuses or cannot be reached.
pub async fn begin(
    store: &Store,
    workspace: WorkspaceId,
    approved: Approved<StartTask>,
    now: OffsetDateTime,
) -> Result<bool, Error> {
    let task = approved.into_action();
    let mut work = store.begin(workspace).await?;
    let agent = records::agent(&mut work, task.agent.into()).await?;
    let can = agent.is_some_and(|agent| agent.checker.is_some());
    if !can || is_a_task_already(&mut work, task.answer.into()).await? {
        return Ok(false);
    }
    start(&mut work, &task, now).await?;
    work.commit().await?;
    Ok(true)
}

/// Whether a task began that was made of the same answer as `written`. Until `work` ends, no other one begins.
/// The owner can leave a task, have another one written, and then take back that the first was left.
async fn is_a_task_already(work: &mut Work, written: AnswerId) -> Result<bool, Error> {
    let Some(from) = asking::hold_what_it_is_made_of(work, written).await? else {
        return Ok(false);
    };
    for task in asking::tasks_of(work, from).await? {
        if tasks::from_answer(work, task.id).await?.is_some() {
            return Ok(true);
        }
    }
    Ok(false)
}

async fn start(work: &mut Work, task: &StartTask, now: OffsetDateTime) -> Result<TaskId, Error> {
    let agent = AgentId::from(task.agent);
    let who = records::agent(work, agent).await?.map(|agent| agent.name);
    let who = who.unwrap_or_default();
    let steps: Vec<_> = task
        .steps
        .iter()
        .map(|text| NewStep { text, who: &who })
        .collect();
    let new = NewTask {
        agent,
        business: task.business.map(Into::into),
        kind: &task.kind,
        title: &task.title,
        why: &task.why,
        steps: &steps,
    };
    let answer = AnswerId::from(task.answer);
    let id = run::start_from(work, new, answer, now).await?;
    // What the answer saw can stand in the task (R-20).
    if asking::seen_personal_data(work, answer).await? {
        tasks::has_seen_personal_data(work, id).await?;
    }
    Ok(id)
}

/// Starts the task, or asks the owner first. Says how the writing ended.
///
/// # Errors
///
/// [`gate::Error::Stopped`] while the team stands still. Then nothing of `work` may be saved.
pub(crate) async fn hand_over(
    work: &mut Work,
    who: &Agent,
    task: &StartTask,
    sources: &[Source],
    now: OffsetDateTime,
) -> Result<End, gate::Error> {
    gate::may_begin(work, who.team).await?;
    if is_a_task_already(work, task.answer.into()).await? {
        return Ok(End::Failed {
            why: ALREADY.to_owned(),
        });
    }
    let mut end = End::Task {
        title: task.title.clone(),
        needs: task.needs.clone(),
        action: None,
    };
    if task.needs.is_empty() {
        start(work, task, now).await?;
        return Ok(end);
    }
    let asked = ask(work, who, task, sources, now).await?;
    if let End::Task { action, .. } = &mut end {
        *action = Some(asked);
    }
    Ok(end)
}

async fn ask(
    work: &mut Work,
    who: &Agent,
    task: &StartTask,
    sources: &[Source],
    now: OffsetDateTime,
) -> Result<growthos_domain::ActionId, gate::Error> {
    let (name, title) = (&who.name, small(&task.title));
    let does: Vec<_> = task.needs.iter().map(|need| need.words()).collect();
    let does = listed(&does);
    let plan: Vec<_> = task
        .steps
        .iter()
        .map(|text| Step { text, who: name })
        .collect();
    let proof: Vec<_> = sources
        .iter()
        .filter_map(|source| {
            Some(Proof {
                label: &source.label,
                url: source.url.as_deref()?,
                fetched_at: source.at,
            })
        })
        .collect();
    let question = NewQuestion {
        question: &format!("Start this task for {name}: {title}?"),
        recommendation: "Start it, because you turned an answer into this task.",
        why: &format!("{} It needs your yes because it {does}.", ended(&task.why)),
        cost: &format!(
            "Nothing to start it. The AI it uses counts toward the monthly limit of {name}, and anything else that \
             a step costs is asked about when it comes."
        ),
        yes: "Start the task",
        no: "Leave it",
        after_yes: Decided {
            short: &format!("Task for {name} approved"),
            text: &format!(
                "{name} begins when this can no longer be undone, and each step that matters still goes through you."
            ),
        },
        after_no: Decided {
            short: &format!("Task for {name} left"),
            text: "The task does not start.",
        },
        no_answer: NoAnswer {
            text: "the task does not start.",
            then: None,
        },
        deadline: Deadline::At(now + WAITS),
        starts_at: None,
        filter: task.needs.contains(&Need::Money).then_some(Filter::Money),
        plan: &plan,
        proof: &proof,
        last_time: None,
        always: None,
    };
    let from = Proposer {
        agent: who.id,
        team: who.team,
        role: who.role.clone(),
        business: who.business,
        permission: who.permission,
    };
    let key = format!("{}:{}", StartTask::KIND, task.answer);
    match gate::propose(work, &from, task, &key, Some(&question), now).await? {
        Outcome::Asked(action, _) => Ok(action),
        // It always waits for the owner, so a yes from anywhere else is a mistake.
        Outcome::Approved(_) => Err(gate::Error::NoQuestion),
        Outcome::Refused(_) => Err(gate::Error::Stopped),
    }
}

/// As in "moves money, publishes something and writes to real people".
fn listed(all: &[&str]) -> String {
    match all {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        _ => all.concat(),
    }
}

/// "Stop the ads" in the middle of a sentence. "Q1 report" stays as it is.
fn small(title: &str) -> String {
    let mut letters = title.chars();
    match (letters.next(), letters.clone().next()) {
        (Some(first), Some(second)) if second.is_lowercase() => {
            first.to_lowercase().chain(letters).collect()
        }
        _ => title.to_owned(),
    }
}

fn ended(sentence: &str) -> String {
    let sentence = sentence.trim();
    if sentence.ends_with(['.', '?', '!']) {
        sentence.to_owned()
    } else {
        format!("{sentence}.")
    }
}

/// Where a written task stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// The question that waits for the owner.
    Asked(growthos_domain::QuestionId),
    /// The owner said yes to this question, and it starts when that can no longer be undone.
    Agreed(growthos_domain::QuestionId),
    /// The owner said yes, and the emergency stop came first. The owner is asked again when the team starts.
    Stopped,
    Started(TaskId),
    /// The owner left it, or it did not start for another reason.
    Over,
}

/// Where the task stands that came of `answer`. Nothing when no task came of it.
///
/// # Errors
///
/// The database cannot answer.
pub async fn stands(
    work: &mut Work,
    answer: &Answer,
    now: OffsetDateTime,
) -> Result<Option<Stands>, gate::Error> {
    if !answer.makes_task || answer.state != asking::State::Answered {
        return Ok(None);
    }
    if let Some(task) = tasks::from_answer(work, answer.id).await? {
        return Ok(Some(Stands::Started(task)));
    }
    let Some(action) = answer.action else {
        return Ok(Some(Stands::Over));
    };
    let Some(asked) = gate::question_about(work, action, now).await? else {
        return Ok(Some(Stands::Over));
    };
    Ok(Some(match asked.state {
        State::Open => Stands::Asked(asked.id),
        State::Answered(answered) if answered.yes => match answered.became {
            Became::Counts(Progress::Next | Progress::Doing) => Stands::Agreed(asked.id),
            Became::Stopped => Stands::Stopped,
            Became::Counts(Progress::Done)
            | Became::NotDone
            | Became::GivenUp
            | Became::Unsure
            | Became::Earlier(_) => Stands::Over,
        },
        State::Expired(_) | State::Answered(_) => Stands::Over,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r01_what_a_task_does_decides_what_the_gate_is_asked() {
        let task = |needs: &[Need]| StartTask {
            answer: Uuid::nil(),
            agent: Uuid::nil(),
            business: None,
            kind: "ads".to_owned(),
            title: "Stop the ads".to_owned(),
            why: "They bring nobody.".to_owned(),
            steps: vec!["Stop them".to_owned()],
            needs: needs.to_vec(),
        };
        for (needs, act) in [
            (&[Need::Money, Need::Publish][..], Act::Money(MoneyAct::Pay)),
            (&[Need::LiveTrade], Act::LiveTrade),
            (&[Need::Message], Act::Message),
            (&[Need::Publish], Act::Publish),
            (&[], Act::Ordinary("task.start".to_owned())),
        ] {
            assert_eq!(task(needs).act(), act);
        }
        for need in Need::ALL {
            assert_eq!(Need::read(need.stored()), Some(need));
        }
    }

    #[test]
    fn a_title_reads_well_in_a_sentence() {
        assert_eq!(small("Stop the ads"), "stop the ads");
        assert_eq!(small("SEO check"), "SEO check");
        assert_eq!(small("Q1 report"), "Q1 report");
        assert_eq!(listed(&["a"]), "a");
        assert_eq!(listed(&["a", "b"]), "a and b");
        assert_eq!(listed(&["a", "b", "c"]), "a, b and c");
        assert_eq!(ended("They bring nobody"), "They bring nobody.");
        assert_eq!(ended("Why not? "), "Why not?");
    }
}
