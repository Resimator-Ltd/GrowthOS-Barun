//! Writes the task that an answer is turned into. The agent who answered writes it, for itself.

use growthos_gate as gate;
use growthos_store::jobs::{self, Job};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use super::asking::{ASKING, Looking, failed, has_other_numbers, words_in};
use super::{CHECKING, Of, Router, mind};
use crate::asking::{self, Answer, End};
use crate::records::{self, Agent};
use crate::run::{Error, NoAnswer};
use crate::tasks;
use crate::written::{self, Need, StartTask};

/// The longest that a title and each other part may be, in letters.
const TITLE: usize = 120;
const PART: usize = 600;
const STEPS: usize = 8;

const WRITE: &str = "The owner wants a task made of what you said. \"question\" is what the owner had asked, and \
\"answer\" and \"how_to_find_out\" are what you said. Write the task for yourself: {\"title\": \"...\", \"why\": \"...\", \"steps\": [\"...\"], \
\"kind\": \"...\", \"does\": [...]}.
\"title\" says in a few words what to do, and begins with a verb and has no full stop, such as \"Stop the social ads\". \"why\" is one or two plain \
sentences. \"steps\" are one to eight, in their order. \"kind\" is one of \"kinds\", the one that fits best.
\"does\" lists everything that any step does of these: \"money\" when it spends or moves money, or changes a budget, \
\"publish\" when anybody outside can see it, \"message\" when it writes to a real person, \"live_trade\" when it trades with real money. \
The owner is asked about these first. When you are not sure, list it. It is empty only when no step does any of these.
Use no number that does not stand in what was said.";

const NOBODY: &str = "Whoever gave this answer is not there any more.";
const NO_KIND: &str = "The agent has no kind of work that this task could be.";
const NO_CHECKER: &str = "Nobody checks the work of this agent, so it cannot get a task.";
const OTHER_NUMBERS: &str =
    "The agent wrote a number into the task that nobody had said, so the task was thrown away.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Said {
    title: String,
    why: String,
    steps: Vec<String>,
    kind: String,
    does: Vec<Need>,
}

/// What came of the writing.
enum Wrote {
    Task(StartTask),
    End(End),
}

impl Router {
    /// Writes the task, and starts it or asks the owner.
    pub(super) async fn write(&self, job: &Job, looking: Looking<'_>) -> Result<(), Error> {
        let answer = looking.answer;
        let mut work = self.store.begin(self.workspace).await?;
        let who = match answer.asked {
            Some(asked) => records::agent(&mut work, asked).await?,
            None => None,
        };
        // It also carries over that the answer saw personal data.
        let from = asking::before(&mut work, answer).await?;
        let from = from.map(|before| before.answer);
        work.commit().await?;
        let (Some(who), Some(from)) = (who, from) else {
            return self.save(job, answer.id, None, &failed(NOBODY)).await;
        };
        let wrote = match self.try_write(looking, &who, &from).await {
            Ok(wrote) => wrote,
            Err(no) => Wrote::End(self.no_answer(&who, no).await?),
        };
        let task = match wrote {
            Wrote::Task(task) => task,
            Wrote::End(end) => return self.save(job, answer.id, Some(who.id), &end).await,
        };
        // The owner can have paused the agent while it wrote.
        if let Some(why) = self.paused(&who).await? {
            return self.save(job, answer.id, Some(who.id), &failed(&why)).await;
        }
        let now = self.clock.now();
        let mut work = self.store.begin(self.workspace).await?;
        let end = match written::hand_over(&mut work, &who, &task, &from.sources, now).await {
            Ok(end) => end,
            Err(gate::Error::Stopped) => {
                drop(work);
                let stopped = NoAnswer::Gate(gate::Error::Stopped);
                let end = self.no_answer(&who, stopped).await?;
                return self.save(job, answer.id, Some(who.id), &end).await;
            }
            Err(error) => return Err(error.into()),
        };
        if jobs::is_held(&mut work, job).await? {
            asking::end(&mut work, answer.id, Some(who.id), &end, now).await?;
            jobs::finish(&mut work, job, now).await?;
            work.commit().await?;
        }
        Ok(())
    }

