//! Opt-in, single-utterance local comparison. No server, audio files or
//! transcript arguments. Never receives the destination field or its context.
use std::{
    io::{Read, Write},
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::Weak,
    time::{Duration, Instant},
};

pub const MAX_SAMPLES: usize = 16_000 * 60;
pub const LIMIT: u64 = 20;
const MIN_SAMPLES: usize = 4000;

pub fn available() -> Option<(PathBuf, PathBuf)> {
    let exe = [
        "/opt/homebrew/bin/whisper-cli",
        "/usr/local/bin/whisper-cli",
    ]
    .into_iter()
    .map(PathBuf::from)
    .find(|p| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    })?;
    let model = PathBuf::from(std::env::var_os("HOME")?)
        .join(".local/share/whisper-models/ggml-large-v3-turbo-q5_0.bin");
    model.is_file().then_some((exe, model))
}

fn wav(samples: &[i16]) -> Option<Vec<u8>> {
    if !(MIN_SAMPLES..=MAX_SAMPLES).contains(&samples.len())
        || !samples
            .chunks(320)
            .any(|chunk| chunk.iter().map(|&s| i64::from(s).pow(2)).sum::<i64>() > 100 * 100 * 320)
    {
        return None;
    }
    let bytes = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16_u32.to_le_bytes());
    out.extend(1_u16.to_le_bytes());
    out.extend(1_u16.to_le_bytes());
    out.extend(16_000_u32.to_le_bytes());
    out.extend(32_000_u32.to_le_bytes());
    out.extend(2_u16.to_le_bytes());
    out.extend(16_u16.to_le_bytes());
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    Some(out)
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Ready(String),
    Failed,
    TimedOut,
    Cancelled,
}

pub fn run(samples: Vec<i16>, ticket: Weak<()>, budget: Duration) -> Outcome {
    let Some((exe, model)) = available() else {
        return Outcome::Failed;
    };
    let Some(input) = wav(&samples) else {
        return Outcome::Failed;
    };
    // Whisper encodes a 30s window by default. Short dictations need fewer
    // than 1500 frames. Pad by 1.8s and keep the full window for longer audio.
    let frames = (samples.len().div_ceil(320) + 90).clamp(300, 1500);
    let mut cmd = Command::new(exe);
    cmd.env_clear()
        .env("PATH", "/usr/bin:/bin")
        .current_dir("/")
        .arg("-m")
        .arg(model)
        .args([
            "-ng",
            "-t",
            "2",
            "-bs",
            "1",
            "-bo",
            "1",
            "-ac",
            &frames.to_string(),
            "-nt",
            "-np",
            "-l",
            "en",
            // Without -of, whisper.cpp 1.8.4 treats '-' as the output file
            // too, and can exit 0 with an empty stdout.
            "-f",
            "-",
            "-of",
            "/dev/null",
        ]);
    pipe(cmd, input, ticket, budget)
}

fn pipe(mut cmd: Command, input: Vec<u8>, ticket: Weak<()>, budget: Duration) -> Outcome {
    if ticket.strong_count() == 0 {
        return Outcome::Cancelled;
    }
    let started = Instant::now();
    let Ok(mut child) = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Outcome::Failed;
    };
    // Both pipes must drain independently, even if a model fails to load.
    let mut writer = child.stdin.take().unwrap();
    let mut reader = child.stdout.take().unwrap().take(16001);
    let send = std::thread::spawn(move || writer.write_all(&input));
    let recv = std::thread::spawn(move || {
        let mut text = String::new();
        reader.read_to_string(&mut text).map(|_| text)
    });
    let outcome = loop {
        if ticket.strong_count() == 0 {
            break Some(Outcome::Cancelled);
        }
        if started.elapsed() >= budget {
            break Some(Outcome::TimedOut);
        }
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break None,
            Ok(Some(_)) | Err(_) => break Some(Outcome::Failed),
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    if let Some(outcome) = outcome {
        let _ = child.kill();
        let _ = child.wait();
        return outcome;
    }
    let (Ok(Ok(())), Ok(Ok(raw))) = (send.join(), recv.join()) else {
        return Outcome::Failed;
    };
    let text = raw.trim();
    if text.is_empty()
        || raw.len() > 16000
        || text.contains('\0')
        || !text.chars().any(char::is_alphanumeric)
    {
        return Outcome::Failed;
    }
    Outcome::Ready(text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn wav_is_bounded_mono_and_rejects_silence() {
        assert!(wav(&[0; 16000]).is_none());
        assert!(wav(&[700; 3000]).is_none());
        assert!(wav(&vec![700; MAX_SAMPLES + 1]).is_none());
        let bytes = wav(&[1000; 16000]).unwrap();
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(&bytes[24..28], &16000_u32.to_le_bytes());
        assert_eq!(bytes.len(), 32044);
        assert_eq!(&bytes[44..46], &1000_i16.to_le_bytes());
    }

    #[test]
    fn pipe_refuses_empty_output_cancellation_and_timeout() {
        let owner = Arc::new(());
        let run = |cmd, buf| pipe(cmd, buf, Arc::downgrade(&owner), Duration::from_secs(2));
        assert_eq!(
            run(Command::new("/bin/cat"), b"test sentence\n".to_vec()),
            Outcome::Ready("test sentence".into())
        );
        assert_eq!(run(Command::new("/bin/cat"), vec![]), Outcome::Failed);
        assert_eq!(
            run(Command::new("/bin/cat"), vec![b'x'; 16001]),
            Outcome::Failed
        );
        let mut sleep = Command::new("/bin/sleep");
        sleep.arg("4");
        assert_eq!(
            pipe(
                sleep,
                vec![1; 200000],
                Arc::downgrade(&owner),
                Duration::from_millis(40)
            ),
            Outcome::TimedOut
        );
        assert_eq!(
            pipe(
                Command::new("/bin/cat"),
                vec![],
                Weak::new(),
                Duration::from_secs(1)
            ),
            Outcome::Cancelled
        );
    }
}
