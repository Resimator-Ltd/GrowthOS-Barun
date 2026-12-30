//! Looks for the answer to a question of the owner.
//!
//! An agent that does not know says so, and how to find out. An answer with a number names where it is
//! from, or nobody sees it (R-16).

use std::collections::HashSet;

use growthos_domain::pages::Visit;
use growthos_domain::{AgentId, AnswerId, ModelId, QuestionId};
use growthos_gate as gate;
use growthos_store::jobs::{self, Job};
use serde::Deserialize;
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;
use time::{Duration, OffsetDateTime};

use super::mind::{self, MOST_READS, READING};
use super::{Of, Router};
use crate::asking::{self, Answer, Before, End, Line, Source};
use crate::limit::{self, Standing};
use crate::memory;
use crate::records::{self, Agent};
use crate::run::{Error, NoAnswer};
use crate::tasks::{self, Proof};
use crate::tools::{self, public_pages};

/// The kind of work of an agent that answers the owner. It has a model for it like for any other.
pub const ASKING: &str = "answers";
/// The role of the agent that knows who knows.
const CHIEF: &str = "Chief";
/// So often a worker may be gone, or the database, before the owner hears that it did not work.
const TRIES: i32 = 3;
const SOON: Duration = Duration::seconds(5);
/// How long until it is looked at again whether the question before this one is over.
const AFTER_THAT: Duration = Duration::seconds(1);
/// The longest that each part of an answer may be, in bytes. The owner reads all of it.
const LONGEST_TEXT: usize = 4_000;

const ANSWER: &str = "The owner asks you something: \"question\". \"before\" is what was said just before it, if \
anything was. It has no answer when that is not for you. \"task_written\" is the title of a task that was written of it. You are not told whether it started, so do not say so.

If you know the answer, give it in a few plain sentences: {\"answer\": \"...\", \"sources\": [1, 2]}. \"sources\" \
are the numbers of the rows in \"memory\", of the \"focus\" and of the proofs in \"read\" that say so. An answer with any number \
in it is thrown away when it names no source. A memory and the \"focus\" prove only a number that stands in their text.
If you do not know, never guess. Say so, and say how to find out, how long that takes and what it costs: \
{\"unknown\": \"what nobody knows, and why\", \"way\": \"how to find out\"}.";

const PASS: &str = "When one of your \"colleagues\" knows it better than you, pass it on: {\"pass_to\": the number of \
that colleague}. Choose the one whose role and business fit best.";

const ABOUT: &str = "\"about\" is what you asked the owner. The owner wants to know something before answering \
it. Nothing you say answers it, moves its deadline or changes what the owner decides about. Its \"proof\" and \
the whole of it have numbers that you can name as \"sources\", and only for a number that stands in \"about\".";

/// Where a number is from that the agent wrote into its own question.
const ITSELF: &str = "The question of";
/// Where a number is from that stands in what the owner wants to come first.
const FOCUS: &str = "The focus that you set";
const NOBODY: &str = "Nobody is there to ask.";
const NO_MODEL: &str = "No AI model is set for this work.";
const NOT_FOR_PERSONAL_DATA: &str =
    "This work holds personal data, and no AI model that may see it is set for it.";
const AT_LIMIT: &str = "The monthly limit for AI is reached. The question is in your inbox.";
const LIMIT_KEPT: &str = "The monthly limit for AI is reached, and it was not raised.";
const BUSY: &str = "The agent is busy with other work. Ask again in a few minutes.";
const NO_ANSWER: &str = "The AI models gave no answer. Ask again in a few minutes.";
const NOT_ON_THE_LIST: &str = "The agent wanted to use something that it is not allowed to use.";
const NO_END: &str = "The agent looked things up again and again and came to no result.";
const UNUSABLE: &str = "The agent gave an answer that cannot be used.";
const NO_SOURCE: &str =
    "The agent gave a number and could not say where it is from, so it is not shown.";
/// What the agent is told about an answer that was thrown away.
const NAMES_NONE: &str = "it has a number in it and names no source";
const NOT_IN_WORDS: &str = "it has a number in it that does not stand in the \"text\" of the memory, in the \"focus\" or in the \
\"about\" that it names. The proof in \"about\" was not read, so it proves no other number";
const BROKEN: &str = "Something went wrong on our side. Ask again in a few minutes.";

/// One of four: `answer` with or without `sources`, `unknown` with `way`, `use` with `with`, or `pass_to`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Said {
    answer: Option<String>,
    sources: Option<Vec<usize>>,
    unknown: Option<String>,
    way: Option<String>,
    r#use: Option<String>,
    with: Option<Value>,
    pass_to: Option<usize>,
}

/// What came of asking one agent.
enum Came {
    End(End),
    Pass(Agent),
}

/// Why there is no answer, in words for the owner. `Err` when the job has to come back.
fn why(no: NoAnswer, who: &Agent) -> Result<String, NoAnswer> {
    Ok(match no {
        NoAnswer::Silent | NoAnswer::TooSlow => NO_ANSWER,
        NoAnswer::AtLimit | NoAnswer::AtProviderLimit(_) => AT_LIMIT,
        NoAnswer::LimitKept => LIMIT_KEPT,
        NoAnswer::Busy => BUSY,
        NoAnswer::NoModel => NO_MODEL,
        NoAnswer::NotForPersonalData => NOT_FOR_PERSONAL_DATA,
        NoAnswer::NotOnTheList => NOT_ON_THE_LIST,
        NoAnswer::NoEnd => NO_END,
        NoAnswer::Unusable => UNUSABLE,
        NoAnswer::Gate(gate::Error::Stopped) => {
            return Ok(format!(
                "The team of {} is stopped, so nobody works on this.",
                who.name
            ));
        }
        NoAnswer::Gate(_) => return Err(no),
    }
    .to_owned())
}

/// A question that is looked at now.
#[derive(Clone, Copy)]
pub(super) struct Looking<'a> {
    pub(super) answer: &'a Answer,
    /// Everybody who looks for this answer shares the time from here on, so that all of it ends well
    /// before the worker loses the job.
    began: OffsetDateTime,
}