    async fn try_write(
        &self,
        looking: Looking<'_>,
        who: &Agent,
        from: &Answer,
    ) -> Result<Wrote, NoAnswer> {
        let answer = looking.answer;
        let end = |why: &str| Ok(Wrote::End(failed(why)));
        if who.checker.is_none() {
            return end(NO_CHECKER);
        }
        let mut work = self.store.begin(self.workspace).await?;
        let kinds = kinds(&mut work, who).await?;
        drop(work);
        if kinds.is_empty() {
            return end(NO_KIND);
        }
        let said = json!({
            "question": from.question, "answer": from.text, "how_to_find_out": from.way,
        });
        // What the owner puts first was said too.
        let focus = self.focus(Of::Answer(answer.id), who.id).await?;
        let focus = focus.map_or_else(String::new, |focus| focus.text);
        let known = format!("{}\n{focus}", words_in(&said));
        let mut document = json!({
            "you": { "name": who.name, "role": who.role }, "kinds": kinds,
            "question": from.question, "answer": from.text, "how_to_find_out": from.way,
        });
        let mut silent = Vec::new();
        let mut was_refused = false;
        loop {
            if let Some(why) = self.halted(looking, who).await? {
                return end(&why);
            }
            let said = self
                .prompt(Of::Answer(answer.id), who.id, WRITE, &document, &mut silent)
                .await?
                .text;
            let Said {
                title,
                why,
                steps,
                kind,
                does: mut needs,
            } = mind::read(&said)?;
            self.are_fit(&title, &why, &steps).await?;
            if !kinds.contains(&kind) {
                return Err(NoAnswer::Unusable);
            }
            let mut words = vec![title.as_str(), why.as_str()];
            words.extend(steps.iter().map(String::as_str));
            // A number that nobody said has no source (R-16).
            if words.iter().any(|text| has_other_numbers(text, &known)) {
                if was_refused {
                    return end(OTHER_NUMBERS);
                }
                was_refused = true;
                document["thrown_away"] = json!({
                    "task": { "title": title, "why": why, "steps": steps },
                    "why": "it has a number in it that does not stand in what was said",
                });
                continue;
            }
            needs.sort_unstable();
            needs.dedup();
            return Ok(Wrote::Task(StartTask {
                answer: answer.id.into(),
                agent: who.id.into(),
                business: who.business.map(Uuid::from),
                kind,
                title: title.trim().trim_end_matches('.').to_owned(),
                why: why.trim().to_owned(),
                steps,
                needs,
            }));
        }
    }

    /// Whether the owner can read it, and an agent can work with it.
    async fn are_fit(&self, title: &str, why: &str, steps: &[String]) -> Result<(), NoAnswer> {
        let mut fits = (1..=STEPS).contains(&steps.len()) && title.chars().count() <= TITLE;
        let mut work = self.store.begin(self.workspace).await?;
        let title = title.trim().trim_end_matches('.');
        for text in [title, why]
            .into_iter()
            .chain(steps.iter().map(String::as_str))
        {
            fits = fits
                && text.chars().count() <= PART
                && tasks::says_something(&mut work, text).await?;
        }
        fits.then_some(()).ok_or(NoAnswer::Unusable)
    }
}

/// The kinds of work that an agent has a model for, without answering and checking.
async fn kinds(
    work: &mut growthos_store::Work,
    who: &Agent,
) -> Result<Vec<String>, growthos_store::Error> {
    Ok(sqlx::query_scalar(
        "select task_kind from app.agent_models
          where agent_id = $1 and task_kind <> all ($2) and replaced_at is null order by task_kind",
    )
    .bind(Uuid::from(who.id))
    .bind([ASKING, CHECKING].as_slice())
    .fetch_all(work.connection())
    .await?)
}
