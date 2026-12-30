//! The one shape of every error the api answers with.

use axum::Json;
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use growthos_connect::providers::NotTaken;
use serde::Serialize;
use utoipa::ToSchema;

/// What went wrong, in a word the app can act on.
#[derive(Clone, Copy, Debug, Serialize, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ProblemType {
    /// The request came without a session.
    NotSignedIn,
    /// Nothing answers at this address, or not to this method.
    NotFound,
    /// The server failed. The cause is in its log, never in the answer.
    ServerError,
    /// The request does not have the shape that the document describes.
    UnreadableRequest,
    /// The text given as an email address is not one.
    NotAnEmailAddress,
    /// The sign-in link was used, is too old, or never existed.
    LinkNoLongerWorks,
    /// Too many tries to sign in from one place.
    TooManyTries,
    /// The question has an answer already.
    AlreadyAnswered,
    /// The time to answer the question is over.
    QuestionExpired,
    /// The question is no longer what was asked.
    QuestionChanged,
    /// Everything is stopped, so nothing can be approved.
    AgentsStopped,
    /// The question has no answer that could be undone.
    NotAnswered,
    /// The time to undo the answer is over.
    UndoOver,
    /// What was approved cannot be taken back, or not at this moment.
    CannotBeTakenBack,
    /// The task is no longer where it was when the owner looked at it.
    TaskChanged,
    MemoryChanged,
    /// Another choice of models counts since the owner looked at it.
    ModelsChanged,
    /// Another focus counts since the owner looked at it.
    FocusChanged,
    /// The model may not do this work (R-20).
    ModelRefused,
    /// The agent was started and paused again since the owner looked at it.
    PausedAgain,
    /// The provider says that the key is wrong.
    KeyRefused,
    /// The key is right, and there is no money in the account at the provider.
    KeyWithoutMoney,
    /// The key is right, and may not do this.
    KeyNotAllowed,
    KeyForManyWorkspaces,
    /// The provider did not answer, so nobody knows whether the key is right.
    ProviderSilent,
    /// The provider has a key already.
    ProviderConnected,
}

/// An error, in words for the owner (R-37). It never holds an internal id, a stack trace or a secret.
#[derive(Clone, Debug, Serialize, ToSchema)]
pub struct Problem {
    #[serde(skip)]
    status: StatusCode,
    r#type: ProblemType,
    /// What happened.
    title: &'static str,
    /// What to do about it.
    action: &'static str,
}

impl Problem {
    /// The request came without a session.
    #[must_use]
    pub fn not_signed_in() -> Self {
        Self {
            status: StatusCode::UNAUTHORIZED,
            r#type: ProblemType::NotSignedIn,
            title: "You are not signed in",
            action: "Sign in, then try again.",
        }
    }