impl Router {
    /// Looks for the answer that an [`asking::ANSWER`] job is about, and saves it. The same job may come
    /// twice.
    ///
    /// # Errors
    ///
    /// The database refuses or cannot be reached. The job is delivered again.
    pub async fn deliver(&self, job: &Job) -> Result<(), Error> {
        let id = AnswerId::from(job.subject);
        let mut work = self.store.begin(self.workspace).await?;
        if !jobs::is_held(&mut work, job).await? {
            return Ok(());
        }
        let now = self.clock.now();
        // What was said before may still change, and what it saw counts for this one too.
        if asking::waits(&mut work, id).await? {
            jobs::go_on(&mut work, job, now + AFTER_THAT).await?;
            return Ok(work.commit().await?);
        }
        let Some(answer) = asking::begin(&mut work, id).await? else {
            jobs::finish(&mut work, job, now).await?;
            return Ok(work.commit().await?);
        };
        work.commit().await?;
        if job.attempts > TRIES {
            // Each worker that had it was gone. Another try costs money again.
            return self.save(job, id, None, &failed(BROKEN)).await;
        }
        let looking = Looking {
            answer: &answer,
            began: now,
        };
        let done = if answer.makes_task {
            self.write(job, looking).await
        } else {
            match self.look(looking).await {
                Ok((agent, end)) => self.save(job, id, agent, &end).await,
                Err(error) => Err(error.into()),
            }
        };
        let Err(error) = done else { return Ok(()) };
        if job.attempts >= TRIES {
            self.save(job, id, None, &failed(BROKEN)).await?;
            // The question is over, and the log still says what was wrong.
            return Err(error);
        }
        let mut work = self.store.begin(self.workspace).await?;
        if jobs::is_held(&mut work, job).await? {
            jobs::later(&mut work, job, self.clock.now() + SOON).await?;
            work.commit().await?;
        }
        Err(error)
    }

