//! Pure types and rules, with no input or output.

use time::OffsetDateTime;
use uuid::Uuid;

pub mod gate;
pub mod models;
mod money;
pub mod pages;

pub use money::{Currency, Money};

/// Whose data something is. There is one workspace now, and the id is everywhere for later (D7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorkspaceId(Uuid);

impl WorkspaceId {
    /// The one workspace there is now. Its id is fixed, so that signing in needs no search across
    /// workspaces, which the guard of D13 would not allow.
    pub const FIRST: Self = Self(Uuid::from_u128(0x0194_0000_0000_7000_8000_0000_0000_0001));
}

/// What time it is. Given to everything that asks, so that a test can move it.
pub trait Clock: Send + Sync {
    /// The time now, in UTC.
    fn now(&self) -> OffsetDateTime;
}

impl From<Uuid> for WorkspaceId {
    fn from(id: Uuid) -> Self {
        Self(id)
    }
}

impl From<WorkspaceId> for Uuid {
    fn from(id: WorkspaceId) -> Self {
        id.0
    }
}

/// Makes a type for the id of one kind of thing, so that one id cannot stand in for another.
macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub struct $name(Uuid);

        impl From<Uuid> for $name {
            fn from(id: Uuid) -> Self {
                Self(id)
            }
        }

        impl From<$name> for Uuid {
            fn from(id: $name) -> Self {
                id.0
            }
        }
    };
}

id!(
    /// One agent.
    AgentId
);
id!(
    /// One business.
    BusinessId
);
id!(
    /// One industry.
    IndustryId
);
id!(
    /// One team.
    TeamId
);
id!(
    /// One budget that the owner approved.
    BudgetId
);
id!(
    /// One member, such as the owner.
    MemberId
);
id!(
    /// One action that was proposed to the gate.
    ActionId
);
id!(
    /// One question to the owner.
    QuestionId
);
id!(
    /// One "Always do this" of the owner.
    RuleId
);
id!(
    /// One piece of work of an agent.
    TaskId
);
id!(
    /// One question of the owner to an agent, with its answer.
    AnswerId
);
id!(
    /// Something that agents remember.
    MemoryId
);
id!(
    /// What a business or a team wants to reach.
    GoalId
);
id!(
    /// What the owner wants a business to put first.
    FocusId
);
id!(
    /// Somebody who runs models.
    ProviderId
);
id!(
    /// A key or a token in the vault.
    SecretId
);
id!(
    /// Which model does one kind of work of an agent, as somebody chose it once.
    ChoiceId
);
id!(
    /// One model.
    ModelId
);
