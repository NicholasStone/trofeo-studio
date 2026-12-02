use super::*;
use ::windows::{
    Foundation::{AsyncStatus, IAsyncOperation},
    Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Playback,
    },
    Storage::Streams::DataReader,
    Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
};
fn wait<T: ::windows::core::RuntimeType + 'static>(
    op: IAsyncOperation<T>,
    stop: &AtomicBool,
) -> Result<T> {
    let begin = Instant::now();
    while op.Status()? == AsyncStatus::Started {
        if stop.load(Ordering::Relaxed) || begin.elapsed() > Duration::from_secs(2) {
            let _ = op.Cancel();
            anyhow::bail!("系统媒体查询超时");
        }
        thread::sleep(Duration::from_millis(10));
    }
    Ok(op.GetResults()?)
}
fn query(stop: &AtomicBool) -> Result<Snapshot> {
    let manager = wait(
        GlobalSystemMediaTransportControlsSessionManager::RequestAsync()?,
        stop,
    )?;
    let Ok(session) = manager.GetCurrentSession() else {
        return Ok(Snapshot::idle());
    };
    let props = wait(session.TryGetMediaPropertiesAsync()?, stop)?;
    let title = clean(&props.Title()?.to_string());
    if title.is_empty() {
        return Ok(Snapshot::idle());
    }
    let playback = session.GetPlaybackInfo()?;
    let status = playback.PlaybackStatus()?;
    let rate = playback
        .PlaybackRate()
        .and_then(|v| v.Value())
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.)
        .unwrap_or(1.)
        .min(4.);
    let state = match status {
        Playback::Playing => "playing",
        Playback::Paused => "paused",
        _ => "stopped",
    };
    let timeline = session.GetTimelineProperties().ok();
    let start = timeline
        .as_ref()
        .and_then(|v| v.StartTime().ok())
        .map(|v| v.Duration)
        .unwrap_or(0);
    let duration = seconds(
        timeline
            .as_ref()
            .and_then(|v| v.EndTime().ok())
            .map(|v| v.Duration.saturating_sub(start) as f64 / 1e7),
    )
    .filter(|v| *v > 0.);
    let mut position = seconds(
        timeline
            .as_ref()
            .and_then(|v| v.Position().ok())
            .map(|v| v.Duration.saturating_sub(start) as f64 / 1e7),
    );
    if state == "playing" {
        if let (Some(p), Some(updated)) = (
            position,
            timeline.as_ref().and_then(|v| v.LastUpdatedTime().ok()),
        ) {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs_f64();
            let stamp = updated.UniversalTime as f64 / 1e7 - 11_644_473_600.;
            position = Some(p + (now - stamp).clamp(0., 86400.) * rate);
        }
    }
    if let (Some(p), Some(d)) = (position, duration) {
        position = Some(p.min(d));
    }
    let (player_id, player) =
        super::super::media_players::identity(&clean(&session.SourceAppUserModelId()?.to_string()));
    Ok(Snapshot {
        title,
        artist: clean(&props.Artist()?.to_string()),
        album: clean(&props.AlbumTitle()?.to_string()),
        cover: (|| -> Result<String> {
            let stream = wait(props.Thumbnail()?.OpenReadAsync()?, stop)?;
            let length = stream.Size()?;
            ensure!(
                length > 0 && length <= super::super::cover::MAX_SOURCE as u64,
                "封面数据过大"
            );
            let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
            let loaded = wait(reader.LoadAsync(length as u32)?, stop)?;
            let mut bytes = vec![0u8; loaded as usize];
            reader.ReadBytes(&mut bytes)?;
            Ok(super::super::cover::normalize(&bytes).unwrap_or_default())
        })()
        .unwrap_or_default(),
        player,
        player_id,
        state: state.into(),
        message: String::new(),
        position,
        duration,
        rate,
        observed: Instant::now(),
    })
}
pub(super) fn poll(
    state: &Arc<Mutex<Snapshot>>,
    stop: &Arc<AtomicBool>,
    players: &Arc<Mutex<super::super::media_players::Players>>,
    dir: &Path,
) -> Result<()> {
    let initialized = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok();
    let result = (|| {
        while !stop.load(Ordering::Relaxed) {
            super::super::media_players::publish(query(stop)?, state, players, dir);
            for _ in 0..10 {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
        Ok(())
    })();
    if initialized {
        unsafe { RoUninitialize() };
    }
    result
}
