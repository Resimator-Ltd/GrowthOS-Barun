//! The real sender, against a mail server that writes down what it is told.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::time::Duration;

use growthos_api::auth::mail::{Mail, Mailer, Smtp};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use tokio::time::timeout;

fn mail() -> Mail {
    Mail {
        to: "owner@example.com".to_owned(),
        subject: "Your Growth OS sign-in link".to_owned(),
        text: "Open this link.\n\nhttps://growthos.example/sign-in#abc\n".to_owned(),
    }
}

/// Speaks just enough SMTP for one mail, and gives everything it heard. It answers `to_recipient`
/// when it is told who the mail is for.
async fn mail_server(to_recipient: &'static str) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("smtp://{}", listener.local_addr().unwrap());
    let heard = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let (read, mut write) = stream.into_split();
        let mut lines = BufReader::new(read).lines();
        let mut heard = String::new();
        let mut in_mail = false;
        write.write_all(b"220 test\r\n").await.unwrap();
        while let Ok(Some(line)) = lines.next_line().await {
            heard.push_str(&line);
            heard.push('\n');
            let answer = if in_mail {
                if line != "." {
                    continue;
                }
                in_mail = false;
                "250 kept"
            } else if line.starts_with("RCPT") {
                to_recipient
            } else if line == "DATA" {
                in_mail = true;
                "354 go on"
            } else {
                "250 ok"
            };
            let sent = write.write_all(format!("{answer}\r\n").as_bytes()).await;
            if sent.is_err() || line == "QUIT" || (heard.contains("\n.\n") && !in_mail) {
                break;
            }
        }
        heard
    });
    (url, heard)
}

#[tokio::test]
async fn the_mail_reaches_the_server_as_it_was_written() {
    let (url, heard) = mail_server("250 ok").await;
    let smtp = Smtp::new(&url, "Growth OS <growthos@example.com>").unwrap();
    smtp.send(mail()).await.expect("it is sent");
    let heard = timeout(Duration::from_secs(5), heard).await;
    let heard = heard.expect("the server hears a mail").unwrap();
    for part in [
        "MAIL FROM:<growthos@example.com>",
        "RCPT TO:<owner@example.com>",
        "\nSubject: Your Growth OS sign-in link\n",
        "\nhttps://growthos.example/sign-in#abc\n",
    ] {
        assert!(heard.contains(part), "{part} in {heard}");
    }
}

#[tokio::test]
async fn a_mail_that_is_refused_says_why_and_names_nobody() {
    let (url, _heard) = mail_server("550 owner@example.com is unknown").await;
    let smtp = Smtp::new(&url, "growthos@example.com").unwrap();
    let error = smtp.send(mail()).await.expect_err("it is refused");
    let shown = format!("{error} {error:?}");
    assert!(shown.contains("550"), "{shown}");
    assert!(!shown.contains("owner@"), "{shown}");
}

#[test]
fn a_mail_never_leaves_this_machine_in_the_clear() {
    let from = "growthos@example.com";
    for url in [
        "smtp://mail.example.com",
        "smtp://name:password@mail.example.com:587",
        "smtp://name:password@mail.example.com?tls=opportunistic",
        "smtp://localhost.example.com",
        "smtp://localhost@mail.example.com",
        "http://mail.example.com",
        "mail.example.com",
    ] {
        assert!(Smtp::new(url, from).is_err(), "{url}");
    }
    for url in [
        "smtps://name:password@mail.example.com:465",
        "smtp://name:password@mail.example.com:587?tls=required",
        "smtp://127.0.0.1:1025",
        "smtp://localhost:1025",
    ] {
        assert!(Smtp::new(url, from).is_ok(), "{url}");
    }
    assert!(Smtp::new("smtp://localhost", "nobody").is_err());
}
