//! What's playing, for the Cat Island: title, artist, artwork, play state and position,
//! read from Windows' own media controls (the same list the volume flyout shows, so it
//! works with Spotify, browsers, Apple Music, VLC and any app that reports its music).
//! The island can play, pause, skip and scrub. Nothing is sent anywhere.

use serde::Serialize;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// The app that plays it (its Start-menu ID or exe name).
    pub app: String,
    pub playing: bool,
    /// Seconds.
    pub position: f64,
    pub duration: f64,
    /// When the position was read (ms since 1970), so the island can run the clock itself.
    pub at: u64,
    /// The artwork as a data: URL (small), or empty.
    pub art: String,
    pub can_seek: bool,
}

static LAST: Mutex<Option<NowPlaying>> = Mutex::new(None);

#[cfg_attr(not(windows), allow(dead_code))]
fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Look every second; tell the windows when something changed (the position alone isn't news).
pub fn start(app: &AppHandle) {
    let app = app.clone();
    let _ = std::thread::Builder::new().name("catkey-media".into()).spawn(move || {
        #[cfg(windows)]
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED) };
        let mut art_key = String::new();
        let mut art = String::new();
        loop {
            let now = read(&mut art_key, &mut art);
            let changed = {
                let mut last = LAST.lock().unwrap();
                let news = match (&*last, &now) {
                    (Some(a), Some(b)) => a.title != b.title || a.artist != b.artist || a.playing != b.playing || a.art != b.art || (a.position - b.position).abs() > 3.0 + (b.at.saturating_sub(a.at)) as f64 / 1000.0,
                    (None, None) => false,
                    _ => true,
                };
                *last = now.clone();
                news
            };
            if changed {
                let _ = app.emit("ck://media", &now);
            }
            std::thread::sleep(Duration::from_millis(1000));
        }
    });
}

#[tauri::command]
pub fn media_now() -> Option<NowPlaying> {
    LAST.lock().ok()?.clone()
}

/// "toggle", "next", "prev" or "seek" (to `at` seconds).
#[tauri::command]
pub fn media_do(action: String, at: Option<f64>) -> Result<(), String> {
    #[cfg(windows)]
    return win::act(&action, at).map_err(|e| e.to_string());
    #[cfg(not(windows))]
    {
        let _ = (action, at);
        Err("Music controls are on Windows for now.".into())
    }
}

#[cfg(windows)]
fn read(art_key: &mut String, art: &mut String) -> Option<NowPlaying> {
    win::read(art_key, art).ok().flatten()
}
#[cfg(not(windows))]
fn read(_: &mut String, _: &mut String) -> Option<NowPlaying> {
    None
}

#[cfg(windows)]
mod win {
    use super::{now_ms, NowPlaying};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Storage::Streams::{DataReader, InputStreamOptions};

    fn session() -> windows::core::Result<Option<Session>> {
        let mgr = Manager::RequestAsync()?.join()?;
        // The one Windows calls current; else any that is playing; else the first.
        if let Ok(s) = mgr.GetCurrentSession() {
            return Ok(Some(s));
        }
        let all = mgr.GetSessions()?;
        let mut first = None;
        for s in all {
            if first.is_none() {
                first = Some(s.clone());
            }
            if s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).map(|st| st == Status::Playing).unwrap_or(false) {
                return Ok(Some(s));
            }
        }
        Ok(first)
    }

    pub fn read(art_key: &mut String, art: &mut String) -> windows::core::Result<Option<NowPlaying>> {
        let Some(s) = session()? else { return Ok(None) };
        let props = s.TryGetMediaPropertiesAsync()?.join()?;
        let title = props.Title()?.to_string();
        if title.trim().is_empty() {
            return Ok(None);
        }
        let artist = props.Artist()?.to_string();
        let album = props.AlbumTitle().map(|a| a.to_string()).unwrap_or_default();
        let info = s.GetPlaybackInfo()?;
        let playing = info.PlaybackStatus()? == Status::Playing;
        let can_seek = info.Controls().and_then(|c| c.IsPlaybackPositionEnabled()).unwrap_or(false);
        let tl = s.GetTimelineProperties()?;
        let secs = |ts: windows::Foundation::TimeSpan| ts.Duration as f64 / 10_000_000.0;
        let duration = (secs(tl.EndTime()?) - secs(tl.StartTime()?)).max(0.0);
        let mut position = secs(tl.Position()?);
        // Windows only updates the position now and then: add the time since it did.
        if playing {
            if let Ok(updated) = tl.LastUpdatedTime() {
                // DateTime: 100 ns ticks since 1601.
                let then_ms = (updated.UniversalTime / 10_000).saturating_sub(11_644_473_600_000);
                let now = now_ms() as i64;
                if then_ms > 0 && now > then_ms && now - then_ms < 6 * 60 * 60 * 1000 {
                    position += (now - then_ms) as f64 / 1000.0;
                }
            }
        }
        if duration > 0.0 {
            position = position.clamp(0.0, duration);
        }
        let app = s.SourceAppUserModelId().map(|a| a.to_string()).unwrap_or_default();
        // The artwork only changes with the song: read it once per song.
        let key = format!("{title}\u{1}{artist}\u{1}{album}");
        if key != *art_key {
            *art_key = key;
            *art = artwork(&props).unwrap_or_default();
        }
        Ok(Some(NowPlaying { title, artist, album, app, playing, position, duration, at: now_ms(), art: art.clone(), can_seek }))
    }

    fn artwork(props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties) -> windows::core::Result<String> {
        let thumb = props.Thumbnail()?;
        let stream = thumb.OpenReadAsync()?.join()?;
        let size = stream.Size()? as u32;
        // A song's artwork is small; anything huge is skipped.
        if size == 0 || size > 3_000_000 {
            return Ok(String::new());
        }
        let reader = DataReader::CreateDataReader(&stream)?;
        reader.SetInputStreamOptions(InputStreamOptions::ReadAhead)?;
        let got = reader.LoadAsync(size)?.join()?;
        let mut bytes = vec![0u8; got as usize];
        reader.ReadBytes(&mut bytes)?;
        let mime = stream.ContentType().map(|t| t.to_string()).unwrap_or_default();
        let mime = if mime.starts_with("image/") { mime } else if bytes.starts_with(&[0x89, b'P']) { "image/png".into() } else { "image/jpeg".into() };
        Ok(format!("data:{mime};base64,{}", b64(&bytes)))
    }

    fn b64(data: &[u8]) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
        for c in data.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            out.push(T[(n >> 18) as usize & 63] as char);
            out.push(T[(n >> 12) as usize & 63] as char);
            out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
            out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
        }
        out
    }

    pub fn act(action: &str, at: Option<f64>) -> windows::core::Result<()> {
        let Some(s) = session()? else { return Ok(()) };
        match action {
            "toggle" => {
                s.TryTogglePlayPauseAsync()?.join()?;
            }
            "next" => {
                s.TrySkipNextAsync()?.join()?;
            }
            "prev" => {
                s.TrySkipPreviousAsync()?.join()?;
            }
            "seek" => {
                if let Some(t) = at {
                    s.TryChangePlaybackPositionAsync((t.max(0.0) * 10_000_000.0) as i64)?.join()?;
                }
            }
            _ => {}
        }
        Ok(())
    }
}
