//! Ready players that are not beside the program, from where its release is.
//!
//! A release says where in `players/source.json`, beside its programs, with
//! the public key of whoever made it. There lie an archive of each player and
//! `players.json`, which has their sizes and SHA-256, with a signature. What is
//! fetched is kept in the user's cache, by version.

use std::{
    collections::BTreeMap,
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context as _, bail, ensure};
use kuroko_files::{Key, PublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use ureq::{
    Agent,
    tls::{RootCerts, TlsConfig},
};

use crate::{Progress, archive, files, player::Target};

/// The file in `players/` that says where the others are.
pub const SOURCE: &str = "source.json";

/// The file that lists the players of a release, and the one with its
/// signature.
pub const PLAYERS: &str = "players.json";
const SIGNATURE: &str = "players.json.sig";

/// What the signature is for: one for something else never fits.
const SIGNED: &str = "kuroko players";

/// The version of this program, and of the players that it takes.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Where a release is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    /// The folder on the web.
    pub url: String,
    /// The key that its list is signed with.
    pub public_key: String,
}

/// The players of a release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Players {
    /// The version of Kuroko they are of.
    pub version: String,
    /// By the system they are for.
    pub players: BTreeMap<Target, Archive>,
}

/// An archive with a player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Archive {
    /// Its name.
    pub file: String,
    /// How many bytes it has.
    pub size: u64,
    /// Their SHA-256, in hexadecimal digits.
    pub sha256: String,
}

impl Archive {
    /// The name of the archive with the player for `target`.
    pub fn name(target: Target) -> String {
        format!("player-{}.tar.gz", target.name())
    }

    /// Describes the archive `path`.
    pub fn of(path: &Path) -> anyhow::Result<Self> {
        let (size, sha256) = copy(File::open(path)?, io::sink())?;
        Ok(Self {
            file: archive::name(path).to_owned(),
            size,
            sha256,
        })
    }
}

impl Players {
    /// Writes the list and its signature into `folder`.
    pub fn write(&self, folder: &Path, key: &Key) -> anyhow::Result<()> {
        let list = format!("{}\n", serde_json::to_string_pretty(self)?);
        let signature = format!("{}\n", key.sign(SIGNED, list.as_bytes()));
        files::write(&folder.join(PLAYERS), &list)?;
        files::write(&folder.join(SIGNATURE), signature)
    }

    /// Reads a list, if `key` signed it for this version.
    fn read(list: &[u8], signature: &[u8], key: &PublicKey) -> anyhow::Result<Self> {
        let signature = str::from_utf8(signature).unwrap_or_default();
        ensure!(
            key.verifies(SIGNED, list, signature),
            "the list of players is not signed by the makers of this Kuroko"
        );
        let players: Self = serde_json::from_slice(list)?;
        // An older list has a good signature, too.
        ensure!(
            players.version == VERSION,
            "the players there are of version {}, and this is {VERSION}",
            players.version
        );
        Ok(players)
    }
}

impl Source {
    /// Reads it from the first of `places` that has it.
    pub(crate) fn find(places: &[PathBuf]) -> anyhow::Result<Option<Self>> {
        for place in places {
            let file = place.join(SOURCE);
            if file.is_file() {
                let read = || Ok::<_, anyhow::Error>(serde_json::from_slice(&fs::read(&file)?)?);
                return read().with_context(|| format!("cannot read `{}`", file.display()));
            }
        }
        Ok(None)
    }

