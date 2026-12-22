//! Binary property lists (`bplist00`), which AirPlay bodies are written in:
//! enough of the format to write requests and read answers.

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Real(f64),
    String(String),
    Data(Vec<u8>),
    Array(Vec<Value>),
    Dict(Vec<(String, Value)>),
}

impl Value {
    pub fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Dict(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn number(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Real(r) => Some(*r),
            Value::Bool(b) => Some(*b as u8 as f64),
            _ => None,
        }
    }
}

pub fn dict(entries: Vec<(&str, Value)>) -> Value {
    Value::Dict(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

// ---- writing ----

fn flatten(value: &Value, objects: &mut Vec<Vec<u8>>, width: usize) -> u64 {
    let index = objects.len();
    objects.push(Vec::new());
    let mut out = Vec::new();
    let refs = |ids: &[u64], out: &mut Vec<u8>| {
        for id in ids {
            out.extend_from_slice(&id.to_be_bytes()[8 - width..]);
        }
    };
    match value {
        Value::Bool(b) => out.push(if *b { 0x09 } else { 0x08 }),
        Value::Int(i) => {
            out.push(0x13);
            out.extend_from_slice(&i.to_be_bytes());
        }
        Value::Real(r) => {
            out.push(0x23);
            out.extend_from_slice(&r.to_be_bytes());
        }
        Value::String(s) if s.is_ascii() => {
            marker(&mut out, 0x5, s.len());
            out.extend_from_slice(s.as_bytes());
        }
        Value::String(s) => {
            let units: Vec<u16> = s.encode_utf16().collect();
            marker(&mut out, 0x6, units.len());
            for u in units {
                out.extend_from_slice(&u.to_be_bytes());
            }
        }
        Value::Data(d) => {
            marker(&mut out, 0x4, d.len());
            out.extend_from_slice(d);
        }
        Value::Array(items) => {
            let ids: Vec<u64> = items.iter().map(|v| flatten(v, objects, width)).collect();
            marker(&mut out, 0xa, ids.len());
            refs(&ids, &mut out);
        }
        Value::Dict(entries) => {
            let keys: Vec<u64> = entries
                .iter()
                .map(|(k, _)| flatten(&Value::String(k.clone()), objects, width))
                .collect();
            let values: Vec<u64> = entries
                .iter()
                .map(|(_, v)| flatten(v, objects, width))
                .collect();
            marker(&mut out, 0xd, keys.len());
            refs(&keys, &mut out);
            refs(&values, &mut out);
        }
    }
    objects[index] = out;
    index as u64
}

fn marker(out: &mut Vec<u8>, kind: u8, count: usize) {
    if count < 15 {
        out.push(kind << 4 | count as u8);
    } else {
        out.push(kind << 4 | 0xf);
        out.push(0x13);
        out.extend_from_slice(&(count as u64).to_be_bytes());
    }
}

fn count(value: &Value) -> usize {
    1 + match value {
        Value::Array(items) => items.iter().map(count).sum(),
        Value::Dict(entries) => entries.iter().map(|(_, v)| 1 + count(v)).sum(),
        _ => 0,
    }
}

pub fn write(value: &Value) -> Vec<u8> {
    let total = count(value);
    let width = if total < 256 {
        1
    } else if total < 65536 {
        2
    } else {
        4
    };
    let mut objects = Vec::new();
    flatten(value, &mut objects, width);
    let mut out = b"bplist00".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for o in &objects {
        offsets.push(out.len() as u64);
        out.extend_from_slice(o);
    }
    let table = out.len() as u64;
    let offset_width = if table < 256 {
        1
    } else if table < 65536 {
        2
    } else if table < 1 << 32 {
        4
    } else {
        8
    };
    for o in offsets {
        out.extend_from_slice(&o.to_be_bytes()[8 - offset_width..]);
    }
    out.extend_from_slice(&[0; 6]);
    out.push(offset_width as u8);
    out.push(width as u8);
    out.extend_from_slice(&(objects.len() as u64).to_be_bytes());
    out.extend_from_slice(&0u64.to_be_bytes());
    out.extend_from_slice(&table.to_be_bytes());
    out
}

// ---- reading ----

struct Reader<'a> {
    data: &'a [u8],
    offsets: Vec<usize>,
    width: usize,
    /// Objects still allowed: shared references could otherwise unfold a
    /// small list into billions of values.
    budget: std::cell::Cell<usize>,
}

/// Most objects one list may unfold into.
const MOST_OBJECTS: usize = 100_000;

fn uint(b: &[u8]) -> u64 {
    b.iter().fold(0, |n, &x| n << 8 | x as u64)
}

/// [b] as a count or position: none when it is wider than 8 bytes or does
/// not fit this platform's `usize` (32-bit phones), rather than cut short.
fn index(b: &[u8]) -> Option<usize> {
    if b.len() > 8 {
        return None;
    }
    usize::try_from(uint(b)).ok()
}

impl Reader<'_> {
    /// [n] bytes from [at], or none when they run past the data.
    fn span(&self, at: usize, n: usize) -> Option<&[u8]> {
        self.data.get(at..at.checked_add(n)?)
    }

    fn length(&self, at: usize, low: u8) -> Option<(usize, usize)> {
        if low != 0xf {
            return Some((low as usize, at.checked_add(1)?));
        }
        let size = 1usize << (self.data.get(at.checked_add(1)?)? & 0xf);
        let from = at.checked_add(2)?;
        Some((index(self.span(from, size)?)?, from.checked_add(size)?))
    }

    fn refs(&self, at: usize, n: usize) -> Option<Vec<usize>> {
        (0..n)
            .map(|i| {
                let from = i.checked_mul(self.width)?.checked_add(at)?;
                self.span(from, self.width).and_then(index)
            })
            .collect()
    }

    fn object(&self, id: usize, depth: u8) -> Option<Value> {
        if depth > 32 || self.budget.get() == 0 {
            return None;
        }
        self.budget.set(self.budget.get() - 1);
        let at = *self.offsets.get(id)?;
        let byte = *self.data.get(at)?;
        let (kind, low) = (byte >> 4, byte & 0xf);
        Some(match kind {
            0x0 => match low {
                0x8 => Value::Bool(false),
                0x9 => Value::Bool(true),
                _ => Value::Int(0),
            },
            0x1 => {
                let size = 1usize << low;
                let b = self.span(at.checked_add(1)?, size)?;
                Value::Int(if size == 8 {
                    i64::from_be_bytes(b.try_into().ok()?)
                } else {
                    uint(b) as i64
                })
            }
            0x2 => match low {
                2 => Value::Real(f32::from_be_bytes(
                    self.span(at.checked_add(1)?, 4)?.try_into().ok()?,
                ) as f64),
                _ => Value::Real(f64::from_be_bytes(
                    self.span(at.checked_add(1)?, 8)?.try_into().ok()?,
                )),
            },
            0x3 => Value::Real(f64::from_be_bytes(
                self.span(at.checked_add(1)?, 8)?.try_into().ok()?,
            )),
            0x4 => {
                let (n, from) = self.length(at, low)?;
                Value::Data(self.span(from, n)?.to_vec())
            }
            0x5 => {
                let (n, from) = self.length(at, low)?;
                Value::String(String::from_utf8_lossy(self.span(from, n)?).into_owned())
            }
            0x6 => {
                let (n, from) = self.length(at, low)?;
                let units: Vec<u16> = self
                    .data
                    .get(from..from.checked_add(n.checked_mul(2)?)?)?
                    .chunks(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect();
                Value::String(String::from_utf16_lossy(&units))
            }
            0x8 => Value::Int(uint(self.span(at.checked_add(1)?, low as usize + 1)?) as i64),
            0xa | 0xc => {
                let (n, from) = self.length(at, low)?;
                Value::Array(
                    self.refs(from, n)?
                        .into_iter()
                        .map(|r| self.object(r, depth + 1))
                        .collect::<Option<_>>()?,
                )
            }
            0xd => {
                let (n, from) = self.length(at, low)?;
                let keys = self.refs(from, n)?;
                let values = self.refs(from.checked_add(n.checked_mul(self.width)?)?, n)?;
                let mut entries = Vec::with_capacity(n.min(self.budget.get()));
                for (k, v) in keys.into_iter().zip(values) {
                    let Value::String(key) = self.object(k, depth + 1)? else {
                        return None;
                    };
                    entries.push((key, self.object(v, depth + 1)?));
                }
                Value::Dict(entries)
            }
            _ => return None,
        })
    }
}

pub fn read(data: &[u8]) -> Option<Value> {
    if !data.starts_with(b"bplist00") || data.len() < 40 {
        return None;
    }
    let trailer = &data[data.len() - 32..];
    let offset_width = trailer[6] as usize;
    let width = trailer[7] as usize;
    let objects = index(&trailer[8..16])?;
    let top = index(&trailer[16..24])?;
    let table = index(&trailer[24..32])?;
    if !(1..=8).contains(&offset_width) || !(1..=8).contains(&width) || objects > data.len() {
        return None;
    }
    let offsets = (0..objects)
        .map(|i| {
            let from = i.checked_mul(offset_width)?.checked_add(table)?;
            data.get(from..from.checked_add(offset_width)?)
                .and_then(index)
        })
        .collect::<Option<Vec<_>>>()?;
    Reader {
        data,
        offsets,
        width,
        budget: std::cell::Cell::new(MOST_OBJECTS),
    }
    .object(top, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_what_it_reads() {
        let value = dict(vec![
            (
                "Content-Location",
                Value::String("http://192.168.1.2:4000/x.m3u8".into()),
            ),
            ("Start-Position-Seconds", Value::Real(12.5)),
            ("rate", Value::Real(1.0)),
            ("isMultiSelectAirPlay", Value::Bool(true)),
            ("timingPort", Value::Int(7011)),
            ("name", Value::String("Wohnzimmer – 客厅".into())),
            (
                "value",
                dict(vec![("flags", Value::Int(0)), ("epoch", Value::Int(-1))]),
            ),
            ("list", Value::Array(vec![Value::Data(vec![1, 2, 3]); 20])),
        ]);
        let data = write(&value);
        assert!(data.starts_with(b"bplist00"));
        assert_eq!(read(&data), Some(value));
    }

    /// Written by Python's plistlib: {"duration": 120.5, "position": 3,
    /// "rate": 1.0, "readyToPlay": True, "loadedTimeRanges": [{"start": 0.0}]}.
    #[test]
    fn reads_another_writer() {
        let data = include_bytes!("plist_sample.bin");
        let value = read(data).expect("read");
        assert_eq!(value.get("duration").and_then(Value::number), Some(120.5));
        assert_eq!(value.get("position").and_then(Value::number), Some(3.0));
        assert_eq!(value.get("readyToPlay"), Some(&Value::Bool(true)));
        assert!(matches!(value.get("loadedTimeRanges"), Some(Value::Array(a)) if a.len() == 1));
    }

    #[test]
    fn offsets_past_the_end_are_refused() {
        assert_eq!(
            read(&[
                98, 112, 108, 105, 115, 116, 48, 48, 93, 125, 125, 125, 125, 125, 44, 125, 0, 0, 0,
                0, 0, 0, 0, 10, 32, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255
            ]),
            None
        );
    }

    #[test]
    fn shared_references_cannot_unfold_without_end() {
        // Each array holds its successor twice: 2^32 values if unfolded.
        let mut objects: Vec<Vec<u8>> = (0..32u8).map(|i| vec![0xa2, i + 1, i + 1]).collect();
        objects.push(vec![0x09]);
        let mut data = b"bplist00".to_vec();
        let mut offsets = Vec::new();
        for object in &objects {
            offsets.push(data.len() as u8);
            data.extend_from_slice(object);
        }
        let table = data.len() as u64;
        data.extend_from_slice(&offsets);
        let mut trailer = vec![0u8; 6];
        trailer.extend_from_slice(&[1, 1]);
        trailer.extend_from_slice(&(objects.len() as u64).to_be_bytes());
        trailer.extend_from_slice(&0u64.to_be_bytes());
        trailer.extend_from_slice(&table.to_be_bytes());
        data.extend_from_slice(&trailer);
        assert_eq!(read(&data), None);
    }
}
