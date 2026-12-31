// SPDX-License-Identifier: AGPL-3.0-or-later
//! Live events over SSE. A stream ends when what keeps it open does: the
//! staff session, or the device's pairing.

use crate::extract::Auth;
use axum::response::sse::{Event, KeepAlive, KeepAliveStream, Sse};
use futures_util::Stream;
use rosela_app::App;
use rosela_app::dto::DeviceSelf;
use rosela_app::events::Subscription;
use rosela_app::usecase::devices;
use std::convert::Infallible;
use std::future::Future;
use std::time::Duration;
use tokio::time::Instant;
use uuid::Uuid;

/// How often a stream checks that its session or device is still valid.
pub(crate) const CHECK_EVERY: Duration = Duration::from_secs(60);

pub(crate) enum Wait {
    Event(rosela_app::events::Event),
    /// The subscription's connection closed.
    Closed,
    /// It is time to check the session or device.
    Check,
}

/// The next event, or the check once `check_at` has passed. The check goes
/// first and its time does not move when an event arrives, so a stream that
/// is always busy is checked too.
pub(crate) async fn next_or_check(
    next: impl Future<Output = Option<rosela_app::events::Event>>,
    check_at: Instant,
) -> Wait {
    tokio::select! {
        biased;
        () = tokio::time::sleep_until(check_at) => Wait::Check,
        event = next => event.map_or(Wait::Closed, Wait::Event),
    }
}

/// What keeps a stream open: a staff session, or a device token with the
/// device as it was last read (its units decide which events it hears).
enum Holder {
    Session(Uuid),
    Device(String, Box<DeviceSelf>),
}

struct StreamState {
    app: App,
    holder: Holder,
    subscription: Subscription,
    check_at: Instant,
}

async fn still_valid(app: &App, holder: &Holder) -> bool {
    match holder {
        Holder::Session(id) => app.sessions.alive(*id).await.unwrap_or(true),
        Holder::Device(token, _) => devices::authenticate(app, token).await.is_ok(),
    }
}

/// What a device stream does with an event.
enum Pass {
    Send,
    Skip,
    /// This device was changed: read it again, then send the event.
    Reload,
}

fn pass_for_device(device: &DeviceSelf, event: &rosela_app::events::Event) -> Pass {
    let id = |key: &str| {
        event
            .data
            .get(key)
            .and_then(|v| v.as_str())
            .and_then(|v| Uuid::parse_str(v).ok())
    };
    if event.name == "device.changed" {
        return if id("device_id") == Some(device.id) {
            Pass::Reload
        } else {
            Pass::Skip
        };
    }
    match id("unit_id") {
        Some(unit) if !device.serves(unit) => Pass::Skip,
        _ => Pass::Send,
    }
}

fn event_stream(state: StreamState) -> impl Stream<Item = Result<Event, Infallible>> {
    futures_util::stream::unfold(Some(state), |st| async move {
        let mut st = st?;
        loop {
            match next_or_check(st.subscription.next(), st.check_at).await {
                Wait::Closed => return None,
                Wait::Check => {
                    if !still_valid(&st.app, &st.holder).await {
                        return Some((Ok(stream_ended()), None));
                    }
                    st.check_at = Instant::now() + CHECK_EVERY;
                }
                Wait::Event(event) => {
                    if let Holder::Device(token, device) = &mut st.holder {
                        match pass_for_device(device, &event) {
                            Pass::Send => {}
                            Pass::Skip => continue,
                            Pass::Reload => match devices::authenticate(&st.app, token).await {
                                Ok(fresh) => **device = fresh,
                                Err(_) => return Some((Ok(stream_ended()), None)),
                            },
                        }
                    }
                    let sse = Event::default()
                        .event(event.name)
                        .data(event.data.to_string());
                    return Some((Ok(sse), Some(st)));
                }
            }
        }
    })
}

fn stream_ended() -> Event {
    Event::default().event("stream.ended").data("{}")
}

/// Comments between events, so proxies do not close a quiet stream.
pub(crate) fn with_keep_alive<S>(stream: S) -> Sse<KeepAliveStream<S>>
where
    S: Stream<Item = Result<Event, Infallible>> + Send + 'static,
{
    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(25)))
}

/// Events for a signed-in member of staff.
pub(crate) fn staff_events(
    app: App,
    a: &Auth,
    subscription: Subscription,
) -> Sse<impl Stream<Item = Result<Event, Infallible>> + use<>> {
    with_keep_alive(event_stream(StreamState {
        app,
        holder: Holder::Session(a.session.id),
        subscription,
        check_at: Instant::now() + CHECK_EVERY,
    }))
}

/// Events for a paired device: only those of the units it serves.
pub(crate) fn device_events(
    app: App,
    token: String,
    device: DeviceSelf,
    subscription: Subscription,
) -> Sse<impl Stream<Item = Result<Event, Infallible>> + use<>> {
    with_keep_alive(event_stream(StreamState {
        app,
        holder: Holder::Device(token, Box::new(device)),
        subscription,
        check_at: Instant::now() + CHECK_EVERY,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosela_app::dto::{DeviceKind, DeviceMode, DeviceSelf};
    use rosela_app::events::Event as AppEvent;

    fn display(units: Vec<Uuid>) -> DeviceSelf {
        DeviceSelf {
            id: Uuid::now_v7(),
            name: "Layar kasir".into(),
            kind: DeviceKind::QueueDisplay,
            mode: DeviceMode::DisplayVoice,
            unit_ids: units,
            facility_id: Uuid::now_v7(),
            facility_name: "RS Contoh".into(),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_busy_stream_is_still_checked() {
        let check_at = Instant::now() + CHECK_EVERY;
        let event = || async { Some(AppEvent::device_changed(Uuid::now_v7())) };
        let mut events = 0;
        while let Wait::Event(_) = next_or_check(event(), check_at).await {
            events += 1;
            tokio::time::advance(Duration::from_secs(1)).await;
        }
        assert_eq!(events, CHECK_EVERY.as_secs());
    }

    #[test]
    fn a_display_hears_only_its_units_and_its_own_changes() {
        let (mine, other) = (Uuid::now_v7(), Uuid::now_v7());
        let d = display(vec![mine]);
        let called = |unit| AppEvent::queue_called(unit, "Poli", "P-001", "S. C.", "devices");
        assert!(matches!(pass_for_device(&d, &called(mine)), Pass::Send));
        assert!(matches!(pass_for_device(&d, &called(other)), Pass::Skip));
        assert!(matches!(
            pass_for_device(&d, &AppEvent::device_changed(d.id)),
            Pass::Reload
        ));
        assert!(matches!(
            pass_for_device(&d, &AppEvent::device_changed(Uuid::now_v7())),
            Pass::Skip
        ));
        // A display without units hears every unit.
        assert!(matches!(
            pass_for_device(&display(vec![]), &called(other)),
            Pass::Send
        ));
    }
}
