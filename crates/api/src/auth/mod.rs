//! Signing in: a link by email, then a session in a cookie (D10).

mod limit;
pub mod mail;
mod store;
mod token;

use std::sync::Arc;

use axum::Extension;
use axum::extract::{ConnectInfo, Request};
use axum::http::header::{COOKIE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use growthos_domain::Clock;
use growthos_store::{Error, Store};
use serde::Deserialize;
use time::Duration;
use tokio::sync::mpsc;
use utoipa::ToSchema;
use uuid::Uuid;

pub(crate) use self::limit::Limit;
use self::mail::Mailer;
use self::token::Token;
use crate::Shared;
use crate::body::Body;
use crate::connection::Caller;
use crate::problem::Problem;

const COOKIE_NAME: &str = "__Host-session";
const LINK_LIFE: Duration = Duration::minutes(15);
/// Counted from the last visit (F20).
const SESSION_LIFE: Duration = Duration::days(30);
/// A visit is written down at most this often, so that not every request changes the database.
const VISIT_STEP: Duration = Duration::hours(1);
/// How many links the owner gets within the life of one.
const LINKS_AT_ONCE: i64 = 5;

#[derive(Deserialize, ToSchema)]
pub(crate) struct LinkRequest {
    email: String,
}

/// Sends a sign-in link, if the address may sign in. The answer is the same for every address and
/// takes the same time, so it tells nobody which one is right (Q10).
#[utoipa::path(post, path = "/auth/link", request_body = LinkRequest, responses((status = 204)))]
pub(crate) async fn send_link(
    Extension(shared): Extension<Shared>,
    ConnectInfo(caller): ConnectInfo<Caller>,
    headers: HeaderMap,
    Body(request): Body<LinkRequest>,
) -> Result<StatusCode, Problem> {
    let email = request.email.trim();
    if !is_address(email) {
        return Err(Problem::not_an_email_address());
    }
    if !allows(&shared, caller, &headers) {
        return Err(Problem::too_many_tries());
    }
    // Whether anyone has this address is found out later, after the answer.
    if shared.links.try_send(email.to_owned()).is_err() {
        tracing::warn!("too many sign-in links are waiting, so one was not sent");
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Counts a try to sign in, and says whether the place it comes from has any left.
fn allows(shared: &Shared, Caller(caller): Caller, headers: &HeaderMap) -> bool {
    let visitor = shared.proxies.visitor(caller.ip(), headers);
    shared.limit.allows(visitor, shared.clock.now())
}

/// Whether a mail can be sent there. That it arrives shows when it does.
pub(crate) fn is_address(text: &str) -> bool {
    let host = text.rsplit_once('@').map_or("", |(_, host)| host);
    text.len() <= 254 && host.contains('.') && text.parse::<lettre::Address>().is_ok()
}

/// What sending a link needs.
#[derive(Clone)]
pub(crate) struct Sending {
    pub(crate) store: Store,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) mailer: Arc<dyn Mailer>,
    pub(crate) public_url: Arc<str>,
}

/// Sends the links that were asked for, one after the other, until nobody can ask any more.
pub(crate) async fn send_links(sending: Sending, mut asked: mpsc::Receiver<String>) {
    while let Some(email) = asked.recv().await {
        // A task of its own, so that one that fails badly does not end them all.
        if tokio::spawn(send_one(sending.clone(), email))
            .await
            .is_err()
        {
            tracing::error!("sending a sign-in link failed badly");
        }
    }
}

async fn send_one(sending: Sending, email: String) {
    let token = Token::new();
    let now = sending.clock.now();
    let member = match store::add_link(&sending.store, &email, &token, now).await {
        Ok(member) => member,
        Err(error) => {
            tracing::error!("a sign-in link could not be made: {error}");
            return;
        }
    };
    // Nobody has this address, or its owner has enough links already.
    let Some(address) = member else { return };
    let mail = mail::sign_in_link(address, &sending.public_url, token.reveal());
    if let Err(error) = sending.mailer.send(mail).await {
        tracing::error!("a sign-in link was not sent: {error}");
        // It does not count, so that the owner can ask again as soon as mail works.
        if let Err(error) = store::forget_link(&sending.store, &token).await {
            tracing::error!("a link that was not sent still counts: {error}");
        }
    }
}

#[derive(Deserialize, ToSchema)]
pub(crate) struct SessionRequest {
    /// The part of the link after the #.
    token: String,
}

/// Uses a sign-in link, and starts a session.
#[utoipa::path(post, path = "/auth/session", request_body = SessionRequest, responses((status = 204)))]
pub(crate) async fn start_session(
    Extension(shared): Extension<Shared>,
    ConnectInfo(caller): ConnectInfo<Caller>,
    headers: HeaderMap,
    Body(request): Body<SessionRequest>,
) -> Result<Response, Problem> {
    let now = shared.clock.now();
    if !allows(&shared, caller, &headers) {
        return Err(Problem::too_many_tries());
    }
    let browser = headers
        .get("user-agent")
        .and_then(|value| value.to_str().ok());
    let link = Token::given(&request.token).ok_or_else(Problem::link_no_longer_works)?;
    let session = Token::new();
    let before = session_token(&headers);
    if !store::use_link(
        &shared.store,
        &link,
        &session,
        before.as_ref(),
        browser,
        now,
    )
    .await?
    {
        return Err(Problem::link_no_longer_works());
    }
    Ok((StatusCode::NO_CONTENT, keep(&session)?).into_response())
}

/// Ends the session of this browser.
#[utoipa::path(delete, path = "/auth/session", responses((status = 204)))]
pub(crate) async fn end_session(
    Extension(shared): Extension<Shared>,
    Extension(owner): Extension<Owner>,
) -> Result<Response, Problem> {
    store::end_session(&shared.store, owner.session).await?;
    Ok((StatusCode::NO_CONTENT, cookie("", 0)?).into_response())
}

/// Who is asking. Only [`only_the_owner`] makes one, so a route that takes it has a signed in owner.
#[derive(Clone, Copy)]
pub(crate) struct Owner {
    pub(crate) member: Uuid,
    session: Uuid,
}

impl Owner {
    /// Whether the session still lasts. An answer that takes long asks this again.
    pub(crate) async fn is_signed_in(self, shared: &Shared) -> Result<bool, Error> {
        store::lasts(&shared.store, self.session, shared.clock.now()).await
    }
}

/// The guard of every route that is for the owner.
pub(crate) async fn only_the_owner(
    Extension(shared): Extension<Shared>,
    mut request: Request,
    next: Next,
) -> Result<Response, Problem> {
    let token = session_token(request.headers()).ok_or_else(Problem::not_signed_in)?;
    let now = shared.clock.now();
    let visit = store::visit(&shared.store, &token, now).await?;
    let visit = visit.ok_or_else(Problem::not_signed_in)?;
    request.extensions_mut().insert(visit.owner);
    let answer = next.run(request).await;
    // A route that sets the cookie itself, as signing out does, has the last word.
    if visit.extended && !answer.headers().contains_key(SET_COOKIE) {
        return Ok((keep(&token)?, answer).into_response());
    }
    Ok(answer)
}

fn session_token(headers: &HeaderMap) -> Option<Token> {
    let name = format!("{COOKIE_NAME}=");
    headers
        .get_all(COOKIE)
        .iter()
        // As bytes, because another site on the same domain may set a cookie that is not text.
        .flat_map(|value| value.as_bytes().split(|byte| *byte == b';'))
        .find_map(|pair| pair.trim_ascii().strip_prefix(name.as_bytes()))
        .and_then(|value| Token::given(std::str::from_utf8(value).ok()?))
}

fn keep(session: &Token) -> Result<[(axum::http::HeaderName, HeaderValue); 1], Problem> {
    cookie(session.reveal(), SESSION_LIFE.whole_seconds())
}

/// The name makes the browser refuse the cookie unless it is secure, for this host only and for the
/// whole of it.
fn cookie(
    value: &str,
    seconds: i64,
) -> Result<[(axum::http::HeaderName, HeaderValue); 1], Problem> {
    let text = format!(
        "{COOKIE_NAME}={value}; Path=/; Max-Age={seconds}; HttpOnly; Secure; SameSite=Strict"
    );
    let mut value = HeaderValue::try_from(text).map_err(|_| Problem::server_error())?;
    value.set_sensitive(true);
    Ok([(SET_COOKIE, value)])
}

pub(crate) use self::store::know_owner;