    /// Fetches the player for `target` into the folder `player`.
    pub(crate) fn fetch(
        &self,
        progress: Progress<'_>,
        target: Target,
        player: &Path,
    ) -> anyhow::Result<()> {
        let name = target.name();
        let from = host(&self.url)?;
        progress(&format!("Looking for the player for {name} at {from}"));
        let key = PublicKey::parse(&self.public_key).context("the key of this release")?;
        let hint = || {
            format!(
                "The player for {name} is not here yet and could not be fetched from {from}. This needs a network, the first time only"
            )
        };
        let list = self.small(PLAYERS).with_context(hint)?;
        let signature = self.small(SIGNATURE).with_context(hint)?;
        let players = Players::read(&list, &signature, &key)?;
        let Some(entry) = players.players.get(&target) else {
            bail!("this release has no player for {name}");
        };
        ensure!(
            entry.file == Archive::name(target),
            "`{}` is no player for {name}",
            entry.file
        );

        progress(&format!(
            "Fetching the player for {name} ({:.0} MB) from {from}",
            entry.size as f64 / 1e6
        ));
        let part = |name: String| player.with_file_name(name);
        let (packed, folder) = (part(format!(".{}", entry.file)), part(format!(".{name}")));
        if folder.is_dir() {
            fs::remove_dir_all(&folder)?;
        }
        self.archive(entry, &packed)?;
        archive::unpack(&packed, &folder)?;
        fs::remove_file(&packed)?;
        if player.is_dir() {
            fs::remove_dir_all(player)?;
        }
        Ok(files::rename(&folder, player)?)
    }

    /// Fetches the archive `entry` into the file `into`, and is content with
    /// the very bytes that the list describes.
    fn archive(&self, entry: &Archive, into: &Path) -> anyhow::Result<()> {
        let body = self.get(&entry.file, entry.size + 1)?;
        let (size, sha256) = copy(body, File::create(into)?)
            .with_context(|| format!("`{}` did not arrive", entry.file))?;
        ensure!(
            size == entry.size && sha256 == entry.sha256,
            "`{}` arrived damaged; try again",
            entry.file
        );
        Ok(())
    }

    fn small(&self, file: &str) -> anyhow::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.get(file, 1 << 20)?.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// The bytes of a file of the release, at most `limit` of them.
    fn get(&self, file: &str, limit: u64) -> anyhow::Result<impl Read + use<>> {
        let url = format!("{}/{file}", self.url.trim_end_matches('/'));
        let tls = TlsConfig::builder().root_certs(RootCerts::PlatformVerifier);
        let agent: Agent = Agent::config_builder()
            .tls_config(tls.build())
            .https_only(!is_local(&self.url))
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .build()
            .into();
        let response = agent.get(&url).call();
        let response = response.with_context(|| format!("cannot fetch `{url}`"))?;
        Ok(response.into_body().into_reader().take(limit))
    }
}

/// The folder with the players that were fetched for this version.
pub(crate) fn cache() -> Option<PathBuf> {
    let folder = |name: &str| env::var_os(name).filter(|at| !at.is_empty());
    let home = || folder("HOME").map(PathBuf::from);
    let base = if cfg!(windows) {
        folder("LOCALAPPDATA").map(PathBuf::from)
    } else if cfg!(target_os = "macos") {
        home().map(|home| home.join("Library/Caches"))
    } else {
        let named = folder("XDG_CACHE_HOME").map(PathBuf::from);
        named.or_else(|| home().map(|home| home.join(".cache")))
    };
    Some(base?.join("kuroko/players").join(VERSION))
}

/// The host of `url`, which has to be a safe one.
fn host(url: &str) -> anyhow::Result<&str> {
    let safe = url.strip_prefix("https://");
    let rest = safe.or_else(|| url.strip_prefix("http://").filter(|_| is_local(url)));
    let rest = rest.with_context(|| format!("`{url}` is no https address"))?;
    Ok(rest.split('/').next().unwrap_or_default())
}

/// Whether `url` is on this computer, as in a test.
fn is_local(url: &str) -> bool {
    let host = url.strip_prefix("http://").unwrap_or_default();
    let host = host.split(['/', ':']).next().unwrap_or_default();
    host == "127.0.0.1" || host == "localhost"
}

