use crate::auth::{Auth, Fault, Result};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use std::time::Duration;
use tokio::{
    io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader},
    net::{TcpListener, TcpStream},
    time::timeout,
};
use tokio_util::sync::CancellationToken;
use url::Url;
use zeroize::Zeroizing;

pub const CLIENT: &str = "tonaris-desktop";

fn random() -> Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| Fault::Local)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

pub struct Login {
    pub url: Url,
    listener: TcpListener,
    state: String,
    redirect: String,
    verifier: Zeroizing<String>,
}
impl Login {
    pub async fn start(api: &str) -> Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|_| Fault::Local)?;
        let redirect = format!(
            "http://{}/callback",
            listener.local_addr().map_err(|_| Fault::Local)?
        );
        let verifier = Zeroizing::new(random()?);
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
        let state = random()?;
        let mut url =
            Url::parse(&format!("{api}/auth/oauth2/authorize")).map_err(|_| Fault::Local)?;
        url.query_pairs_mut().extend_pairs([
            ("response_type", "code"),
            ("client_id", CLIENT),
            ("resource", &format!("{api}/v1")),
            ("scope", "account:full offline_access"),
            ("redirect_uri", &redirect),
            ("state", &state),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
        ]);
        Ok(Self {
            url,
            listener,
            state,
            redirect,
            verifier,
        })
    }
    pub async fn finish(self, auth: &Auth, cancel: &CancellationToken) -> Result<()> {
        let (mut socket, code) = tokio::select! {
            biased;
            ()=cancel.cancelled()=>return Err(Fault::Cancelled),
            callback=timeout(Duration::from_secs(300),self.receive())=>callback.map_err(|_|Fault::Timeout)??,
        };
        // A cancellation can race the exchange. If a grant was issued,
        // end it before returning to welcome, even if the browser closed.
        let result = auth.exchange(&self.redirect, &code, &self.verifier).await;
        if cancel.is_cancelled() {
            respond(&mut socket, "Sign-in cancelled. Return to Tonaris.", false).await;
            if result.is_ok() {
                auth.sign_out().await?;
            }
            return Err(Fault::Cancelled);
        }
        let message = if result.is_ok() {
            "Signed in. You can close this tab."
        } else {
            "Sign-in failed. Return to Tonaris to try again."
        };
        respond(&mut socket, message, result.is_ok()).await;
        if cancel.is_cancelled() && result.is_ok() {
            auth.sign_out().await?;
            return Err(Fault::Cancelled);
        }
        result
    }
    async fn receive(&self) -> Result<(TcpStream, Zeroizing<String>)> {
        loop {
            let (mut socket, _) = self.listener.accept().await.map_err(|_| Fault::Local)?;
            let Ok(Some(url)) = timeout(Duration::from_secs(3), self.callback(&mut socket)).await
            else {
                respond(&mut socket, "Invalid callback.", false).await;
                continue;
            };
            let mut codes = url
                .query_pairs()
                .filter(|(k, _)| k == "code")
                .map(|(_, v)| v.into_owned());
            if let Some(code) = codes.next()
                && !code.is_empty()
                && codes.next().is_none()
                && !url.query_pairs().any(|(k, _)| k == "error")
            {
                return Ok((socket, Zeroizing::new(code)));
            }
            respond(&mut socket, "Sign-in cancelled. Return to Tonaris.", false).await;
            return Err(Fault::Cancelled);
        }
    }
    async fn callback(&self, socket: &mut TcpStream) -> Option<Url> {
        let mut reader = BufReader::new(socket.take(16 * 1024));
        let mut line = String::new();
        reader.read_line(&mut line).await.ok()?;
        let path = line.strip_prefix("GET ")?.split_ascii_whitespace().next()?;
        if !path.starts_with("/callback?") {
            return None;
        }
        let address = self.listener.local_addr().ok()?.to_string();
        let url = Url::parse(&format!("http://{address}{path}")).ok()?;
        let mut hosts = 0;
        loop {
            line.clear();
            if reader.read_line(&mut line).await.ok()? == 0 {
                return None;
            }
            if line == "\r\n" {
                break;
            }
            let (key, value) = line.split_once(':')?;
            if key.eq_ignore_ascii_case("host") {
                if value.trim() != address {
                    return None;
                }
                hosts += 1;
            }
        }
        if hosts != 1
            || !url
                .query_pairs()
                .filter(|(k, _)| k == "state")
                .map(|(_, v)| v)
                .eq([self.state.as_str()])
        {
            return None;
        }
        Some(url)
    }
}

