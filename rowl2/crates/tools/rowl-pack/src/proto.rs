//! The little of Protocol Buffers that an Android App Bundle needs.

/// A field that is a text, bytes or another message.
pub(crate) fn field(number: u32, data: &[u8]) -> Vec<u8> {
    let mut out = varint(u64::from(number) << 3 | 2);
    out.extend(varint(data.len() as u64));
    out.extend(data);
    out
}

/// A field that is a number.
pub(crate) fn count(number: u32, value: u64) -> Vec<u8> {
    let mut out = varint(u64::from(number) << 3);
    out.extend(varint(value));
    out
}

fn varint(mut value: u64) -> Vec<u8> {
    let mut out = Vec::new();
    while value > 0x7f {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
    out
}

fn take_varint(data: &mut &[u8]) -> Option<u64> {
    let mut value = 0;
    for turn in 0..10 {
        let (byte, rest) = data.split_first()?;
        *data = rest;
        value |= u64::from(byte & 0x7f) << (7 * turn);
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

/// One field of a message.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Field<'a> {
    pub(crate) number: u32,
    /// What it holds, if that is no number.
    pub(crate) data: Option<&'a [u8]>,
    /// All of it as it was written.
    pub(crate) whole: &'a [u8],
}

/// The fields of a message in their order. `None` if it is no message.
pub(crate) fn fields(mut message: &[u8]) -> Option<Vec<Field<'_>>> {
    let mut all = Vec::new();
    while !message.is_empty() {
        let start = message;
        let head = take_varint(&mut message)?;
        let mut data = None;
        let size = match head & 7 {
            0 => {
                take_varint(&mut message)?;
                0
            }
            1 => 8,
            2 => usize::try_from(take_varint(&mut message)?).ok()?,
            5 => 4,
            _ => return None,
        };
        let (part, rest) = message.split_at_checked(size)?;
        if head & 7 == 2 {
            data = Some(part);
        }
        message = rest;
        all.push(Field {
            number: u32::try_from(head >> 3).ok()?,
            data,
            whole: &start[..start.len() - message.len()],
        });
    }
    Some(all)
}

/// The text in a field of a message.
pub(crate) fn text(message: &[Field<'_>], number: u32) -> Option<String> {
    let found = message.iter().find(|field| field.number == number)?;
    String::from_utf8(found.data?.to_vec()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_is_read_as_it_was_written() {
        let long = "ş".repeat(100);
        // The third is a number of eight bytes, and the fourth one of four.
        let parts = [
            count(1, 300),
            field(20, long.as_bytes()),
            vec![0x19, 1, 2, 3, 4, 5, 6, 7, 8],
            vec![0x25, 1, 2, 3, 4],
        ];
        let message = parts.concat();
        let read = fields(&message).unwrap();
        assert_eq!(parts[0], [8, 0xac, 2]);
        assert_eq!(
            read.iter().map(|one| one.number).collect::<Vec<_>>(),
            [1, 20, 3, 4]
        );
        assert!(read.iter().zip(&parts).all(|(one, part)| one.whole == part));
        assert_eq!(text(&read, 20).unwrap(), long);
        assert_eq!(text(&read, 1), None);
        assert_eq!(text(&read, 2), None);
        for end in 1..message.len() {
            // It ends in the middle of a field, or between two of them.
            let ends = [3, 3 + parts[1].len(), 3 + parts[1].len() + 9];
            assert_eq!(
                fields(&message[..end]).is_some(),
                ends.contains(&end),
                "{end}"
            );
        }
        for bad in [
            &[0x0b][..],
            &[0xff; 12],
            &[0x12, 0xff, 0xff, 0xff, 0xff, 0x0f],
        ] {
            assert!(fields(bad).is_none());
        }
    }
}
