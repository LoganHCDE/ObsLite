//! Audio capture through WASAPI, in shared mode with automatic conversion to 48 kHz stereo f32.

use std::collections::VecDeque;
use std::error::Error;
use std::thread;
use std::time::{Duration, Instant};

use wasapi::{AudioCaptureClient, AudioClient, DeviceEnumerator, Direction, Handle, SampleType, StreamMode, WaveFormat};
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::core::HRESULT;

use crate::audio::{CHANNELS, Device, InputKind, InputShared, RETRY, SAMPLE_RATE};
use crate::i18n::tr;

fn direction(kind: InputKind) -> Direction {
    match kind {
        // Loopback capture opens the render (output) endpoint.
        InputKind::System | InputKind::SystemExcept(_) | InputKind::Application(_) | InputKind::Awaited => Direction::Render,
        InputKind::Microphone => Direction::Capture,
    }
}

/// Active endpoints for an input kind. One that cannot be read (unplugged just now, or a driver
/// that gives no name) is left out, without hiding the others.
pub fn list_devices(kind: InputKind) -> Vec<Device> {
    let list = move || -> Result<Vec<Device>, Box<dyn Error>> {
        wasapi::initialize_mta().ok()?;
        let collection = DeviceEnumerator::new()?.get_device_collection(direction(kind))?;
        let read = |device: wasapi::Device| Some(Device { id: device.get_id().ok()?, name: device.get_friendlyname().ok()? });
        Ok(collection.into_iter().flatten().filter_map(read).collect())
    };
    // COM is initialized per thread; keep it off the UI thread.
    thread::spawn(move || list().map_err(|e| e.to_string())).join().ok().and_then(Result::ok).unwrap_or_default()
}

/// Processes with a running playback stream, including applications with no window.
/// Look on every output: process loopback is not tied to the default device.
pub(super) fn playing_processes() -> thread::JoinHandle<Vec<u32>> {
    fn list() -> Option<Vec<u32>> {
        let devices = DeviceEnumerator::new().ok()?.get_device_collection(Direction::Render).ok()?;
        let mut playing = Vec::new();
        for device in devices.into_iter().flatten() {
            let Ok(sessions) = device.get_iaudiosessionmanager().and_then(|m| m.get_audiosessionenumerator()) else { continue };
            for session in (&sessions).into_iter().flatten() {
                if matches!(session.get_state(), Ok(wasapi::SessionState::Active))
                    && let Ok(pid) = session.get_process_id()
                    && pid != 0 && pid != std::process::id()
                {
                    playing.push(pid);
                }
            }
        }
        Some(playing)
    }

    // The UI thread may already use a different COM apartment.
    thread::spawn(|| {
        if wasapi::initialize_mta().is_err() {
            return Vec::new();
        }
        let pids = list();
        // All the interfaces have been dropped on this thread.
        unsafe { wasapi::deinitialize() };
        pids.unwrap_or_default()
    })
}

/// Captures until asked to stop. An input on the default device follows it: when Windows
/// switches to another (headphones plugged in) or the one in use goes away, the new default is
/// opened. A chosen device that goes away, or a stream that never opened, ends with an error. The
/// default microphone that stands in for a missing one gives way to it, and is back if it goes away.
pub fn capture(kind: InputKind, device_id: Option<&str>, shared: &InputShared) -> Result<(), Box<dyn Error>> {
    wasapi::initialize_mta().ok()?;
    let follows_default = device_id.is_none() && matches!(kind, InputKind::System | InputKind::Microphone);
    keep_open(kind, follows_default, shared, |opened| stream(kind, device_id, shared, follows_default, opened))
}

