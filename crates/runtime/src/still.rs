//! Who and what stands still, by the same rule by which the run loop begins nothing (R-09): an emergency stop,
//! a paused agent or a paused business. Whoever is at a step still finishes it.

use growthos_domain::{AgentId, BusinessId};
use growthos_gate as gate;
use growthos_store::Work;

use crate::records;

/// Who has to be free before somebody goes on with a task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Upcoming {
    pub agent: AgentId,
    /// Whoever checks the work, when that is what comes next.
    pub checker: Option<AgentId>,
    pub business: Option<BusinessId>,
    /// Somebody does or checks it at this moment.
    pub is_at_work: bool,
    /// It is done or failed, so nobody goes on with it anyway.
    pub is_over: bool,
}

/// Everybody who begins nothing at this moment, and every business for which nobody does.
#[derive(Clone, Debug)]
pub struct Still {
    agents: Vec<AgentId>,
    businesses: Vec<BusinessId>,
}

impl Still {
    /// # Errors
    ///
    /// Returns an error if the database cannot answer.
    pub async fn read(work: &mut Work) -> Result<Self, gate::Error> {
        let stop = gate::last_stop(work).await?;
        let paused = records::paused(work).await?;
        let agents = records::agents(work).await?.into_iter();
        let held = agents.filter(|agent| {
            paused.contains(&agent.id) || stop.as_ref().is_some_and(|stop| stop.holds(agent.team))
        });
        let businesses = records::businesses(work).await?.into_iter();
        Ok(Self {
            agents: held.map(|agent| agent.id).collect(),
            businesses: businesses
                .filter(|business| business.paused_at.is_some())
                .map(|business| business.id)
                .collect(),
        })
    }

    #[must_use]
    pub fn agent(&self, id: AgentId) -> bool {
        self.agents.contains(&id)
    }

    /// Whether nobody goes on with it. A check needs both, because its agent goes on when it is sent back.
    #[must_use]
    pub fn task(&self, next: &Upcoming) -> bool {
        let is_paused = next
            .business
            .is_some_and(|id| self.businesses.contains(&id));
        let is_held = self.agent(next.agent) || next.checker.is_some_and(|id| self.agent(id));
        !next.is_at_work && !next.is_over && (is_held || is_paused)
    }
}
