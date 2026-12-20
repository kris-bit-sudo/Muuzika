use crate::Track;
use reqwest::{
    Url,
    blocking::{Client, Response},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, io::Read, path::Path, time::Duration};
type Res<T> = Result<T, &'static str>;
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Server {
    pub url: String,
    pub user: String,
    pub api: bool,
}
impl Server {
    pub fn new(url: &str, user: &str, api: bool) -> Res<Self> {
        let mut u = Url::parse(url.trim()).map_err(|_| "Check the Music server URL")?;
        if u.scheme() != "https"
            || u.host().is_none()
            || u.username() != ""
            || u.password().is_some()
            || u.query().is_some()
            || u.fragment().is_some()
        {
            return Err("Use an HTTPS URL without credentials");
        }
        if !api && user.trim().is_empty() {
            return Err("Enter your Nextcloud username");
        }
        if u.path() == "/" {
            u.set_path("/index.php/apps/music/subsonic")
        }
        let mut url = u.to_string().trim_end_matches('/').to_owned();
        if !url.ends_with("/rest") {
            url.push_str("/rest")
        }
        Ok(Self {
            url,
            user: user.trim().into(),
            api,
        })
    }
    pub fn profile(&self) -> String {
        format!(
            "{:x}",
            Sha256::digest(format!("{}\n{}\n{}", self.url, self.user, self.api))
        )
    }
    fn entry(&self) -> Res<keyring::Entry> {
        keyring::Entry::new("Muuzika4", &self.profile())
            .map_err(|_| "Windows credential store unavailable")
    }
    pub fn save(&self, p: &str) -> Res<()> {
        if p.is_empty() {
            self.secret()?;
        } else {
            self.entry()?
                .set_password(p)
                .map_err(|_| "Could not save credentials")?
        }
        Ok(())
    }
    fn secret(&self) -> Res<String> {
        self.entry()?
            .get_password()
            .map_err(|_| "Enter the Music password or API key")
    }
    pub fn forget(&self) {
        if let Ok(e) = self.entry() {
            let _ = e.delete_credential();
        }
    }
}
pub struct Cloud {
    server: Server,
    client: Client,
    password: String,
}
impl Cloud {
    pub fn connect(server: Server) -> Res<Self> {
        let password = server.secret()?;
        let client = Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(90))
            .build()
            .map_err(|_| "Cannot start HTTPS client")?;
        Ok(Self {
            server,
            client,
            password,
        })
    }
    fn get(&self, method: &str, params: &[(&str, &str)]) -> Res<Response> {
        let mut req = self
            .client
            .get(format!("{}/{}.view", self.server.url, method))
            .query(&[("c", "Muuzika"), ("f", "json"), ("v", "1.16.1")])
            .query(params);
        if self.server.api {
            req = req.query(&[("apiKey", &self.password)])
        } else {
            let p = format!(
                "enc:{}",
                self.password
                    .as_bytes()
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect::<String>()
            );
            req = req.query(&[("u", &self.server.user), ("p", &p)])
        }
        let r = req
            .send()
            .map_err(|_| "Connection failed. Check URL and TLS")?;
        if !r.status().is_success() {
            return Err("Check URL and Music credentials");
        }
        Ok(r)
    }
    pub fn songs(&self) -> Res<Vec<Track>> {
        let mut out = vec![];
        let mut seen = HashSet::new();
        let mut offset = 0;
        loop {
            let r = self.get(
                "search3",
                &[
                    ("query", ""),
                    ("songCount", "500"),
                    ("artistCount", "0"),
                    ("albumCount", "0"),
                    ("songOffset", &offset.to_string()),
                ],
            )?;
            let data: serde_json::Value = r.json().map_err(|_| "Invalid Subsonic response")?;
            let body = &data["subsonic-response"];
            if body["status"] != "ok" {
                return Err("Music sync failed. Check credentials");
            }
            let result = body
                .get("searchResult3")
                .and_then(serde_json::Value::as_object)
                .ok_or("Incomplete search response")?;
            let rows = match result.get("song") {
                None | Some(serde_json::Value::Null) => break,
                Some(v) => v.as_array().ok_or("Invalid song list")?,
            };
            if rows.is_empty() {
                break;
            }
            offset += rows.len();
            let before = out.len();
            for row in rows {
                let id = match &row["id"] {
                    serde_json::Value::String(s) => s.clone(),
                    serde_json::Value::Number(n) => n.to_string(),
                    _ => return Err("Missing server track ID"),
                };
                if id.is_empty() {
                    return Err("Missing server track ID");
                }
                if !seen.insert(id.clone()) {
                    continue;
                }
                let title = row["title"]
                    .as_str()
                    .or(row["name"].as_str())
                    .unwrap_or("Untitled");
                let a = row["artist"].as_str().unwrap_or("");
                out.push(Track {
                    title: if a.is_empty() {
                        title.into()
                    } else {
                        format!("{a} – {title}")
                    },
                    id,
                    profile: self.server.profile(),
                    ..Default::default()
                });
            }
            if out.len() == before {
                return Err("Repeated server page. Sync stopped");
            }
        }
        Ok(out)
    }
    pub fn download(&self, id: &str, path: &Path) -> Res<()> {
        let r = self.get("stream", &[("id", id)])?;
        let mut f = tempfile::NamedTempFile::new_in(path.parent().unwrap())
            .map_err(|_| "Cannot create audio cache")?;
        let limit = 512 * 1024 * 1024;
        let n = std::io::copy(&mut r.take(limit + 1), &mut f)
            .map_err(|_| "Audio transfer interrupted")?;
        if n == 0 || n > limit {
            return Err("Empty or oversized audio file");
        }
        let decoder = rodio::Decoder::try_from(f.reopen().map_err(|_| "Cannot read audio")?)
            .map_err(|_| "Unsupported server audio")?;
        drop(decoder);
        f.persist(path).map_err(|_| "Cannot save audio")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    #[test]
    fn sync_local_fixture() {
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = socket.local_addr().unwrap();
        let mock = std::thread::spawn(move || {
            for n in 0..3 {
                let (mut s, _) = socket.accept().unwrap();
                let line = BufReader::new(&s).lines().next().unwrap().unwrap();
                assert!(line.contains("u=demo") && line.contains("p=enc%3A616263"));
                let bytes = if n == 2 {
                    assert!(line.contains("stream.view") && line.contains("id=42"));
                    let mut wav=b"RIFF\x64\x00\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00\x40\x1f\x00\x00\x80\x3e\x00\x00\x02\x00\x10\x00data\x40\x00\x00\x00".to_vec();
                    wav.resize(108, 0);
                    wav
                } else {
                    assert!(line.contains(&format!("songOffset={n}")));
                    let rows = if n == 0 {
                        serde_json::json!([{"id":42,"artist":"Demo","title":"Green Room"}])
                    } else {
                        serde_json::json!([])
                    };
                    serde_json::json!({"subsonic-response":{"status":"ok","searchResult3":{"song":rows}}}).to_string().into_bytes()
                };
                write!(
                    s,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    bytes.len()
                )
                .unwrap();
                s.write_all(&bytes).unwrap();
            }
        });
        let c = Cloud {
            server: Server {
                url: format!("http://{addr}/rest"),
                user: "demo".into(),
                api: false,
            },
            password: "abc".into(),
            client: Client::builder()
                .no_proxy()
                .timeout(Duration::from_secs(3))
                .build()
                .unwrap(),
        };
        let tracks = c.songs().unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks[0].title, "Demo – Green Room");
        let dir = tempfile::tempdir().unwrap();
        c.download(&tracks[0].id, &dir.path().join("demo.audio"))
            .unwrap();
        mock.join().unwrap();
    }
    #[test]
    fn server_addresses() {
        assert!(Server::new("http://cloud.example", "abc", false).is_err());
        assert_eq!(
            Server::new("https://cloud.example", "abc", false)
                .unwrap()
                .url,
            "https://cloud.example/index.php/apps/music/subsonic/rest"
        );
    }
}
