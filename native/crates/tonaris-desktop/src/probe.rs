use anyhow::{Result, ensure};
use image::{ImageFormat, ImageReader, Limits};
use reqwest::{Client, Url};
use rusqlite::Connection;
use std::{io::Cursor, time::Duration};
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::TcpListener;

const MAX_BYTES: usize = 5 * 1024 * 1024;

pub fn database() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("probe.sqlite");
    let db = Connection::open(&path)?;
    let mode: String = db.query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))?;
    ensure!(mode == "wal", "SQLite returned {mode}");
    db.execute_batch("CREATE TABLE probe (seq INTEGER); INSERT INTO probe VALUES (1);")?;
    drop(db);
    let seq: i64 =
        Connection::open(path)?.query_row("SELECT seq FROM probe", [], |row| row.get(0))?;
    ensure!(seq == 1, "The SQLite write did not persist");
    Ok(())
}

// The synthetic request proves a single callback can return to this process.
// No account credentials or authorization codes are sent.
pub async fn callback() -> Result<()> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
    let address = listener.local_addr()?;
    let receive = async move {
        let (socket, _) = listener.accept().await?;
        let mut reader = BufReader::new(socket.take(4096));
        let mut line = String::new();
        reader.read_line(&mut line).await?;
        ensure!(line == "GET /callback HTTP/1.1\r\n", "Unexpected callback");
        loop {
            line.clear();
            ensure!(reader.read_line(&mut line).await? > 0, "Incomplete headers");
            if line == "\r\n" {
                break;
            }
        }
        let mut socket = reader.into_inner().into_inner();
        socket
            .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
            .await?;
        Ok::<(), anyhow::Error>(())
    };
    let task = tokio::spawn(receive);
    let response = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()?
        .get(format!("http://{address}/callback"))
        .send()
        .await?;
    ensure!(
        response.status() == 204,
        "Loopback did not acknowledge the request"
    );
    task.await??;
    Ok(())
}

pub async fn fetch(url: &str) -> Result<Vec<u8>> {
    let cover = Url::parse(url)?;
    ensure!(
        cover.path().starts_with("/img/")
            && (cover.scheme() == "https"
                || (cover.scheme() == "http"
                    && matches!(cover.host_str(), Some("127.0.0.1" | "localhost" | "[::1]")))),
        "Expected a signed Tonaris /img URL"
    );
    let client = Client::builder()
        .timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .gzip(true)
        .build()?;
    let health = client
        .get(cover.join("/v1/health")?)
        .send()
        .await?
        .error_for_status()?
        .json::<serde_json::Value>()
        .await?;
    ensure!(health["status"] == "ok", "Tonaris API is unavailable");
    let mut response = client.get(cover).send().await?.error_for_status()?;
    let mut bytes = vec![];
    while let Some(chunk) = response.chunk().await? {
        ensure!(
            bytes.len() + chunk.len() <= MAX_BYTES,
            "Cover exceeds 5 MiB"
        );
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub fn decode(bytes: &[u8]) -> Result<image::Frame> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format()?;
    ensure!(
        matches!(reader.format(), Some(ImageFormat::WebP | ImageFormat::Jpeg)),
        "Expected WebP or JPEG"
    );
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    reader.limits(limits);
    let mut pixels = reader.decode()?.into_rgba8();
    // GPUI RenderImage expects BGRA on both Metal and Vulkan.
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
    }
    Ok(image::Frame::new(pixels))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sqlite_and_loopback() -> Result<()> {
        database()?;
        tokio::runtime::Runtime::new()?.block_on(callback())
    }

    #[test]
    fn accepts_real_sleeve_and_rejects_bad_data() -> Result<()> {
        let frame = decode(super::super::SLEEVE)?;
        let (width, height) = frame.buffer().dimensions();
        assert_eq!(width, height);
        assert!(width > 0);
        assert!(decode(b"not an image").is_err());
        Ok(())
    }
}
