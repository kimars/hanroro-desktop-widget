use crate::protocol::{Media, MediaCommand, Session as SessionRow, provider};
use anyhow::Result;
use std::{
    io::{self, BufRead, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Foundation::TypedEventHandler,
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::{DataReader, InputStreamOptions},
};
fn source(s: &Session) -> String {
    s.SourceAppUserModelId()
        .map(|v| v.to_string())
        .unwrap_or_default()
}
fn playing(s: &Session) -> bool {
    s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).ok() == Some(Status::Playing)
}
fn choose(manager: &Manager, pinned: &str, last: &str) -> Option<Session> {
    let sessions = manager.GetSessions().ok()?;
    let rows: Vec<_> = sessions.into_iter().collect();
    let info: Vec<_> = rows
        .iter()
        .map(|s| SessionRow {
            source: source(s),
            name: provider(&source(s)),
            playing: playing(s),
        })
        .collect();
    let current = manager
        .GetCurrentSession()
        .ok()
        .map(|s| source(&s))
        .unwrap_or_default();
    let key = crate::protocol::select_source(&info, &current, pinned, last)?;
    rows.into_iter().find(|s| source(s) == key)
}
pub fn worker() -> Result<()> {
    unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_MULTITHREADED,
        )
        .ok()?;
    }
    let manager = Manager::RequestAsync()?.join()?;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(c) = serde_json::from_str::<MediaCommand>(&line) {
                let _ = tx.send(c);
            }
        }
        let _ = tx.send(MediaCommand::Stop);
    });
    let dirty = Arc::new(AtomicBool::new(true));
    let (meta_tx, meta_rx) = mpsc::channel::<(u64, Media)>();
    let mut busy = false;
    let mut generation = 0u64;
    let mut pinned = String::new();
    let mut last = String::new();
    let mut selected: Option<Session> = None;
    let mut tokens = None;
    let mut data = Media::default();
    let mut metadata_time = Instant::now() - Duration::from_secs(30);
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    loop {
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                MediaCommand::Stop => return Ok(()),
                MediaCommand::Select { source } => {
                    pinned = source;
                    dirty.store(true, Ordering::Release);
                }
                other => {
                    if let Some(s) = choose(&manager, &pinned, &last) {
                        match other {
                            MediaCommand::Toggle => {
                                let request = if playing(&s) {
                                    s.TryPauseAsync()
                                } else {
                                    s.TryPlayAsync()
                                };
                                if let Ok(r) = request {
                                    let _ = r.join();
                                }
                            }
                            MediaCommand::Pause => {
                                let _ = s.TryPauseAsync().and_then(|r| r.join());
                            }
                            MediaCommand::Next => {
                                let _ = s.TrySkipNextAsync().and_then(|r| r.join());
                            }
                            MediaCommand::Previous => {
                                let _ = s.TrySkipPreviousAsync().and_then(|r| r.join());
                            }
                            MediaCommand::Seek { fraction } => {
                                if let Ok(t) = s.GetTimelineProperties() {
                                    let start = t.StartTime()?.Duration;
                                    let end = t.EndTime()?.Duration;
                                    let f = if fraction.is_finite() {
                                        fraction.clamp(0., 1.)
                                    } else {
                                        0.
                                    };
                                    let _ = s
                                        .TryChangePlaybackPositionAsync(
                                            start + ((end - start) as f64 * f) as i64,
                                        )
                                        .and_then(|r| r.join());
                                }
                            }
                            _ => {}
                        }
                    } else if matches!(other, MediaCommand::Toggle) && !last.is_empty() {
                        super::desktop::media_wake(if pinned.is_empty() { &last } else { &pinned });
                    }
                    dirty.store(true, Ordering::Release);
                }
            }
        }
        let chosen = choose(&manager, &pinned, &last);
        let changed = chosen.as_ref().map(source) != selected.as_ref().map(source);
        if changed {
            if let (Some(s), Some((a, b, c))) = (&selected, tokens.take()) {
                let _ = s.RemoveMediaPropertiesChanged(a);
                let _ = s.RemovePlaybackInfoChanged(b);
                let _ = s.RemoveTimelinePropertiesChanged(c);
            }
            selected = chosen;
            generation += 1;
            busy = false;
            data = Media::default();
            dirty.store(true, Ordering::Release);
            if let Some(s) = &selected {
                last = source(s);
                let d = dirty.clone();
                let a = s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    d.store(true, Ordering::Release);
                    Ok(())
                }))?;
                let d = dirty.clone();
                let b = s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                    d.store(true, Ordering::Release);
                    Ok(())
                }))?;
                let d = dirty.clone();
                let c = s.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    d.store(true, Ordering::Release);
                    Ok(())
                }))?;
                tokens = Some((a, b, c));
            }
        }
        while let Ok((g, m)) = meta_rx.try_recv() {
            if g == generation {
                data.title = m.title;
                data.artist = m.artist;
                data.album = m.album;
                data.cover = m.cover;
                busy = false;
            }
        }
        if busy && metadata_time.elapsed() > Duration::from_secs(8) {
            anyhow::bail!("미디어 곡 정보 응답 시간 초과");
        }
        if let Some(s) = &selected {
            let stale = metadata_time.elapsed() > Duration::from_secs(10);
            if !busy && (dirty.swap(false, Ordering::AcqRel) || stale) {
                busy = true;
                metadata_time = Instant::now();
                let s = s.clone();
                let tx = meta_tx.clone();
                let g = generation;
                thread::spawn(move || {
                    let _ = unsafe {
                        windows::Win32::System::Com::CoInitializeEx(
                            None,
                            windows::Win32::System::Com::COINIT_MULTITHREADED,
                        )
                    };
                    let result = read_metadata(&s);
                    let _ = tx.send((g, result.unwrap_or_default()));
                    unsafe {
                        windows::Win32::System::Com::CoUninitialize();
                    }
                });
            }
            data.source = source(s);
            data.source_name = provider(&data.source);
            data.playing = playing(s);
            if let Ok(info) = s.GetPlaybackInfo().and_then(|v| v.Controls()) {
                data.can_play = info.IsPlayPauseToggleEnabled().unwrap_or(false)
                    || info.IsPlayEnabled().unwrap_or(false)
                    || info.IsPauseEnabled().unwrap_or(false);
                data.can_next = info.IsNextEnabled().unwrap_or(false);
                data.can_previous = info.IsPreviousEnabled().unwrap_or(false);
                data.can_seek = info.IsPlaybackPositionEnabled().unwrap_or(false);
            }
            if let Ok(t) = s.GetTimelineProperties() {
                let start = t.StartTime()?.Duration as f64 / 10_000_000.;
                data.duration = (t.EndTime()?.Duration as f64 / 10_000_000. - start).max(0.);
                data.position =
                    (t.Position()?.Duration as f64 / 10_000_000. - start).clamp(0., data.duration);
            }
        } else {
            data.source = if pinned.is_empty() {
                last.clone()
            } else {
                pinned.clone()
            };
            data.source_name = provider(&data.source);
            data.can_play = !data.source.is_empty();
        }
        data.sessions = manager
            .GetSessions()?
            .into_iter()
            .map(|s| SessionRow {
                source: source(&s),
                name: provider(&source(&s)),
                playing: playing(&s),
            })
            .collect();
        if last_emit.elapsed() >= Duration::from_millis(200) {
            serde_json::to_writer(io::stdout().lock(), &data)?;
            println!();
            io::stdout().flush()?;
            last_emit = Instant::now();
        }
        thread::sleep(Duration::from_millis(30));
    }
}
fn read_metadata(s: &Session) -> Result<Media> {
    let p = s.TryGetMediaPropertiesAsync()?.join()?;
    let mut m = Media {
        title: p.Title()?.to_string(),
        artist: p.Artist()?.to_string(),
        album: p.AlbumTitle()?.to_string(),
        ..Default::default()
    };
    let cover = (|| -> Result<String> {
        let mut cover = String::new();
        if let Ok(reference) = p.Thumbnail() {
            if let Ok(stream) = reference.OpenReadAsync().and_then(|r| r.join()) {
                let size = stream.Size()?;
                if size > 0 && size <= 2 * 1024 * 1024 {
                    let reader = DataReader::CreateDataReader(&stream)?;
                    reader.SetInputStreamOptions(InputStreamOptions::Partial)?;
                    let count = reader.LoadAsync(size as u32)?.join()?;
                    let mut bytes = vec![0u8; count as usize];
                    reader.ReadBytes(&mut bytes)?;
                    use sha2::{Digest, Sha256};
                    let path = super::data_dir()
                        .join(format!("media-cover-{:x}.png", Sha256::digest(&bytes)));
                    if !path.exists() {
                        let decoded = image::load_from_memory(&bytes)?;
                        decoded.thumbnail(600, 600).save(&path)?;
                    }
                    cover = path.to_string_lossy().into();
                    reader.Close()?;
                }
                stream.Close()?;
            }
        }
        Ok(cover)
    })();
    m.cover = cover.unwrap_or_default();
    Ok(m)
}
