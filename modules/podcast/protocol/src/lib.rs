//! The protocol of the Podcasts page: NetEase's podcasts and the episodes
//! of the one opened.

#[bern::protocol(namespace = "podcast", version = 1)]
pub mod podcast {
    use bern::prelude::*;
    use enji_protocol::enji::{Playlist, Song};

    #[state]
    pub struct State {
        /// NetEase is on, so the page has something to show.
        pub available: bool,
        /// The podcasts the account follows.
        #[keyed(id)]
        pub followed: Vec<Playlist>,
        pub has_followed: bool,
        /// The podcasts NetEase recommends.
        #[keyed(id)]
        pub picks: Vec<Playlist>,
        pub has_picks: bool,
        /// The popular podcasts.
        #[keyed(id)]
        pub hot: Vec<Playlist>,
        pub loading: bool,
        /// The open podcast and its episodes, the newest first.
        pub opened: Option<Playlist>,
        #[keyed(index)]
        pub episodes: Vec<Song>,
        pub episodes_loading: bool,
    }

    #[commands]
    pub trait Commands {
        /// Load the podcasts again.
        fn refresh(&mut self) -> Result<(), CommandError>;
        /// Open a podcast shown as a card and load its episodes.
        fn open(&mut self, show: Playlist) -> Result<(), CommandError>;
        /// Back to the podcasts.
        fn close(&mut self) -> Result<(), CommandError>;
        /// NetEase was switched on or off.
        #[on(enji::netease_changed)]
        fn netease_changed(&mut self, on: bool) -> Result<(), CommandError>;
        /// An account signed in or out.
        #[on(enji::account_changed)]
        fn account_changed(&mut self, signed_in: bool) -> Result<(), CommandError>;
    }
}
