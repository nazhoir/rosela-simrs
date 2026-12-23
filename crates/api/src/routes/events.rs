// SPDX-License-Identifier: AGPL-3.0-or-later
//! `GET /events`: the signed-in user's live events as server-sent events.

use crate::error::ApiError;
use crate::extract::Auth;
use axum::extract::State;
use axum::response::sse::{Event, KeepAlive, Sse};
use futures_util::Stream;
use rosela_app::App;
use rosela_app::events::Subscription;
use rosela_app::usecase::events;
use std::convert::Infallible;
use std::time::Duration;
use uuid::Uuid;

/// How often the stream checks that its session is still valid (not ended,
/// not past its idle or absolute lifetime), so it stops with the session.
const SESSION_CHECK: Duration = Duration::from_secs(60);

struct StreamState {
    app: App,
    session_id: Uuid,
    /// The session's absolute end (unix seconds); the stream closes then.
    deadline: i64,
    subscription: Subscription,
    ended: bool,
}

/// Live events for the signed-in user
///
/// `notification` means a new security notice (reload the list);
/// `session.ended` lists sessions that were ended. When the stream's own
/// session ends, it sends that event and closes. Events published while
/// the client was disconnected are not repeated: reload state after a
/// reconnect.
#[utoipa::path(
    get,
    path = "/api/v1/events",
    tag = "events",
    responses(
        (status = 200, description = "Event stream", content_type = "text/event-stream"),
        (status = 401, description = "Not signed in", body = crate::error::ErrorBody),
    )
)]
pub async fn stream(
    State(app): State<App>,
    auth: Auth,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let subscription = events::subscribe(&app, &auth.session).await?;
    let deadline = app.sessions.hard_deadline(&auth.session);
    let state = StreamState {
        app,
        session_id: auth.session.id,
        deadline,
        subscription,
        ended: false,
    };
    let stream = futures_util::stream::unfold(state, |mut st| async move {
        if st.ended {
            return None;
        }
        loop {
            tokio::select! {
                next = st.subscription.next() => {
                    let event = next?;
                    if event.name == "session.ended" && ends(&event.data, st.session_id) {
                        st.ended = true;
                    }
                    return Some((Ok(to_sse(&event)), st));
                }
                () = tokio::time::sleep(until_check(st.deadline)) => {
                    let past_deadline = time::OffsetDateTime::now_utc().unix_timestamp() >= st.deadline;
                    if past_deadline || !st.app.sessions.alive(st.session_id).await.unwrap_or(true) {
                        st.ended = true;
                        let event = rosela_app::events::Event::sessions_ended(&[st.session_id]);
                        return Some((Ok(to_sse(&event)), st));
                    }
                }
            }
        }
    });
    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(25))))
}

/// The next check: in a minute, or at the session's absolute end if sooner.
fn until_check(deadline: i64) -> Duration {
    let left = deadline - time::OffsetDateTime::now_utc().unix_timestamp();
    SESSION_CHECK.min(Duration::from_secs(left.max(0) as u64))
}

fn ends(data: &serde_json::Value, session_id: Uuid) -> bool {
    let id = session_id.to_string();
    data.get("session_ids")
        .and_then(|v| v.as_array())
        .is_some_and(|ids| ids.iter().any(|v| v.as_str() == Some(id.as_str())))
}

fn to_sse(event: &rosela_app::events::Event) -> Event {
    Event::default()
        .event(event.name)
        .data(event.data.to_string())
}