    /// Saves what came of it, unless another worker has the question by now.
    pub(super) async fn save(
        &self,
        job: &Job,
        id: AnswerId,
        agent: Option<AgentId>,
        end: &End,
    ) -> Result<(), Error> {
        let now = self.clock.now();
        let mut work = self.store.begin(self.workspace).await?;
        if jobs::is_held(&mut work, job).await? {
            asking::end(&mut work, id, agent, end, now).await?;
            jobs::finish(&mut work, job, now).await?;
            work.commit().await?;
        }
        Ok(())
    }

    /// Asks whoever was asked, or the Chief, who may pass it on once.
    async fn look(&self, looking: Looking<'_>) -> Result<(Option<AgentId>, End), NoAnswer> {
        let mut work = self.store.begin(self.workspace).await?;
        let agents = records::agents(&mut work).await?;
        let paused = records::paused(&mut work).await?;
        let stop = gate::last_stop(&mut work).await?;
        drop(work);
        let answer = looking.answer;
        let first = agents.iter().find(|agent| match answer.asked {
            Some(asked) => agent.id == asked,
            None => agent.role == CHIEF && agent.business.is_none(),
        });
        let Some(first) = first else {
            return Ok((None, failed(NOBODY)));
        };
        let others: Vec<_> = agents
            .iter()
            .filter(|agent| {
                answer.asked.is_none()
                    && agent.id != first.id
                    && !paused.contains(&agent.id)
                    && stop.as_ref().is_none_or(|stop| !stop.holds(agent.team))
            })
            .cloned()
            .collect();
        match self.one(looking, first, &others).await? {
            Came::End(end) => Ok((Some(first.id), end)),
            Came::Pass(to) => {
                let text = format!("{} knows this best, and looks it up now.", to.name);
                self.say(answer.id, first.id, text).await?;
                match self.one(looking, &to, &[]).await? {
                    Came::End(end) => Ok((Some(to.id), end)),
                    Came::Pass(_) => Ok((Some(to.id), failed(UNUSABLE))),
                }
            }
        }
    }

    async fn one(
        &self,
        looking: Looking<'_>,
        who: &Agent,
        others: &[Agent],
    ) -> Result<Came, NoAnswer> {
        match self.try_one(looking, who, others).await {
            Ok(came) => Ok(came),
            Err(no) => self.no_answer(who, no).await.map(Came::End),
        }
    }

    /// How it ends when an agent gave no answer.
    pub(super) async fn no_answer(&self, who: &Agent, no: NoAnswer) -> Result<End, NoAnswer> {
        if matches!(no, NoAnswer::AtLimit) {
            let mut work = self.store.begin(self.workspace).await?;
            let standing = limit::standing(&mut work, who.id, self.clock.now()).await?;
            if standing == Standing::Kept {
                return Ok(failed(LIMIT_KEPT));
            }
        }
        why(no, who).map(|why| End::Failed { why })
    }

    /// Why nobody looks any further, if that is so. The owner can pause at any time. A stop needs no look here,
    /// because the gate refuses every call and every read after it.
    pub(super) async fn halted(
        &self,
        looking: Looking<'_>,
        who: &Agent,
    ) -> Result<Option<String>, NoAnswer> {
        if let Some(why) = self.paused(who).await? {
            return Ok(Some(why));
        }
        let is_late = self.clock.now() - looking.began >= READING;
        Ok(is_late.then(|| NO_ANSWER.to_owned()))
    }

    /// Says so when the owner has paused this agent or its business.
    pub(super) async fn paused(
        &self,
        who: &Agent,
    ) -> Result<Option<String>, growthos_store::Error> {
        let mut work = self.store.begin(self.workspace).await?;
        if records::is_paused(&mut work, who.id, None).await? {
            let agent = records::agent(&mut work, who.id).await?;
            let itself = agent.is_none_or(|agent| agent.paused_at.is_some());
            let what = if itself { "" } else { "The business of " };
            return Ok(Some(format!(
                "{what}{} is paused, so nobody works on this.",
                who.name
            )));
        }
        Ok(None)
    }

