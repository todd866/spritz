#[path = "../../crates/spritz-macos/src/whisper.rs"]
mod whisper;
use std::{
    io::{self, Read},
    sync::Arc,
    time::{Duration, Instant},
};
fn main() {
    let mut bytes = Vec::new();
    io::stdin().read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes.len(), 352_000);
    let pcm = bytes
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect();
    let ticket = Arc::new(());
    let start = Instant::now();
    let result = whisper::run(
        pcm,
        Arc::downgrade(&ticket),
        Duration::from_secs(whisper::LIMIT),
    );
    let whisper::Outcome::Ready(text) = result else {
        panic!("no result: {result:?}")
    };
    let words = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(words.contains("ask not what your country can do for you"));
    assert!(words.ends_with("ask what you can do for your country"));
    println!(
        "Speech fixture passed in {} ms",
        start.elapsed().as_millis()
    );
}