async fn respond(socket: &mut TcpStream, message: &str, ok: bool) {
    let status = if ok { "200 OK" } else { "400 Bad Request" };
    let html =
        format!("<!doctype html><meta charset=utf-8><title>Tonaris</title><h1>{message}</h1>");
    let response = format!(
        "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; frame-ancestors 'none'\r\nContent-Length: {}\r\n\r\n{html}",
        html.len()
    );
    let _ = timeout(
        Duration::from_secs(1),
        socket.write_all(response.as_bytes()),
    )
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::Vault;

    #[tokio::test(start_paused = true)]
    async fn timeout_releases_the_ephemeral_port() -> anyhow::Result<()> {
        let auth = Auth::new("https://example.test", Vault::test())?;
        let request = Login::start(&auth.origin).await?;
        let addr = request.listener.local_addr()?;
        assert_eq!(
            request.finish(&auth, &CancellationToken::new()).await,
            Err(Fault::Timeout)
        );
        assert!(TcpListener::bind(addr).await.is_ok());
        Ok(())
    }

    #[tokio::test]
    async fn cancelling_during_exchange_leaves_no_saved_grant() -> anyhow::Result<()> {
        let api = TcpListener::bind("127.0.0.1:0").await?;
        let vault = Vault::test();
        let auth = Auth::new(&format!("http://{}", api.local_addr()?), vault.clone())?;
        let login = Login::start(&auth.origin).await?;
        let callback = format!("{}?code=example&state={}", login.redirect, login.state);
        let cancel = CancellationToken::new();
        let server = async {
            let (mut send, _) = api.accept().await?;
            let mut reader = BufReader::new(&mut send);
            let mut first = String::new();
            reader.read_line(&mut first).await?;
            assert!(first.starts_with("POST /auth/oauth2/token "));
            cancel.cancel();
            let reply = r#"{"access_token":"a","refresh_token":"b","expires_in":3600}"#;
            send.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{reply}",
                    reply.len()
                )
                .as_bytes(),
            )
            .await?;
            let (mut revoke, _) = api.accept().await?;
            let mut path = String::new();
            BufReader::new(&mut revoke).read_line(&mut path).await?;
            assert!(path.starts_with("POST /auth/oauth2/revoke "));
            assert!(vault.read().await?.is_none());
            revoke
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n")
                .await?;
            Ok::<_, anyhow::Error>(())
        };
        let (finished, response, exchange) = timeout(Duration::from_secs(5), async {
            tokio::join!(
                Box::pin(login.finish(&auth, &cancel)),
                reqwest::get(callback),
                server
            )
        })
        .await?;
        exchange?;
        assert_eq!(response?.status(), 400);
        assert_eq!(finished, Err(Fault::Cancelled));
        assert!(!auth.restore().await?);
        Ok(())
    }

    #[tokio::test]
    async fn reject_wrong_state_and_cancel() -> anyhow::Result<()> {
        let vault = Vault::test();
        let auth = Auth::new("https://example.test", vault.clone())?;
        let login = Login::start(&auth.origin).await?;
        let callback = format!("{}?code=invalid&state=wrong", login.redirect);
        let cancel = CancellationToken::new();
        let browser = async {
            let response = reqwest::get(callback).await?;
            assert_eq!(response.status(), 400);
            assert!(!response.text().await?.contains("wrong"));
            cancel.cancel();
            Ok::<_, anyhow::Error>(())
        };
        let (result, sent) = tokio::join!(login.finish(&auth, &cancel), browser);
        sent?;
        assert_eq!(result, Err(Fault::Cancelled));
        assert!(vault.read().await?.is_none());
        Ok(())
    }
}