/// Copies all of `from`, and says how many bytes that were, and their SHA-256.
fn copy(mut from: impl Read, mut to: impl Write) -> io::Result<(u64, String)> {
    use std::fmt::Write as _;

    let (mut hash, mut size) = (Sha256::new(), 0);
    let mut buffer = vec![0; 1 << 16];
    loop {
        let read = from.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hash.update(&buffer[..read]);
        to.write_all(&buffer[..read])?;
        size += read as u64;
    }
    let mut digits = String::new();
    for byte in hash.finalize() {
        _ = write!(digits, "{byte:02x}");
    }
    Ok((size, digits))
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead as _, BufReader},
        net::TcpListener,
        thread,
    };

    use super::*;

    /// Serves the files of `folder`, as long as the test runs.
    fn serve(folder: PathBuf) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
        let address = listener.local_addr().expect("an address");
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.expect("a caller");
                let mut lines = BufReader::new(&stream).lines();
                let line = lines.next().expect("a request").expect("text");
                while lines.next().is_some_and(|line| !line.unwrap().is_empty()) {}
                let path = line.split(' ').nth(1).expect("a path").to_owned();
                let (status, body) = match fs::read(folder.join(path.trim_start_matches('/'))) {
                    Ok(body) => ("200 OK", body),
                    Err(_) => ("404 Not Found", Vec::new()),
                };
                let size = body.len();
                let head =
                    format!("HTTP/1.1 {status}\r\nContent-Length: {size}\r\nConnection: close\r\n");
                _ = stream.write_all(&[head.as_bytes(), b"\r\n", &body].concat());
            }
        });
        format!("http://{address}/")
    }

    #[test]
    fn a_player_is_fetched_and_checked() {
        let root = tempfile::tempdir().expect("a folder");
        let at = |path: &str| root.path().join(path);
        files::write(&at("made/kuroko"), "\x7fELF player").expect("written");
        let release = at("release");
        fs::create_dir_all(&release).expect("a folder");
        let packed = release.join(Archive::name(Target::Linux));
        let out = File::create(&packed).expect("a file");
        archive::tar_gz(&at("made"), "", out).expect("packed");
        let key = Key::generate().expect("a key");
        let mut list = Players {
            version: VERSION.to_owned(),
            players: [(Target::Linux, Archive::of(&packed).expect("read"))].into(),
        };
        list.write(&release, &key).expect("written");
        let mut source = Source {
            url: serve(release.clone()),
            public_key: key.public().to_string(),
        };

        let player = at("cache/linux");
        fs::create_dir_all(at("cache")).expect("a folder");
        let fetch = |source: &Source, target| {
            let done = source.fetch(&|_| {}, target, &player);
            done.map_err(|error| format!("{error:#}"))
        };
        fetch(&source, Target::Linux).expect("fetched");
        let text = fs::read_to_string(player.join("kuroko")).expect("a player");
        assert_eq!(text, "\x7fELF player");
        assert_eq!(files::list(&at("cache")).expect("files").len(), 1);
        let missing = fetch(&source, Target::Macos).unwrap_err();
        assert!(missing.contains("no player for macos"), "{missing}");

        // Damaged on the way, of another version, or signed by somebody else.
        let mut bytes = fs::read(&packed).expect("read");
        *bytes.last_mut().expect("bytes") ^= 1;
        fs::write(&packed, bytes).expect("written");
        let damaged = fetch(&source, Target::Linux).unwrap_err();
        assert!(damaged.contains("arrived damaged"), "{damaged}");
        assert!(player.join("kuroko").is_file(), "the old one stays");
        list.version = "0.0.1".to_owned();
        list.write(&release, &key).expect("written");
        let older = fetch(&source, Target::Linux).unwrap_err();
        assert!(older.contains("of version 0.0.1"), "{older}");
        source.public_key = Key::generate().expect("a key").public().to_string();
        let stranger = fetch(&source, Target::Linux).unwrap_err();
        assert!(stranger.contains("not signed by the makers"), "{stranger}");
    }

    #[test]
    fn a_release_is_only_fetched_safely() {
        assert_eq!(host("https://example.com/a/b").unwrap(), "example.com");
        assert!(host("http://127.0.0.1:80/").is_ok());
        for url in [
            "http://example.com/",
            "http://localhost.example.com/",
            "ftp://a/",
        ] {
            assert!(host(url).is_err(), "{url}");
        }
    }
}