    async fn try_one(
        &self,
        looking: Looking<'_>,
        who: &Agent,
        others: &[Agent],
    ) -> Result<Came, NoAnswer> {
        let answer = looking.answer;
        let mut work = self.store.begin(self.workspace).await?;
        let memories = memory::for_agent(&mut work, who.id).await?;
        let before = match asking::before(&mut work, answer).await? {
            Some(before) => {
                let by = match before.answer.agent {
                    Some(by) => records::agent(&mut work, by).await?,
                    None => None,
                };
                Some(as_told(&before, by.as_ref(), who, !others.is_empty()))
            }
            None => None,
        };
        let list = tools::of(&mut work, who.id).await?;
        // What was said before may have seen personal data, and so has this one now.
        work.commit().await?;
        let rows = mind::rows(&memories).enumerate().map(|(at, mut row)| {
            row["number"] = at.into();
            row
        });
        let mut memory = mind::as_much_memory(rows.collect());
        // What the agent can point at, counted from 1. Only what it is shown.
        let mut sources: Vec<Source> = Vec::new();
        // What it is shown word for word proves only the numbers that stand in it.
        let mut in_words = Vec::new();
        for row in &mut memory {
            let at = row["number"]
                .as_u64()
                .and_then(|at| usize::try_from(at).ok());
            if let Some(memory) = at.and_then(|at| memories.get(at)) {
                sources.push(Source {
                    label: memory.source_label.clone(),
                    url: memory.source_url.clone(),
                    at: memory.source_date,
                });
                in_words.push((sources.len()..=sources.len(), memory.text.clone()));
            }
            row["number"] = sources.len().into();
        }
        let of_memory = sources.len();
        let focus = self
            .focus(Of::Answer(answer.id), who.id)
            .await?
            .map(|focus| {
                sources.push(Source {
                    label: FOCUS.to_owned(),
                    url: None,
                    at: focus.set_at,
                });
                let number = sources.len();
                in_words.push((number..=number, focus.text.clone()));
                json!({ "number": number, "text": focus.text })
            });
        // From here on they are the question and its proof. The agent knows only the question itself.
        let first_about = sources.len() + 1;
        let about = match answer.about {
            Some(about) => {
                let (about, its_sources) = self.about(about, who, sources.len()).await?;
                sources.extend(its_sources);
                about
            }
            None => Value::Null,
        };
        in_words.push((first_about..=sources.len(), words_in(&about["words"])));
        let words_of = |one: usize| {
            let mut all = in_words.iter();
            all.find(|(places, _)| places.contains(&one))
                .map(|(_, words)| words.as_str())
        };
        let colleagues = others.iter().zip(1..).map(|(other, number)| {
            json!({ "number": number, "name": other.name, "role": other.role,
                    "business": other.business.is_some() })
        });
        let mut document = json!({
            "you": { "name": who.name, "role": who.role },
            "question": answer.question,
            "before": before,
            "about": about,
            "memory": memory,
            "colleagues": colleagues.collect::<Vec<_>>(),
        });
        if let Some(focus) = focus {
            document["focus"] = focus;
        }
        let mut what = if others.is_empty() {
            ANSWER.to_owned()
        } else {
            format!("{ANSWER}\n{PASS}")
        };
        if answer.about.is_some() {
            what = format!("{what}\n{ABOUT}");
        }
        if !list.is_empty() {
            what = mind::with_list(&what, &list);
        }
        let mut read = Vec::new();
        let mut visit = Visit::new(Vec::new());
        let mut seen = public_pages::Seen::new();
        let mut silent: Vec<ModelId> = Vec::new();
        let mut was_refused = false;
        loop {
            if let Some(why) = self.halted(looking, who).await? {
                return Ok(Came::End(End::Failed { why }));
            }
            document["read"] = read.clone().into();
            let said = self
                .prompt(Of::Answer(answer.id), who.id, &what, &document, &mut silent)
                .await?;
            match mind::read(&said.text)? {
                Said {
                    answer: Some(text),
                    sources: named,
                    unknown: None,
                    way: None,
                    r#use: None,
                    with: None,
                    pass_to: None,
                } => {
                    let numbers = named.unwrap_or_default();
                    if !said.saw_memory && numbers.iter().any(|one| (1..=of_memory).contains(one)) {
                        // It names what it was not shown.
                        return Err(NoAnswer::Unusable);
                    }
                    let known: Vec<_> = numbers.iter().filter_map(|one| words_of(*one)).collect();
                    let only_words = !numbers.is_empty() && known.len() == numbers.len();
                    let is_new = has_other_numbers(&text, &known.join("\n"));
                    // The question and the focus stand beside a number only when one of theirs is in the answer.
                    let has_part =
                        |words: &str| !has_a_number(&text) || shares_a_number(&text, words);
                    let numbers = numbers
                        .into_iter()
                        .filter(|one| *one <= of_memory || words_of(*one).is_none_or(has_part));
                    let named = named_ones(&sources, numbers.collect())?;
                    let has_no_source = if only_words {
                        is_new
                    } else {
                        named.is_empty() && has_a_number(&text)
                    };
                    if has_no_source {
                        if was_refused {
                            return Ok(Came::End(failed(NO_SOURCE)));
                        }
                        was_refused = true;
                        let why = if only_words { NOT_IN_WORDS } else { NAMES_NONE };
                        document["thrown_away"] = thrown_away(&text, why);
                        continue;
                    }
                    self.is_fit(&text).await?;
                    return Ok(Came::End(End::Answered {
                        text,
                        sources: named,
                    }));
                }
                Said {
                    answer: None,
                    sources: None,
                    unknown: Some(text),
                    way: Some(way),
                    r#use: None,
                    with: None,
                    pass_to: None,
                } => {
                    // A guess is a number without a source too. How to find out may have one.
                    if has_a_number(&text) {
                        if was_refused {
                            return Ok(Came::End(failed(NO_SOURCE)));
                        }
                        was_refused = true;
                        document["thrown_away"] = thrown_away(&text, NAMES_NONE);
                        continue;
                    }
                    self.is_fit(&text).await?;
                    self.is_fit(&way).await?;
                    return Ok(Came::End(End::Unknown { text, way }));
                }
                Said {
                    answer: None,
                    sources: None,
                    unknown: None,
                    way: None,
                    r#use: Some(tool),
                    with: Some(with),
                    pass_to: None,
                } => {
                    if read.len() >= MOST_READS {
                        return Err(NoAnswer::NoEnd);
                    }
                    if let Some(why) = self.halted(looking, who).await? {
                        return Ok(Came::End(End::Failed { why }));
                    }
                    let doing = list.iter().find(|one| one.name() == tool);
                    let doing = doing.ok_or(NoAnswer::NotOnTheList)?.doing();
                    self.say(answer.id, who.id, doing.to_owned()).await?;
                    let found = self
                        .read(
                            Of::Answer(answer.id),
                            who.id,
                            (&tool, &with),
                            (&mut visit, &mut seen),
                        )
                        .await?;
                    let first = sources.len() + 1;
                    let counted = found.proof.iter().zip(first..);
                    let counted: Vec<_> = counted
                        .map(|(one, number)| json!({ "number": number, "says": mind::proof_as_json(one) }))
                        .collect();
                    let now = self.clock.now();
                    sources.extend(found.proof.into_iter().map(|proof| from(proof, now)));
                    read.push(json!({
                        "tool": tool, "with": with, "result": found.what, "proof": counted,
                        "at": now.format(&Rfc3339).ok(),
                    }));
                }
                Said {
                    answer: None,
                    sources: None,
                    unknown: None,
                    way: None,
                    r#use: None,
                    with: None,
                    pass_to: Some(number),
                } => {
                    let to = number.checked_sub(1).and_then(|at| others.get(at));
                    return to.cloned().map(Came::Pass).ok_or(NoAnswer::Unusable);
                }
                _ => return Err(NoAnswer::Unusable),
            }
        }
    }

