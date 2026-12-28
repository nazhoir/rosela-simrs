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
use std::time::Duration;
use uuid::Uuid;

/// How often a stream checks that its session or device is still valid.
pub(crate) const CHECK_EVERY: Duration = Duration::from_secs(60);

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
            tokio::select! {
                next = st.subscription.next() => {
                    let event = next?;
                    if let Holder::Device(token, device) = &mut st.holder {
                        match pass_for_device(device, &event) {
                            Pass::Send => {}
                            Pass::Skip => continue,
                            Pass::Reload => {
                                match devices::authenticate(&st.app, token).await {
                                    Ok(fresh) => **device = fresh,
                                    Err(_) => {
                                        let end = Event::default().event("stream.ended").data("{}");
                                        return Some((Ok(end), None));
                                    }
                                }
                            }
                        }
                    }
                    let sse = Event::default().event(event.name).data(event.data.to_string());
                    return Some((Ok(sse), Some(st)));
                }
                () = tokio::time::sleep(CHECK_EVERY) => {
                    if !still_valid(&st.app, &st.holder).await {
                        let end = Event::default().event("stream.ended").data("{}");
                        return Some((Ok(end), None));
                    }
                }
            }
        }
    })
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
