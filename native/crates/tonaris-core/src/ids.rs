//! `UUIDv7` with a 12-bit monotonic counter above the random tail (TS-10).
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Debug, Default)]
pub struct Ids {
    last: Option<u64>,
    counter: u16,
}

impl Ids {
    /// # Errors
    /// Returns an error if system randomness or a representable Unix time is unavailable.
    pub fn generate(&mut self) -> Result<Uuid, &'static str> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "time before epoch")?;
        self.at(u64::try_from(now.as_millis()).map_err(|_| "timestamp overflow")?)
    }
    /// # Errors
    /// Returns an error on entropy failure or if the 48-bit timestamp would overflow.
    pub fn at(&mut self, millis: u64) -> Result<Uuid, &'static str> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|_| "randomness unavailable")?;
        let seed = u16::from_be_bytes([bytes[6], bytes[7]]) & 0x07ff;
        // Hold the clock through a regression and carry an exhausted counter into the next ms.
        let (time, counter) = match self.last {
            Some(last) if last >= millis && self.counter < 0x0fff => (last, self.counter + 1),
            Some(last) if last >= millis => (last + 1, seed),
            _ => (millis, seed),
        };
        if time >= 1 << 48 {
            return Err("timestamp overflow");
        }
        self.last = Some(time);
        self.counter = counter;
        bytes[..6].copy_from_slice(&time.to_be_bytes()[2..]);
        bytes[6..8].copy_from_slice(&(0x7000 | counter).to_be_bytes());
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Ok(Uuid::from_bytes(bytes))
    }
}

pub fn timestamp(id: &str) -> Option<u64> {
    let uuid = Uuid::parse_str(id).ok()?;
    (uuid.get_version_num() == 7 && uuid.get_variant() == uuid::Variant::RFC4122)
        .then(|| uuid.as_u64_pair().0 >> 16)
}
