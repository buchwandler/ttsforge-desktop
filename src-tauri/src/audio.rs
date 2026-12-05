use rodio::cpal::traits::{DeviceTrait, HostTrait};
use rodio::{Decoder, OutputStream, Sink, Source};
use serde::Serialize;
use std::io::Cursor;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
}

type Reply = Sender<Result<(), String>>;

enum AudioCommand {
    PlayWav {
        bytes: Vec<u8>,
        device_id: Option<String>,
        reply: Reply,
    },
    TestTone {
        device_id: Option<String>,
        reply: Reply,
    },
    Stop(Reply),
}

struct Playback {
    _stream: OutputStream,
    sink: Sink,
    reply: Reply,
}

#[derive(Clone)]
pub struct AudioService {
    sender: Sender<AudioCommand>,
}

impl Default for AudioService {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        let _ = thread::Builder::new()
            .name("ttsforge-audio".into())
            .spawn(move || audio_loop(receiver));
        Self { sender }
    }
}

impl AudioService {
    pub fn devices() -> Result<Vec<AudioDevice>, String> {
        let devices = rodio::cpal::default_host()
            .output_devices()
            .map_err(|error| format!("Unable to enumerate audio output devices: {error}"))?;
        Ok(devices
            .enumerate()
            .map(|(index, device)| AudioDevice {
                id: index.to_string(),
                name: device.name().unwrap_or_else(|_| "Audio output".into()),
            })
            .collect())
    }

    pub fn stop(&self) -> Result<(), String> {
        self.send_and_wait(AudioCommand::Stop)
    }

    pub fn play_wav(&self, bytes: Vec<u8>, device_id: Option<String>) -> Result<(), String> {
        self.send_and_wait(|reply| AudioCommand::PlayWav {
            bytes,
            device_id,
            reply,
        })
    }

    pub fn test_tone(&self, device_id: Option<String>) -> Result<(), String> {
        self.send_and_wait(|reply| AudioCommand::TestTone { device_id, reply })
    }

    fn send_and_wait(&self, command: impl FnOnce(Reply) -> AudioCommand) -> Result<(), String> {
        let (reply, result) = mpsc::channel();
        self.sender
            .send(command(reply))
            .map_err(|_| "Audio service is unavailable.".to_string())?;
        result
            .recv()
            .map_err(|_| "Audio service is unavailable.".to_string())?
    }
}

fn audio_loop(receiver: Receiver<AudioCommand>) {
    let mut current: Option<Playback> = None;
    loop {
        match receiver.recv_timeout(Duration::from_millis(25)) {
            Ok(AudioCommand::Stop(reply)) => {
                stop_current(&mut current);
                let _ = reply.send(Ok(()));
            }
            Ok(AudioCommand::PlayWav {
                bytes,
                device_id,
                reply,
            }) => {
                stop_current(&mut current);
                current = start_wav(bytes, device_id, reply);
            }
            Ok(AudioCommand::TestTone { device_id, reply }) => {
                stop_current(&mut current);
                current = start_tone(device_id, reply);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                stop_current(&mut current);
                return;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if current
            .as_ref()
            .is_some_and(|playback| playback.sink.empty())
        {
            if let Some(playback) = current.take() {
                let _ = playback.reply.send(Ok(()));
            }
        }
    }
}

fn stop_current(current: &mut Option<Playback>) {
    if let Some(playback) = current.take() {
        playback.sink.stop();
        let _ = playback.reply.send(Ok(()));
    }
}

fn output_stream(
    device_id: Option<String>,
) -> Result<(OutputStream, rodio::OutputStreamHandle), String> {
    let host = rodio::cpal::default_host();
    let device = if let Some(id) = device_id {
        let index = id
            .parse::<usize>()
            .map_err(|_| "Invalid audio output device.".to_string())?;
        host.output_devices()
            .map_err(|error| format!("Unable to enumerate audio output devices: {error}"))?
            .nth(index)
            .ok_or_else(|| "Audio output device is no longer available.".to_string())?
    } else {
        host.default_output_device()
            .ok_or_else(|| "No default audio output device is available.".to_string())?
    };
    OutputStream::try_from_device(&device)
        .map_err(|error| format!("Unable to open audio output: {error}"))
}

fn start_wav(bytes: Vec<u8>, device_id: Option<String>, reply: Reply) -> Option<Playback> {
    match (|| {
        let (stream, handle) = output_stream(device_id)?;
        let sink = Sink::try_new(&handle)
            .map_err(|error| format!("Unable to start audio output: {error}"))?;
        let decoder = Decoder::new(Cursor::new(bytes))
            .map_err(|error| format!("Unable to decode synthesized audio: {error}"))?;
        sink.append(decoder);
        Ok::<Playback, String>(Playback {
            _stream: stream,
            sink,
            reply: reply.clone(),
        })
    })() {
        Ok(playback) => Some(playback),
        Err(error) => {
            let _ = reply.send(Err(error));
            None
        }
    }
}

fn start_tone(device_id: Option<String>, reply: Reply) -> Option<Playback> {
    match (|| {
        let (stream, handle) = output_stream(device_id)?;
        let sink = Sink::try_new(&handle)
            .map_err(|error| format!("Unable to start audio output: {error}"))?;
        sink.append(
            rodio::source::SineWave::new(440.0)
                .take_duration(Duration::from_millis(350))
                .amplify(0.18),
        );
        Ok::<Playback, String>(Playback {
            _stream: stream,
            sink,
            reply: reply.clone(),
        })
    })() {
        Ok(playback) => Some(playback),
        Err(error) => {
            let _ = reply.send(Err(error));
            None
        }
    }
}
