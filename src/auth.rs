use std::{future::Future, time::Duration};

use anyhow::{Result, bail};
use reqwest::{Client, StatusCode, redirect::Policy};

pub trait Provider: Send + Sync + 'static {
    fn verify(&self, name: &str, challenge: &str) -> impl Future<Output = Result<bool>> + Send;
}

pub fn challenge() -> Result<String> {
    let mut bytes = [0; 8];
    getrandom::fill(&mut bytes).map_err(|_| anyhow::anyhow!("OS random source unavailable"))?;
    Ok(server_id(i64::from_be_bytes(bytes)))
}

fn server_id(value: i64) -> String {
    let sign = if value.is_negative() { "-" } else { "" };
    format!("{sign}{:x}", value.unsigned_abs())
}

pub struct Ely {
    client: Client,
    endpoint: String,
}

impl Ely {
    pub fn new() -> Result<Self> {
        Ok(Self {
            client: Client::builder()
                .https_only(true)
                .timeout(Duration::from_secs(8))
                .redirect(Policy::none())
                .build()?,
            endpoint: "https://authserver.ely.by/session/legacy/hasJoined".into(),
        })
    }
}

impl Provider for Ely {
    async fn verify(&self, name: &str, challenge: &str) -> Result<bool> {
        let mut res = self
            .client
            .get(&self.endpoint)
            .query(&[("user", name), ("serverId", challenge)])
            .send()
            .await?;
        if res.status() != StatusCode::OK {
            bail!("session service error");
        }
        let mut body = Vec::with_capacity(3);
        while let Some(part) = res.chunk().await? {
            if part.len() > 3 - body.len() {
                bail!("unexpected reply");
            }
            body.extend_from_slice(&part);
        }
        match body.as_slice() {
            b"YES" => Ok(true),
            b"NO" => Ok(false),
            _ => bail!("unexpected reply"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::{
        io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
        net::TcpListener,
    };

    #[test]
    fn server_ids_are_canonical_signed_java_longs() {
        for n in [i64::MIN, -1, 0, 1, 0x123456789abcdef, i64::MAX] {
            assert_eq!(i64::from_str_radix(&server_id(n), 16).unwrap(), n);
        }
        assert_eq!(server_id(-42), "-2a");
        assert_eq!(server_id(7), "7");
    }

    #[tokio::test]
    async fn legacy_http_contract() {
        for (status, body, expected) in [
            ("200 OK", "YES", Some(true)),
            ("200 OK", "NO", Some(false)),
            ("200 OK", "YES!", None),
            ("200 OK", "", None),
            ("503 Unavailable", "YES", None),
            ("302 Found", "YES", None),
        ] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let auth = Ely {
                endpoint: format!(
                    "http://{}/session/legacy/hasJoined",
                    listener.local_addr().unwrap()
                ),
                client: Client::builder().redirect(Policy::none()).build().unwrap(),
            };
            let server = tokio::spawn(async move {
                let (stream, _) = listener.accept().await.unwrap();
                let mut stream = BufReader::new(stream);
                let mut request = String::new();
                stream.read_line(&mut request).await.unwrap();
                assert_eq!(
                    request,
                    "GET /session/legacy/hasJoined?user=Test&serverId=abcd HTTP/1.1\r\n"
                );
                while !request.ends_with("\r\n\r\n") {
                    stream.read_line(&mut request).await.unwrap();
                }
                let reply = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(reply.as_bytes()).await.unwrap();
            });
            assert_eq!(auth.verify("Test", "abcd").await.ok(), expected);
            server.await.unwrap();
        }
    }
}
