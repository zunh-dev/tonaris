//! Base-62 fractional positions with the variable-length integer prefix used by
//! fractional-indexing (TS-16). Byte ordering is the display order.
const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const HEADS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const MIN: &str = "A00000000000000000000000000";

fn width(head: u8) -> Option<usize> {
    match head {
        b'a'..=b'z' => Some(usize::from(head - b'a') + 2),
        b'A'..=b'Z' => Some(usize::from(b'Z' - head) + 2),
        _ => None,
    }
}
fn split(key: &str) -> Option<(&str, &str)> {
    if key.len() > 128 || key == MIN || !key.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let (whole, frac) = key.split_at_checked(width(*key.as_bytes().first()?)?)?;
    (!frac.ends_with('0')).then_some((whole, frac))
}

fn step(whole: &str, up: bool) -> Option<String> {
    let mut digits = whole.as_bytes().to_vec();
    let (head, body) = digits.split_first_mut()?;
    for digit in body.iter_mut().rev() {
        let n = DIGITS.binary_search(digit).ok()?;
        let next = if up { n + 1 } else { n + 61 } % 62;
        *digit = DIGITS[next];
        if next != if up { 0 } else { 61 } {
            return String::from_utf8(digits).ok();
        }
    }
    let i = HEADS.binary_search(head).ok()?;
    let h = *HEADS.get(if up { i + 1 } else { i.checked_sub(1)? })?;
    Some(format!(
        "{}{}",
        char::from(h),
        if up { "0" } else { "z" }.repeat(width(h)? - 1)
    ))
}

fn middle(mut left: &[u8], mut right: Option<&[u8]>) -> Option<String> {
    let mut out = String::new();
    loop {
        let a = left.first().copied().unwrap_or(b'0');
        let low = DIGITS.binary_search(&a).ok()?;
        let high = match right {
            Some(end) => DIGITS.binary_search(end.first()?).ok()?,
            None => 62,
        };
        if high > low + 1 {
            out.push(char::from(DIGITS[(low + high).div_ceil(2)]));
            break;
        }
        if high == low + 1 {
            if right.is_some_and(|end| end.len() > 1) {
                out.push(char::from(DIGITS[high]));
                break;
            }
            right = None;
        } else {
            right = right.and_then(|end| end.get(1..));
        }
        out.push(char::from(a));
        left = left.get(1..).unwrap_or_default();
    }
    Some(out)
}

/// A position between neighbors, or None for invalid, equal or exhausted keys.
pub fn between(left: Option<&str>, right: Option<&str>) -> Option<String> {
    let key = match (left, right) {
        (None, None) => "a0".to_owned(),
        (None, Some(end)) => {
            let (whole, frac) = split(end)?;
            if whole == MIN {
                format!("{whole}{}", middle(&[], Some(frac.as_bytes()))?)
            } else if frac.is_empty() {
                step(whole, false)?
            } else {
                whole.to_owned()
            }
        }
        (Some(a), Some(b)) if a > b => return between(right, left),
        (Some(start), end) => {
            let (whole, frac) = split(start)?;
            let bound = if let Some(b) = end {
                if b == start {
                    return None;
                }
                Some(split(b)?)
            } else {
                None
            };
            if let Some((head, f)) = bound
                && whole == head
            {
                format!("{whole}{}", middle(frac.as_bytes(), Some(f.as_bytes()))?)
            } else if let Some(next) = step(whole, true)
                && end.is_none_or(|b| next.as_str() < b)
            {
                next
            } else {
                format!("{whole}{}", middle(frac.as_bytes(), None)?)
            }
        }
    };
    split(&key).map(|_| ())?;
    Some(key)
}
