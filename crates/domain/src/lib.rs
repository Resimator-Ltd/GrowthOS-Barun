//! Pure types and rules, with no input or output.

use uuid::Uuid;

/// Whose data something is. There is one workspace now, and the id is everywhere for later (D7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorkspaceId(Uuid);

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