    /// Nothing answers at this address.
    #[must_use]
    pub fn not_found() -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            r#type: ProblemType::NotFound,
            title: "There is nothing at this address",
            action: "Check the address, then try again.",
        }
    }

    /// The address is right, and does not take this method.
    #[must_use]
    pub fn wrong_method() -> Self {
        Self {
            status: StatusCode::METHOD_NOT_ALLOWED,
            ..Self::not_found()
        }
    }

    /// The request does not have the shape that the document describes.
    #[must_use]
    pub fn unreadable() -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            r#type: ProblemType::UnreadableRequest,
            title: "The server could not read this",
            action: "Load the page again, then try again.",
        }
    }

    /// The text given as an email address is not one (Q10).
    #[must_use]
    pub fn not_an_email_address() -> Self {
        Self {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            r#type: ProblemType::NotAnEmailAddress,
            title: "This is not an email address.",
            action: "Check the spelling.",
        }
    }

    /// The sign-in link was used, is too old, or never existed (F20).
    #[must_use]
    pub fn link_no_longer_works() -> Self {
        Self {
            status: StatusCode::GONE,
            r#type: ProblemType::LinkNoLongerWorks,
            title: "This link no longer works",
            action: "A link works for 15 minutes, once.",
        }
    }

    /// Too many tries to sign in from one place (F20).
    #[must_use]
    pub fn too_many_tries() -> Self {
        Self {
            status: StatusCode::TOO_MANY_REQUESTS,
            r#type: ProblemType::TooManyTries,
            title: "Too many tries.",
            action: "Wait a few minutes, then try again.",
        }
    }

    /// The question has an answer already.
    #[must_use]
    pub fn already_answered() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::AlreadyAnswered,
            title: "This question was already answered",
            action: "Load the page again to see the answer.",
        }
    }

    /// The deadline of the question has passed (R-07).
    #[must_use]
    pub fn question_expired() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::QuestionExpired,
            title: "The time for this question ran out",
            action: "Load the page again to see what happens now.",
        }
    }

    /// The question is no longer what the owner was shown (R-04).
    #[must_use]
    pub fn question_changed() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::QuestionChanged,
            title: "This question changed after it was asked",
            action: "It cannot be answered. The agent has to ask again.",
        }
    }

    /// A yes while everything is stopped (R-09).
    #[must_use]
    pub fn agents_stopped() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::AgentsStopped,
            title: "The agents are stopped",
            action: "Start the team again in Settings, then answer.",
        }
    }

    /// There is no answer to take back.
    #[must_use]
    pub fn not_answered() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::NotAnswered,
            title: "This question has no answer to undo",
            action: "Load the page again to see the question.",
        }
    }

    /// The 10 minutes are over (R-08).
    #[must_use]
    pub fn undo_over() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::UndoOver,
            title: "This can no longer be undone",
            action: "An answer can be undone for 10 minutes.",
        }
    }

    /// The seven days of a deleted memory are over.
    #[must_use]
    pub fn memory_gone() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::UndoOver,
            title: "This can no longer be undone",
            action: "A memory can come back for 7 days.",
        }
    }

    /// A start for an earlier pause ends no later one.
    #[must_use]
    pub fn paused_again() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::PausedAgain,
            title: "There is a newer pause",
            action: "Look at it again, then decide.",
        }
    }

    /// The agent went on, or the owner did this already, perhaps on another page.
    #[must_use]
    pub fn task_changed() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::TaskChanged,
            title: "This task has moved on",
            action: "Look at it again, then decide.",
        }
    }

    /// Another choice counts since the owner looked, perhaps from another page.
    #[must_use]
    pub fn models_changed() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::ModelsChanged,
            title: "This has changed meanwhile",
            action: "Look at it again, then decide.",
        }
    }

    /// The page does not offer it. It can have been taken off the list since (R-20).
    #[must_use]
    pub fn model_refused() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::ModelRefused,
            title: "This model may not do this work",
            action: "Choose another one.",
        }
    }

    /// In our words, because those of the provider can repeat the key (R-19).
    #[must_use]
    pub fn key_not_taken(why: NotTaken) -> Self {
        let (r#type, title, action) = match why {
            NotTaken::Refused => (
                ProblemType::KeyRefused,
                "The provider refused this key",
                "Check that it was copied whole, then paste it again.",
            ),
            NotTaken::NoMoney => (
                ProblemType::KeyWithoutMoney,
                "The key is right, but the account cannot pay",
                "Look at the credit and the limits of your account at the provider, then try again.",
            ),
            NotTaken::NotAllowed => (
                ProblemType::KeyNotAllowed,
                "The key is right, but may not use the models",
                "Allow it at the provider, or paste another key.",
            ),
            NotTaken::ForManyWorkspaces => (
                ProblemType::KeyForManyWorkspaces,
                "The key is for the whole organization",
                "Make a key for one workspace at the provider, then paste that one.",
            ),
            NotTaken::NoAnswer => (
                ProblemType::ProviderSilent,
                "The provider did not answer, so the key was not tried",
                "Try again in a few minutes.",
            ),
        };
        Self {
            status: StatusCode::UNPROCESSABLE_ENTITY,
            r#type,
            title,
            action,
        }
    }

    #[must_use]
    pub fn provider_connected() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::ProviderConnected,
            title: "This provider is connected already",
            action: "Look at it again.",
        }
    }

    #[must_use]
    pub fn focus_changed() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::FocusChanged,
            title: "Another focus counts now",
            action: "Look at it again, then decide.",
        }
    }

    #[must_use]
    pub fn focus_stays() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::UndoOver,
            title: "This can no longer be undone",
            action: "Set another focus instead.",
        }
    }

    #[must_use]
    pub fn choice_stays() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::UndoOver,
            title: "This can no longer be undone",
            action: "Choose the model again.",
        }
    }

    /// Two facts do not disagree any more, or one of them is gone.
    #[must_use]
    pub fn memory_changed() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::MemoryChanged,
            title: "This has changed meanwhile",
            action: "Look at it again, then decide.",
        }
    }

    /// What was approved runs at this moment.
    #[must_use]
    pub fn being_done() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::CannotBeTakenBack,
            title: "This is being done right now",
            action: "Wait a minute, then undo it. If you also said \"Always do this\", that has ended.",
        }
    }

    /// Nobody heard whether it was done.
    #[must_use]
    pub fn perhaps_done() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::CannotBeTakenBack,
            title: "Nobody knows if this was done",
            action: "Check it yourself. Growth OS cannot take it back. If you also said \"Always do this\", that has ended.",
        }
    }

    /// It is done, and there is no way back.
    #[must_use]
    pub fn done_for_good() -> Self {
        Self {
            status: StatusCode::CONFLICT,
            r#type: ProblemType::CannotBeTakenBack,
            title: "This is done and cannot be taken back",
            action: "If you also said \"Always do this\", that has ended.",
        }
    }

    /// The server failed.
    #[must_use]
    pub fn server_error() -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            r#type: ProblemType::ServerError,
            title: "The server could not do this",
            action: "Try again in a few minutes.",
        }
    }
}

impl IntoResponse for Problem {
    fn into_response(self) -> Response {
        let kind = HeaderValue::from_static("application/problem+json");
        (self.status, [(CONTENT_TYPE, kind)], Json(self)).into_response()
    }
}

/// A failure of the database. What it was goes to the log, and the answer only says that it failed.
impl From<growthos_store::Error> for Problem {
    fn from(error: growthos_store::Error) -> Self {
        tracing::error!("{error}");
        Self::server_error()
    }
}

impl From<sqlx::Error> for Problem {
    fn from(error: sqlx::Error) -> Self {
        growthos_store::Error::from(error).into()
    }
}

/// A refusal of the gate. One without words of its own goes to the log.
impl From<growthos_gate::Error> for Problem {
    fn from(error: growthos_gate::Error) -> Self {
        use growthos_gate::Error;

        match error {
            Error::Unknown => Self::not_found(),
            Error::NotOpen => Self::already_answered(),
            Error::Expired => Self::question_expired(),
            Error::Changed => Self::question_changed(),
            Error::Stopped => Self::agents_stopped(),
            Error::NotOffered => Self::unreadable(),
            Error::NotAnswered => Self::not_answered(),
            Error::UndoOver => Self::undo_over(),
            Error::Store(_)
            | Error::Payload
            | Error::KindDiffers
            | Error::MixedCurrencies
            | Error::KeyReused
            | Error::NoQuestion
            | Error::DefaultNeedsYes
            | Error::NeverARule
            | Error::NotApproved
            | Error::TooEarly
            | Error::TooLate
            | Error::StillThere => {
                tracing::error!("{error}");
                Self::server_error()
            }
        }
    }
}
