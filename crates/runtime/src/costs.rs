//! What the AI costs, for the page of costs and access.

use growthos_domain::{Currency, ModelId};
use growthos_store::{Error, Work};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::limit;

/// When each of these models last answered. One that never did is left out.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn last_answers(
    work: &mut Work,
    models: &[ModelId],
) -> Result<Vec<(ModelId, OffsetDateTime)>, Error> {
    let models: Vec<Uuid> = models.iter().map(|id| Uuid::from(*id)).collect();
    // One look into the index for each model, because the calls grow without end.
    let rows: Vec<(Uuid, OffsetDateTime)> = sqlx::query_as(
        "select m.id, last.at from unnest($1::uuid[]) as m (id)
           cross join lateral (select max(c.at) as at from app.model_calls c
                                where c.model_id = m.id and c.state = 'answered') last
          where last.at is not null",
    )
    .bind(models)
    .fetch_all(work.connection())
    .await?;
    Ok(rows.into_iter().map(|(id, at)| (id.into(), at)).collect())
}

/// The tasks that were finished in one month, and what the models cost for them, whenever that was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Finished {
    pub tasks: i64,
    /// In millionths of a cent. Two currencies stand by themselves, because nobody can add them.
    pub cost: Vec<(Currency, i64)>,
}

/// Those of this month in Helsinki, and those of the month before. Only a task that is done is finished
/// (R-15): one that failed or was sent back is not. Nobody knows yet what a call costs that is still going
/// on, so it is left out.
///
/// # Errors
///
/// Returns an error if the database cannot answer.
pub async fn finished_tasks(work: &mut Work, now: OffsetDateTime) -> Result<[Finished; 2], Error> {
    let rows: Vec<(bool, i64, Option<String>, Option<i64>)> = sqlx::query_as(
        "with month as (select date_trunc('month', $1 at time zone 'Europe/Helsinki') as begins),
              done as (
                select t.id, t.finished_at >= m.begins at time zone 'Europe/Helsinki' as this_month
                  from app.tasks t cross join month m
                 where t.state = 'done' and t.finished_at <= $1
                   and t.finished_at >= (m.begins - interval '1 month') at time zone 'Europe/Helsinki'),
              counted as (select this_month, count(*) as tasks from done group by this_month),
              cost as (
                -- Task by task, so that the index finds the calls.
                select d.this_month, c.currency, sum(c.millionths)::bigint as millionths
                  from done d
                 cross join lateral (
                        select c.currency::text as currency, sum(c.cost_millionths) as millionths
                          from app.model_calls c
                         where c.task_id = d.id and (c.state <> 'asked' or c.at <= $2)
                         group by 1) c
                 group by 1, 2)
         select this_month, n.tasks, c.currency, c.millionths
           from counted n left join cost c using (this_month) order by 1, 3",
    )
    .bind(now)
    .bind(now - limit::LONGEST_CALL)
    .fetch_all(work.connection())
    .await?;
    let mut months = [Finished::default(), Finished::default()];
    for (this_month, tasks, currency, millionths) in rows {
        let month = &mut months[usize::from(!this_month)];
        month.tasks = tasks;
        if let (Some(currency), Some(millionths)) = (currency, millionths) {
            let currency = Currency::parse(&currency)
                .ok_or_else(|| sqlx::Error::Decode("this is no currency".into()))?;
            month.cost.push((currency, millionths));
        }
    }
    Ok(months)
}
