//! The engine of the Podcasts page. While NetEase is on it loads the
//! podcasts away from the engine; `wake` takes them in. An open podcast's
//! episodes go to the core, which plays one of them by its place as it
//! plays any song.

use bern::CommandError;
use enji_kit::{convert, list};
use enji_protocol::enji::{self, Login, Playlist, Song, Source};
use ncm_api_rs::{CryptoType, Query, RequestOption};
use podcast_protocol::podcast::{self, State};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

/// How many episodes of a podcast are listed.
const EPISODES: usize = 200;

/// What a load brought back.
enum Loaded {
    Hot(Vec<Playlist>),
    Picks(Vec<Playlist>),
    Followed(Vec<Playlist>),
    /// The episodes of the podcast with this id.
    Episodes(i64, Vec<Song>),
    /// NetEase could not be reached.
    Failed,
}

pub struct PodcastEngine {
    state: State,
    /// What loads brought back, each with its number, for `wake`.
    inbox: Arc<Mutex<Vec<(u64, Loaded)>>>,
    /// Each load of the page gets a new number; what an older one brings
    /// is dropped. The episodes are told apart by their podcast.
    load: u64,
    signed_in: bool,
    /// The `dressing` the episodes were last dressed at.
    dressed: u64,
    /// The core's state was read once, as the engine started.
    started: bool,
    /// The last `wake` changed nothing.
    quiet: bool,
}

impl Default for PodcastEngine {
    fn default() -> Self {
        Self {
            state: State {
                available: enji_kit::netease_on(),
                followed: Vec::new(),
                has_followed: false,
                picks: Vec::new(),
                has_picks: false,
                hot: Vec::new(),
                loading: false,
                opened: None,
                episodes: Vec::new(),
                episodes_loading: false,
            },
            inbox: Arc::default(),
            load: 0,
            signed_in: false,
            dressed: enji_kit::dressing(),
            started: false,
            quiet: false,
        }
    }
}

/// A podcast as a card: its name and cover, who makes it and how many
/// episodes it has.
fn show(value: &Value) -> Playlist {
    let host = value["dj"]["nickname"].as_str().unwrap_or("");
    let count = value["programCount"].as_i64().unwrap_or(0);
    let detail = match (host.is_empty(), count > 0) {
        (false, true) => format!("{host} · {count} 期"),
        (false, false) => host.to_string(),
        (true, true) => format!("{count} 期"),
        (true, false) => value["category"].as_str().unwrap_or("").to_string(),
    };
    Playlist {
        id: value["id"].as_i64().unwrap_or(0),
        name: value["name"].as_str().unwrap_or("").to_string(),
        cover: convert::cover(value["picUrl"].as_str().unwrap_or(""), 400),
        detail,
        owned: false,
        liked: false,
    }
}

/// The podcasts of a list, those without an id left out.
fn shows(value: &Value) -> Vec<Playlist> {
    list(value, show)
        .into_iter()
        .filter(|show| show.id != 0)
        .collect()
}

/// An episode as a song: NetEase plays it by the id of its `mainSong`.
fn episode(value: &Value, index: usize) -> Option<Song> {
    let main = &value["mainSong"];
    let id = main["id"].as_i64().filter(|id| *id != 0)?;
    let picture = value["coverUrl"]
        .as_str()
        .or(value["radio"]["picUrl"].as_str())
        .unwrap_or("");
    let millis = value["duration"]
        .as_f64()
        .or(main["duration"].as_f64())
        .unwrap_or(0.0);
    Some(Song {
        id,
        index: index as i64,
        rank: index as i64 + 1,
        name: value["name"]
            .as_str()
            .or(main["name"].as_str())
            .unwrap_or("")
            .to_string(),
        artists: value["dj"]["nickname"].as_str().unwrap_or("").to_string(),
        album: value["radio"]["name"].as_str().unwrap_or("").to_string(),
        cover: convert::cover(picture, 200),
        artwork: convert::cover(picture, 800),
        seconds: millis / 1000.0,
        duration: convert::clock(millis / 1000.0),
        unavailable: false,
        // An episode has no album or singer page.
        album_id: 0,
        artist_id: 0,
        file: String::new(),
        plays: value["listenerCount"].as_i64().unwrap_or(0),
        added: value["createTime"].as_i64().unwrap_or(0),
        place: index as i64,
        downloaded: false,
    })
}

fn episodes(value: &Value) -> Vec<Song> {
    let all = value.as_array().map(Vec::as_slice).unwrap_or_default();
    let mut songs = Vec::with_capacity(all.len());
    for one in all {
        if let Some(song) = episode(one, songs.len()) {
            songs.push(song);
        }
    }
    songs
}