/// Opens `stream` again when it ends, as `capture` says; it sets its argument once it runs.
pub(crate) fn keep_open(
    kind: InputKind,
    follows_default: bool,
    shared: &InputShared,
    mut stream: impl FnMut(&mut bool) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let mut opened = false;
    // When the stream in use was lost.
    let mut lost = Instant::now();
    while !shared.stopped() {
        let started = Instant::now();
        let mut ran = false;
        let ended = stream(&mut ran);
        shared.capturing(None);
        opened |= ran;
        match ended {
            Ok(()) => lost = Instant::now(),
            Err(e) if follows_default && opened => {
                shared.silent();
                // The device went away, or its format changed, while it was in use: the default one
                // may be ready already.
                if ran && started.elapsed() >= Duration::from_secs(1) {
                    lost = Instant::now();
                    continue;
                }
                // Windows can take a moment to switch to another: only then is it told.
                if lost.elapsed() >= Duration::from_secs(2) {
                    shared.failed(explain(kind, e).to_string());
                }
                // No default device for now (the only one was unplugged): try again shortly, still
                // stopping at once when asked.
                for _ in 0..20 {
                    if shared.stopped() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
            }
            Err(e) => return Err(explain(kind, e)),
        }
    }
    Ok(())
}

/// Says why a device could not be used, where the user can fix it.
fn explain(kind: InputKind, e: Box<dyn Error>) -> Box<dyn Error> {
    const AUDCLNT_E_DEVICE_INVALIDATED: HRESULT = HRESULT(0x88890004_u32 as i32);
    const AUDCLNT_E_DEVICE_IN_USE: HRESULT = HRESULT(0x8889000A_u32 as i32);
    // There is no default device: the only one is gone.
    const ERROR_NOT_FOUND: HRESULT = HRESULT(0x80070490_u32 as i32);
    let gone = tr!("el dispositivo se desconectó o se desactivó", "the device was unplugged or turned off");
    let windows = match e.downcast_ref::<wasapi::WasapiError>() {
        Some(wasapi::WasapiError::Windows(w)) => Some(w),
        _ => e.downcast_ref::<windows::core::Error>(),
    };
    let Some(windows) = windows else { return e };
    let mut known = vec![
        (AUDCLNT_E_DEVICE_IN_USE, tr!("otra aplicación usa este dispositivo en modo exclusivo", "another app is using this device in exclusive mode")),
        (AUDCLNT_E_DEVICE_INVALIDATED, gone),
        (ERROR_NOT_FOUND, gone),
    ];
    // Windows' privacy settings block microphones only.
    if kind == InputKind::Microphone {
        known.push((
            E_ACCESSDENIED,
            tr!(
                "Tinycorder no tiene acceso al micrófono: actívalo en Configuración > Privacidad y seguridad > Micrófono",
                "Tinycorder has no access to the microphone: turn it on in Settings > Privacy & security > Microphone"
            ),
        ));
    }
    super::sys::explain(windows, &known).into()
}

/// A stream that runs, with what wakes its reader and the device it is on, if it has them.
type Stream = (AudioClient, AudioCaptureClient, Option<Handle>, Option<String>);

fn open(kind: InputKind, device_id: Option<&str>) -> Result<Stream, Box<dyn Error>> {
    let format = WaveFormat::new(32, 32, SampleType::Float, SAMPLE_RATE as usize, CHANNELS, None);
    let enumerator = DeviceEnumerator::new()?;
    let mut device_in_use = None;
    let (mut client, mode) = match kind {
        // Process loopback (Windows 10 2004+) only works event-driven. It includes the process
        // tree, or excludes it and takes everything else that plays.
        InputKind::Application(pid) | InputKind::SystemExcept(pid) => (
            AudioClient::new_application_loopback_client(pid, matches!(kind, InputKind::Application(_)))?,
            StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 0 },
        ),
        _ => {
            let device = match device_id {
                Some(id) => enumerator.get_device(id)?,
                None => enumerator.get_default_device(direction(kind))?,
            };
            device_in_use = Some(device.get_id()?);
            // A microphone always sends packets (silence too), every 10 ms: woken when each one
            // is ready instead of looking every 5 ms. Desktop sound is still looked for: its
            // loopback sends nothing while nothing plays.
            let mode = if kind == InputKind::Microphone {
                StreamMode::EventsShared { autoconvert: true, buffer_duration_hns: 1_000_000 }
            } else {
                StreamMode::PollingShared { autoconvert: true, buffer_duration_hns: 1_000_000 }
            };
            (device.get_iaudioclient()?, mode)
        }
    };
    client.initialize_client(&format, Direction::Capture, mode, None)?;
    let event = match mode {
        StreamMode::EventsShared { .. } => Some(client.set_get_eventhandle()?),
        _ => None,
    };
    let capture = client.get_audiocaptureclient()?;
    client.start_stream()?;
    // It can be read too: nothing has come yet.
    capture.read_from_device_to_deque(&mut VecDeque::new())?;
    Ok((client, capture, event, device_in_use))
}

