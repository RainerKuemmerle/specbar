//! D-Bus traffic is served by the bar's own loop, on the same thread. Uses a peer-to-peer
//! connection over a socket pair, so no bus daemon is needed.
//!
//! This file holds a single test, so that the thread count is not disturbed by other tests.

use std::future::{Future, poll_fn};
use std::os::unix::net::UnixStream;
use std::pin::{Pin, pin};
use std::task::Poll;
use std::thread::{self, ThreadId};
use std::time::Duration;

use specbar::{Error, event_loop};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, QueueHandle};
use zbus::export::futures_core::Stream;
use zbus::object_server::SignalEmitter;
use zbus::{Guid, MessageStream, connection, interface};
use zruntime::SharedRuntime;

/// Stands in for the bar: it only asks for the registry.
struct Idle;

impl event_loop::App for Idle {
    fn start(&mut self, connection: &Connection, queue: &QueueHandle<Self>) {
        connection.display().get_registry(queue, ());
    }

    fn update(&mut self, _: &QueueHandle<Self>) -> Result<(), Error> {
        Ok(())
    }

    fn poll(&mut self, _: &mut std::task::Context<'_>) -> Poll<()> {
        Poll::Pending
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for Idle {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

struct Server;

#[interface(name = "org.specbar.Test")]
impl Server {
    /// Answers with whether it ran on `thread`, and emits a signal first.
    async fn ping(
        &self,
        thread: &str,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> zbus::fdo::Result<bool> {
        Self::pinged(&emitter).await?;
        Ok(thread == format!("{:?}", thread::current().id()))
    }

    #[zbus(signal)]
    async fn pinged(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

fn threads() -> usize {
    std::fs::read_dir("/proc/self/task").unwrap().count()
}

async fn exchange(test_thread: ThreadId) {
    let runtime = SharedRuntime::current().unwrap();
    let (server, client) = UnixStream::pair().unwrap();
    let server = connection::Builder::unix_stream(server)
        .server(Guid::generate())
        .p2p()
        .serve_at("/test", Server)
        .build();
    let server = runtime.spawn("server", server);
    let client = connection::Builder::unix_stream(client)
        .p2p()
        .build()
        .await
        .unwrap();
    let _server = server.await.unwrap().unwrap();

    let mut messages = MessageStream::from(&client);
    let reply = client
        .call_method(
            None::<()>,
            "/test",
            Some("org.specbar.Test"),
            "Ping",
            &format!("{test_thread:?}"),
        )
        .await
        .unwrap();
    assert!(
        reply.body().deserialize::<bool>().unwrap(),
        "handled off the main thread"
    );

    // The signal was sent before the reply, so it is the first message.
    let signal = poll_fn(|cx| Pin::new(&mut messages).poll_next(cx))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(signal.header().member().unwrap().as_str(), "Pinged");

    // A timer on the same loop.
    runtime.sleep(Duration::from_millis(10)).await;
}

#[test]
fn dbus_and_timers_run_on_the_bar_loop() {
    let before = threads();
    zruntime::block_on(async {
        let (compositor, ours) = UnixStream::pair().unwrap();
        let connection = Connection::from_socket(ours).unwrap();
        let mut idle = Idle;
        let mut bar = pin!(event_loop::run(&connection, &mut idle));

        {
            let mut exchange = pin!(exchange(thread::current().id()));
            poll_fn(|cx| {
                if let Poll::Ready(Err(error)) = bar.as_mut().poll(cx) {
                    panic!("the loop stopped: {error}");
                }
                exchange.as_mut().poll(cx)
            })
            .await;
        }
        assert_eq!(threads(), before, "a helper thread was started");

        // The loop was live all along: it notices the compositor going away.
        drop(compositor);
        assert!(matches!(bar.await, Err(Error::Lost(_))));
    });
}
