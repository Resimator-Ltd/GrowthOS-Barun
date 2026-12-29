//! A listener knows when it hears nothing any more.
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use growthos_domain::WorkspaceId;
use growthos_store::Store;
use growthos_store::events::{self, Event};
use growthos_store::testing::TestDatabase;
use tokio::io::copy_bidirectional;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::time::{interval, timeout};

/// A way to `database` that can be blocked without either side being told, as a firewall does.
async fn way_to(database: String, blocked: watch::Receiver<bool>) -> u16 {
    let way = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = way.local_addr().unwrap().port();
    tokio::spawn(async move {
        loop {
            let (mut near, _) = way.accept().await.unwrap();
            let mut far = TcpStream::connect(&database).await.unwrap();
            let mut blocked = blocked.clone();
            tokio::spawn(async move {
                tokio::select! {
                    _ = copy_bidirectional(&mut near, &mut far) => {}
                    () = async { let _ = blocked.wait_for(|blocked| *blocked).await; } => {
                        // Both stay open.
                        std::future::pending::<()>().await;
                    }
                }
            });
        }
    });
    port
}

#[tokio::test]
async fn a_listener_ends_when_its_connection_is_lost_without_a_word() {
    let database = TestDatabase::new().await;
    let url = database.url();
    let host = url.split('@').nth(1).unwrap().split('/').next().unwrap();
    let (block, blocked) = watch::channel(false);
    let port = way_to(host.to_owned(), blocked).await;
    let through = url.replace(host, &format!("127.0.0.1:{port}"));
    let store = Store::connect(&through).await.unwrap();
    let mut listener = store.listen().await.unwrap();

    let direct = database.store().clone();
    let other = direct.clone();
    tokio::spawn(async move {
        let mut beat = interval(events::BEAT_EVERY);
        loop {
            beat.tick().await;
            other.beat().await.unwrap();
        }
    });
    let tell = async || {
        let mut work = direct.begin(WorkspaceId::FIRST).await.unwrap();
        events::tell(&mut work, Event::StopChanged).await.unwrap();
        work.commit().await.unwrap();
    };
    // The beats alone keep it listening, for longer than it bears silence.
    let quiet = timeout(Duration::from_secs(14), listener.next()).await;
    assert!(quiet.is_err());
    tell().await;
    let told = listener.next().await.unwrap().unwrap();
    assert_eq!(told.event, Event::StopChanged);

    block.send_replace(true);
    tell().await;
    let end = timeout(Duration::from_secs(15), listener.next()).await;
    assert_eq!(end.unwrap().unwrap(), None);
}