    async fn is_fit(&self, text: &str) -> Result<(), NoAnswer> {
        let mut work = self.store.begin(self.workspace).await?;
        let is_fit = text.len() <= LONGEST_TEXT && tasks::says_something(&mut work, text).await?;
        is_fit.then_some(()).ok_or(NoAnswer::Unusable)
    }

    /// What the agent asked the owner, for the agent, and where its numbers are from. They are counted on from
    /// `from`, and the last one is the question itself.
    async fn about(
        &self,
        id: QuestionId,
        who: &Agent,
        from: usize,
    ) -> Result<(Value, Vec<Source>), NoAnswer> {
        let mut work = self.store.begin(self.workspace).await?;
        let found = gate::question(&mut work, id, self.clock.now()).await?;
        drop(work);
        // Only whoever asked it is told what it says.
        let found = found.filter(|(shown, _)| shown.agent == who.id);
        let (shown, proof) = found.ok_or(NoAnswer::Gate(gate::Error::Unknown))?;
        let mut sources: Vec<Source> = proof
            .into_iter()
            .map(|proof| Source {
                label: proof.label,
                url: Some(proof.url),
                at: proof.fetched_at,
            })
            .collect();
        let rows: Vec<_> = sources
            .iter()
            .zip(from + 1..)
            .map(|(one, number)| json!({ "number": number, "from": one.label, "url": one.url }))
            .collect();
        sources.push(Source {
            label: format!("{ITSELF} {}", who.name),
            url: None,
            at: shown.asked_at,
        });
        let plan = shown.plan.iter().map(|step| &step.text);
        let about = json!({
            "number": from + sources.len(),
            "words": {
                "question": shown.question, "you_suggest": shown.recommendation, "why": shown.why,
                "cost": shown.cost, "with_no_answer": shown.if_no_answer,
                "if_yes": plan.collect::<Vec<_>>(), "last_time": shown.last_time,
            },
            "proof": rows,
        });
        Ok((about, sources))
    }

