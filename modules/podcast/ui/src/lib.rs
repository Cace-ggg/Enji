//! The Podcasts page: NetEase's podcasts as cards, and the episodes of the
//! one opened as a list of songs.

use bern::prelude::*;
use enji_protocol::enji::{self, Detail, Playlist, Source};
use enji_ui::{detail_view, detail_view_props, song_row, song_row_props};
use podcast_protocol::podcast;

/// The podcasts, the one opened over them, or what was opened from one of
/// its episodes.
#[component]
pub fn podcast_page(app: enji::Client, podcast: podcast::Client) -> impl View {
    ui! {
        if app.detail != Detail::Page {
            detail_view(app: app)
        } else {
            if let Some(show) = podcast.opened {
                episodes_page(app: app, podcast: podcast, show: show)
            } else {
                podcast_list(podcast: podcast)
            }
        }
    }
}

/// The podcasts the account follows, those NetEase recommends and the
/// popular ones.
#[component]
pub fn podcast_list(podcast: podcast::Client) -> impl View {
    ui! {
        ScrollView {
            Column(gap: 20, padding: if window.compact { 18 } else { 32 }) {
                Text(content: tr! { "zh-Hans" => "播客", "en" => "Podcasts" }, style: large_title)
                if podcast.has_followed {
                    Text(content: tr! { "zh-Hans" => "我的订阅", "en" => "Following" }, style: title2)
                    Grid(min_width: 160, gap: 22, cell_ratio: 1, cell_extra: if window.tv { 124 } else { 58 }) {
                        ForEach(items: podcast.followed, key: id, stagger: 0.03) |show| {
                            podcast_card(podcast: podcast, show: show)
                        }
                    }
                }
                if podcast.has_picks {
                    Text(content: tr! { "zh-Hans" => "推荐播客", "en" => "Podcasts for You" }, style: title2)
                    Grid(min_width: 160, gap: 22, cell_ratio: 1, cell_extra: if window.tv { 124 } else { 58 }) {
                        ForEach(items: podcast.picks, key: id, stagger: 0.03) |show| {
                            podcast_card(podcast: podcast, show: show)
                        }
                    }
                }
                Text(content: tr! { "zh-Hans" => "热门播客", "en" => "Popular Podcasts" }, style: title2)
                Grid(min_width: 160, gap: 22, cell_ratio: 1, cell_extra: if window.tv { 124 } else { 58 }, skeleton: podcast.loading, skeleton_count: 10) {
                    ForEach(items: podcast.hot, key: id, stagger: 0.03) |show| {
                        podcast_card(podcast: podcast, show: show)
                    }
                }
            }
        }
    }
}

/// A podcast as a playlist's card is: its cover, its name and who makes it.
#[component]
pub fn podcast_card(podcast: podcast::Client, show: Playlist) -> impl View {
    ui! {
        Column(gap: 8, appear: rise) {
            Button(id: open_podcast, label: show.name, variant: card) {
                Image(source: show.cover, aspect: 1, fit: cover, corner: 12, glow: 1)
            } => podcast.open(show)
            Text(content: show.name, style: callout, lines: 2)
            Text(content: show.detail, style: caption, emphasis: secondary, lines: 1)
        }
    }
}

/// The open podcast as a playlist's page is: its cover and name over its
/// episodes, the newest first.
#[component]
pub fn episodes_page(app: enji::Client, podcast: podcast::Client, show: Playlist) -> impl View {
    ui! {
        ScrollView {
            Column(gap: 0, padding_x: if window.compact { 8 } else { 24 }, padding_y: if window.compact { 4 } else { 12 }) {
                Row(padding_y: 8) {
                    IconButton(id: podcast_back, icon: "chevron.left", height: 36, font_size: 15, variant: round, label: tr! { "zh-Hans" => "返回", "en" => "Back" }) => podcast.close()
                    Spacer
                }
                Row(gap: if window.compact { 16 } else { 32 }, padding_x: 8, padding_y: 16, align: center) {
                    Image(source: show.cover, width: if window.compact { 120 } else { 216 }, height: if window.compact { 120 } else { 216 }, fit: cover, corner: 16, glow: 1, glow_opacity: 0.35)
                    Column(gap: 10, align: leading) {
                        Text(content: show.name, style: large_title, bold: true, lines: 2)
                        Text(content: show.detail, style: subheadline, emphasis: secondary)
                        Row(gap: 10, padding_y: 6) {
                            Button(id: play_podcast, label: tr! { "zh-Hans" => "播放全部", "en" => "Play All" }, icon: "play.fill", prominence: prominent, shape: capsule, height: 36, enabled: !podcast.episodes_loading) => app.play(Source::Podcast, 0)
                            Button(id: shuffle_podcast, label: tr! { "zh-Hans" => "随机播放", "en" => "Shuffle" }, icon: "shuffle", shape: capsule, height: 36, enabled: !podcast.episodes_loading) => app.shuffle(Source::Podcast)
                        }
                    }
                    Spacer
                }
                Column(gap: 2, skeleton: podcast.episodes_loading) {
                    ForEach(items: podcast.episodes, key: index) |song| {
                        song_row(app: app, song: song, source: Source::Podcast, full: true, removable: false)
                    }
                }
            }
        }
    }
}