/// One stream, until asked to stop or, when following the default device, until that changes.
/// Desktop audio goes on with another one to leave an application out (see `Input::switch`).
fn stream(kind: InputKind, device_id: Option<&str>, shared: &InputShared, follows_default: bool, opened: &mut bool) -> Result<(), Box<dyn Error>> {
    let enumerator = DeviceEnumerator::new()?;
    let mut captured = shared.wanted(kind);
    let (mut client, mut capture, mut event, mut device_in_use) = open(captured, device_id)?;
    *opened = true;
    shared.opened();

    shared.capturing(Some(captured));
    let mut failed: Option<Instant> = None;
    let mut raw: VecDeque<u8> = VecDeque::new();
    let mut checked = Instant::now();
    let mut last_sound = Instant::now();
    while !shared.stopped() {
        if let Some(wanted) = shared.change(captured)
            && failed.is_none_or(|at| at.elapsed() >= RETRY)
        {
            match open(wanted, device_id) {
                Ok(new) => {
                    (client, capture, event, device_in_use) = new;
                    captured = wanted;
                    shared.capturing(Some(captured));
                    failed = None;
                }
                // This one goes on, with the application in it.
                Err(_) => failed = Some(Instant::now()),
            }
        }
        // Every packet waiting, not one per wake-up: otherwise a delay is never caught up.
        loop {
            let before = raw.len();
            let info = capture.read_from_device_to_deque(&mut raw)?;
            if raw.len() == before {
                break;
            }
            if info.flags.silent {
                raw.range_mut(before..).for_each(|b| *b = 0);
            }
        }
        let usable = raw.len() / 4 * 4;
        if usable > 0 {
            let bytes: Vec<u8> = raw.drain(..usable).collect();
            shared.deliver(bytes.as_chunks::<4>().0.iter().map(|c| f32::from_le_bytes(*c)).collect());
            last_sound = Instant::now();
        } else if last_sound.elapsed() >= Duration::from_millis(50) {
            // Polled every 5 ms against 10 ms packets, half the polls find nothing: only a
            // longer wait is silence. Otherwise the meter dropped between packets and every
            // packet woke the window, about 100 times a second (as on Linux, after 50 ms).
            shared.silent();
        }
        if device_in_use.is_some() && follows_default && checked.elapsed() >= Duration::from_secs(1) {
            checked = Instant::now();
            if let Some(chosen) = shared.missing() {
                if device_in_use.as_ref() == Some(&chosen) {
                    continue;
                }
                // Opened before the one in use is closed, which goes on if that fails.
                if failed.is_none_or(|at| at.elapsed() >= RETRY) {
                    match open(kind, Some(&chosen)) {
                        Ok(new) => {
                            (client, capture, event, device_in_use) = new;
                            raw.clear();
                            shared.opened();
                            continue;
                        }
                        Err(_) => failed = Some(Instant::now()),
                    }
                }
            }
            let default = enumerator.get_default_device(direction(kind)).and_then(|d| d.get_id());
            if default.ok() != device_in_use {
                break;
            }
        }
        match &event {
            // Times out while the application is silent; that is fine. A microphone's packet is
            // looked for after 10 ms at the latest, as the desktop's is in silence, in case its
            // driver does not signal.
            Some(event) => {
                let _ = event.wait_for_event(if kind == InputKind::Microphone { 10 } else { 20 });
            }
            // After 50 ms without a packet the system is silent (a loopback delivers nothing
            // then): asked every 10 ms, not 5. Not longer: the first packets of a new sound
            // would then wait so long that the mixer, which keeps only a 10 ms cushion, would cut
            // a few ms out of that sound a second later, a click in the file.
            None => thread::sleep(Duration::from_millis(if last_sound.elapsed() >= Duration::from_millis(50) { 10 } else { 5 })),
        }
    }
    client.stop_stream()?;
    Ok(())
}