    async fn say(&self, id: AnswerId, agent: AgentId, text: String) -> Result<(), NoAnswer> {
        let line = Line {
            agent: agent.into(),
            text,
            at: self.clock.now(),
        };
        let mut work = self.store.begin(self.workspace).await?;
        asking::say(&mut work, id, &line).await?;
        Ok(work.commit().await?)
    }
}

pub(super) fn failed(why: &str) -> End {
    End::Failed {
        why: why.to_owned(),
    }
}

/// Nobody guesses which one was meant by a number that there is not.
fn named_ones(all: &[Source], mut named: Vec<usize>) -> Result<Vec<Source>, NoAnswer> {
    named.sort_unstable();
    named.dedup();
    let mut sources: Vec<Source> = Vec::new();
    for number in named {
        let one = number.checked_sub(1).and_then(|at| all.get(at));
        let one = one.ok_or(NoAnswer::Unusable)?;
        // Two numbers can stand in the same place.
        if !sources.contains(one) {
            sources.push(one.clone());
        }
    }
    Ok(sources)
}

fn from(proof: Proof, now: time::OffsetDateTime) -> Source {
    match proof {
        Proof::Number {
            label,
            source,
            fetched_at,
            ..
        } => Source {
            label: format!("{source}: {label}"),
            url: None,
            at: fetched_at,
        },
        Proof::Link { label, url } => Source {
            label,
            url: Some(url),
            at: now,
        },
        Proof::Picture { alt_text, url } => Source {
            label: alt_text,
            url: Some(url),
            at: now,
        },
    }
}

/// What was said before, as far as `who` may know it. What an auditor found is for the owner alone (R-10),
/// and nobody reads about another business. Whoever can pass the question on hears who answered.
fn as_told(
    Before { answer, task }: &Before,
    by: Option<&Agent>,
    who: &Agent,
    can_pass: bool,
) -> Value {
    let may_read = by.is_some_and(|by| {
        by.id == who.id || (by.business == who.business && (who.is_auditor() || !by.is_auditor()))
    });
    let mut told = json!({ "question": answer.question });
    if may_read {
        told["answer"] = answer.text.clone().into();
        told["how_to_find_out"] = answer.way.clone().into();
        told["task_written"] = task.clone().into();
    }
    if may_read || can_pass {
        told["answered_by"] = by.map(|by| by.name.clone()).into();
    }
    told
}