impl PodcastEngine {
    /// Load the page again, the followed podcasts only for an account.
    fn reload(&mut self) {
        self.load += 1;
        self.state.loading = true;
        let (load, inbox, waker, signed_in) = (
            self.load,
            self.inbox.clone(),
            bern::wake::waker(),
            self.signed_in,
        );
        enji_kit::runtime().spawn(async move {
            let client = enji_kit::client();
            let hot = client.dj_hot(&Query::new().param("limit", "30")).await;
            let picks = client.dj_recommend(&Query::new()).await.ok();
            let followed = if signed_in {
                client
                    .dj_sublist(&Query::new().param("limit", "100"))
                    .await
                    .ok()
            } else {
                None
            };
            let mut arrived = vec![match hot {
                Ok(r) => Loaded::Hot(shows(&r.body["djRadios"])),
                Err(_) => Loaded::Failed,
            }];
            if let Some(r) = picks {
                arrived.push(Loaded::Picks(shows(&r.body["djRadios"])));
            }
            if let Some(r) = followed {
                arrived.push(Loaded::Followed(shows(&r.body["djRadios"])));
            }
            inbox
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .extend(arrived.into_iter().map(|one| (load, one)));
            if let Some(waker) = waker {
                waker.wake();
            }
        });
    }

    fn set_episodes(&mut self, mut songs: Vec<Song>) {
        enji_kit::dress_all(&mut songs);
        self.dressed = enji_kit::dressing();
        self.state.episodes = songs;
        // The core plays them by their place.
        enji::calls::set_songs(Source::Podcast, self.state.episodes.clone());
    }

    fn clear(&mut self) {
        self.load += 1;
        self.state.loading = false;
        self.state.hot.clear();
        self.state.picks.clear();
        self.state.has_picks = false;
        self.state.followed.clear();
        self.state.has_followed = false;
        self.state.opened = None;
        self.state.episodes_loading = false;
        self.set_episodes(Vec::new());
    }
}

impl podcast::Commands for PodcastEngine {
    fn refresh(&mut self) -> Result<(), CommandError> {
        if self.state.available {
            self.reload();
        }
        Ok(())
    }

    fn open(&mut self, show: Playlist) -> Result<(), CommandError> {
        let id = show.id;
        self.state.opened = Some(show);
        self.state.episodes_loading = true;
        self.set_episodes(Vec::new());
        let (load, inbox, waker) = (self.load, self.inbox.clone(), bern::wake::waker());
        enji_kit::runtime().spawn(async move {
            // `dj_program`'s request, sent as the NetEase app sends it: the
            // web's way is refused without an account.
            let option = RequestOption {
                crypto: CryptoType::Eapi,
                ..Default::default()
            };
            let data =
                json!({ "radioId": id.to_string(), "limit": EPISODES, "offset": 0, "asc": false });
            let found = enji_kit::client()
                .request("/api/dj/program/byradio", data, option)
                .await;
            let arrived = match found {
                Ok(r) => Loaded::Episodes(id, episodes(&r.body["programs"])),
                Err(_) => Loaded::Failed,
            };
            inbox
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((load, arrived));
            if let Some(waker) = waker {
                waker.wake();
            }
        });
        Ok(())
    }

    fn close(&mut self) -> Result<(), CommandError> {
        // The episodes stay with the core, which may be playing them.
        self.state.opened = None;
        self.state.episodes_loading = false;
        Ok(())
    }

    fn netease_changed(&mut self, on: bool) -> Result<(), CommandError> {
        self.state.available = on;
        if on {
            self.reload();
        } else {
            self.clear();
        }
        Ok(())
    }

    fn account_changed(&mut self, signed_in: bool) -> Result<(), CommandError> {
        self.signed_in = signed_in;
        if !signed_in {
            self.state.followed.clear();
            self.state.has_followed = false;
        }
        if self.state.available {
            self.reload();
        }
        Ok(())
    }
}

impl podcast::Engine for PodcastEngine {
    fn state(&self) -> &State {
        &self.state
    }

    fn wake(&mut self) {
        let first = !self.started;
        if first {
            self.started = true;
            if let Some(core) = enji::current_state() {
                self.state.available = core.netease;
                self.signed_in = core.login == Login::In;
            }
            if self.state.available {
                self.reload();
            }
        }
        let arrived: Vec<Loaded> = {
            let mut inbox = self.inbox.lock().unwrap_or_else(|e| e.into_inner());
            inbox
                .drain(..)
                .filter(|(load, _)| *load == self.load)
                .map(|(_, one)| one)
                .collect()
        };
        self.quiet = !first && arrived.is_empty();
        for one in arrived {
            match one {
                Loaded::Hot(shows) => {
                    self.state.loading = false;
                    self.state.hot = shows;
                }
                Loaded::Picks(shows) => {
                    self.state.has_picks = !shows.is_empty();
                    self.state.picks = shows;
                }
                Loaded::Followed(shows) => {
                    self.state.has_followed = !shows.is_empty();
                    self.state.followed = shows;
                }
                Loaded::Episodes(id, songs) => {
                    if self.state.opened.as_ref().is_some_and(|show| show.id == id) {
                        self.state.episodes_loading = false;
                        self.set_episodes(songs);
                    }
                }
                Loaded::Failed => {
                    self.state.loading = false;
                    self.state.episodes_loading = false;
                    enji::calls::show_error("连不上网易云音乐，检查一下网络".into());
                }
            }
        }
        // A copy found or an episode played since: shown, and played, so.
        if enji_kit::dressing() != self.dressed {
            self.dressed = enji_kit::dressing();
            self.quiet = false;
            if !self.state.episodes.is_empty() {
                let songs = std::mem::take(&mut self.state.episodes);
                self.set_episodes(songs);
            }
        }
    }

    fn quiet(&self) -> bool {
        self.quiet
    }
}
