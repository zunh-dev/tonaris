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

/// Plan a move relative to one neighbor in the complete manual sequence.
///
/// The neighbor can come from a release group. Unplaced predecessors need
/// their own keys before we can put the moving item behind them (TS-16).
pub fn plan_move(
    sequence: &[String],
    keys: &crate::order::Keys,
    item: &str,
    neighbor: &str,
    after: bool,
) -> Option<crate::order::Keys> {
    if !sequence.iter().any(|id| id == item) {
        return None;
    }
    let rest: Vec<_> = sequence.iter().filter(|id| *id != item).collect();
    let index = rest.iter().position(|id| *id == neighbor)? + usize::from(after);
    let placed = rest.iter().take_while(|id| keys.contains_key(**id)).count();
    let mut left = index
        .min(placed)
        .checked_sub(1)
        .and_then(|i| keys.get(rest[i]))
        .cloned();
    let mut changes = crate::order::Keys::new();
    if index > placed {
        for id in &rest[placed..index] {
            let key = between(left.as_deref(), None)?;
            changes.insert((*id).clone(), key.clone());
            left = Some(key);
        }
    }
    let right = rest
        .get(index..placed)
        .unwrap_or_default()
        .iter()
        .filter_map(|id| keys.get(*id))
        .find(|key| left.as_ref().is_none_or(|a| *key > a));
    changes.insert(
        item.to_owned(),
        between(left.as_deref(), right.map(String::as_str))?,
    );
    Some(changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::order::Keys;
    #[test]
    fn plans_past_unplaced_neighbors_and_equal_keys() {
        let rows = ["a", "b", "c", "d"].map(str::to_owned);
        let placed = Keys::from([("a".into(), "a0".into()), ("b".into(), "a0".into())]);
        assert_eq!(
            plan_move(&rows, &placed, "d", "a", true),
            Some(Keys::from([("d".into(), "a1".into())]))
        );
        assert_eq!(
            plan_move(&rows, &placed, "b", "d", true),
            Some(Keys::from([
                ("c".into(), "a1".into()),
                ("d".into(), "a2".into()),
                ("b".into(), "a3".into())
            ]))
        );
        assert_eq!(
            plan_move(&rows, &placed, "d", "a", false),
            Some(Keys::from([("d".into(), "Zz".into())]))
        );
        assert_eq!(plan_move(&rows, &placed, "d", "d", false), None);
    }
}