/// What the agent is told when it gets its second chance.
fn thrown_away(text: &str, why: &str) -> Value {
    json!({ "answer": text, "why": why })
}

/// Every text in a value, each on a line of its own.
pub(super) fn words_in(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(all) => all.iter().map(words_in).collect::<Vec<_>>().join("\n"),
        Value::Object(all) => all.values().map(words_in).collect::<Vec<_>>().join("\n"),
        Value::Null | Value::Bool(_) | Value::Number(_) => String::new(),
    }
}

/// "€1 600" is one number, as "€1,600" is.
fn joined(text: &str) -> String {
    let letters: Vec<_> = text.chars().collect();
    let digit = |at: usize| letters.get(at).is_some_and(char::is_ascii_digit);
    let mut joined = String::with_capacity(text.len());
    // How many digits stand right before this place.
    let mut before = 0;
    for (at, &one) in letters.iter().enumerate() {
        let is_group = digit(at + 1) && digit(at + 2) && digit(at + 3) && !digit(at + 4);
        if matches!(one, ' ' | '\u{a0}' | '\u{2009}' | '\u{202f}' | '\'' | '’')
            && (1..=3).contains(&before)
            && is_group
        {
            joined.push(',');
        } else {
            joined.push(one);
        }
        before = if one.is_ascii_digit() { before + 1 } else { 0 };
    }
    joined
}

/// Whether a number stands in both.
fn shares_a_number(text: &str, known: &str) -> bool {
    let known: HashSet<_> = numbers(known).collect();
    numbers(text).any(|one| known.contains(&one))
}

/// Whether a text has a number in it that `known` does not have.
pub(super) fn has_other_numbers(text: &str, known: &str) -> bool {
    let known: HashSet<_> = numbers(known).collect();
    numbers(text).any(|one| !known.contains(&one))
}

/// Whether a text says how many or how much, in digits or in words. "One" is left out, because it is
/// mostly no number.
fn has_a_number(text: &str) -> bool {
    numbers(text).next().is_some()
}

/// Each number, as it is written: "1,200" or "12.50". "Four" is 4, and "1,200.00" is 1,200.
fn numbers(text: &str) -> impl Iterator<Item = String> {
    let text = joined(text).to_lowercase();
    let is_part = |one: char| one.is_alphanumeric() || matches!(one, '.' | ',');
    let words: Vec<_> = text
        .split(|one| !is_part(one))
        .filter(|word| !word.is_empty())
        .collect();
    let numbers: Vec<_> = (0..words.len())
        .filter(|at| words.get(*at).is_some_and(|word| is_number(word)))
        .filter_map(|at| in_digits(&words, at))
        .collect();
    numbers.into_iter()
}

fn is_number(word: &str) -> bool {
    word.chars().any(char::is_numeric) || word.split(['.', ',']).any(is_number_word)
}

fn is_number_word(word: &str) -> bool {
    const WORDS: &str = "zero two three four five six seven eight nine ten eleven twelve thirteen fourteen \
        fifteen sixteen seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety \
        hundred hundreds thousand thousands million millions billion billions dozen dozens half twice \
        double triple none";
    WORDS.split_whitespace().any(|number| number == word)
}

