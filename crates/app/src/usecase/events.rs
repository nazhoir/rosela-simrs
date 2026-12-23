// SPDX-License-Identifier: AGPL-3.0-or-later
//! The signed-in user's live event stream.

use crate::events::Subscription;
use crate::sessions::Session;
use crate::{App, AppResult};

/// Subscribes to the events of the session's user.
pub async fn subscribe(app: &App, session: &Session) -> AppResult<Subscription> {
    Ok(app.events.subscribe_user(session.user_id).await?)
}