/// One way to write the number at this place, so that two can be compared.
fn in_digits(words: &[&str], at: usize) -> Option<String> {
    const SMALL: [&str; 13] = [
        "zero", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve", "none",
    ];
    // A comma or a full stop after a word parts it from the next one.
    let ends = words.get(at)?.ends_with(['.', ',']);
    let is_between = |word: &&&str| matches!(**word, "and" | "a" | "an");
    let word = words.get(at)?.trim_matches(['.', ',']);
    // "Twenty-four", "four hundred" and "a hundred and four" are not 4. Such a word stays as it is.
    let mut before = words.get(..at)?.iter().rev().skip_while(is_between);
    let mut after = words.get(at + 1..)?.iter().skip_while(is_between);
    let has_more = before.next().is_some_and(|one| is_number_word(one))
        || !ends
            && after
                .next()
                .is_some_and(|one| is_number_word(one.trim_matches(['.', ','])));
    let small = SMALL.iter().position(|small| *small == word);
    if let Some(small) = small.filter(|_| !has_more) {
        let digits = if matches!(small, 0 | 12) {
            0
        } else {
            small + 1
        };
        return Some(digits.to_string());
    }
    let whole = word
        .strip_suffix(".00")
        .or_else(|| word.strip_suffix(",00"));
    let whole = whole.filter(|whole| whole.ends_with(|one: char| one.is_ascii_digit()));
    Some(whole.unwrap_or(word).to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r16_a_question_is_the_source_only_of_its_own_numbers() {
        let question =
            "Raise it from €450 to €1,600.50? Search ads brought 4 of the last six customers.";
        for text in ["It is €450, and not €1,600.50.", "4 of six.", "Yes."] {
            assert!(!has_other_numbers(text, question), "{text}");
        }
        for text in [
            "It is €45.",
            "€1,600",
            "€1,600.5",
            "Five of them.",
            "450%, or 3",
        ] {
            assert!(has_other_numbers(text, question), "{text}");
        }
    }

    #[test]
    fn r16_a_number_is_read_whole_on_any_line() {
        let question =
            json!({ "why": "Search ads:\n450 a month", "plan": ["Spend €1 600", "Wait"] });
        let known = words_in(&question);
        for text in [
            "It is 450.",
            "€1 600",
            "€1,600",
            "€1\u{a0}600",
            "€1\u{2009}600",
            "€1'600",
        ] {
            assert!(!has_other_numbers(text, &known), "{text}");
        }
        for text in ["€600", "€1", "1 60", "600 of them"] {
            assert!(has_other_numbers(text, &known), "{text}");
        }
        assert!(!has_other_numbers("In 2026", "In 2026 600 came"));
    }

    #[test]
    fn r16_a_number_is_the_same_in_digits_and_in_words() {
        for (one, other) in [
            ("4 customers", "Four customers"),
            ("In the city 4", "In the city four"),
            ("4 of twenty paid.", "Of twenty, four paid."),
            ("Four, 5 or six", "4, five or 6"),
            ("Four, six", "4, 6"),
            ("2 or 12", "Two or twelve"),
            ("€1,600", "€1 600.00"),
            ("€20", "20,00 €"),
            ("0 are open", "None is open"),
        ] {
            assert!(!has_other_numbers(one, other), "{one}");
            assert!(!has_other_numbers(other, one), "{other}");
        }
        for (one, other) in [
            ("4 of them", "Twenty-four of them"),
            ("20 of them", "Twenty-four of them"),
            ("4 came", "Four hundred came"),
            ("3 came", "Three thousand came"),
            ("2 came", "Two dozen came"),
            ("4 came", "A hundred and four came"),
            ("4 came", "Twenty - four came"),
            ("4 hours", "Four and a half hours"),
            ("4 hours", "It took four million."),
            ("€16", "€1,600.00"),
            ("1 of them", "Two of them"),
            ("10", "1.000"),
        ] {
            assert!(has_other_numbers(one, other), "{one}");
        }
    }

    #[test]
    fn r16_a_number_is_seen_in_digits_and_in_words() {
        for text in [
            "It cost €447.",
            "Four customers paid.",
            "Twenty-one of them",
            "½ of it",
            "٣ came",
            "Sales doubled in Q1",
            "None of them paid.",
        ] {
            assert!(has_a_number(text), "{text}");
        }
        for text in ["Often, and nobody knows why.", "The one from Martin.", ""] {
            assert!(!has_a_number(text), "{text}");
        }
    }
}
