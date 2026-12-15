use anyhow::{Result, ensure};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub async fn string(r: &mut (impl AsyncRead + Unpin), max: usize) -> Result<String> {
    let len = r.read_u16().await? as usize;
    ensure!(len <= max, "String too long");
    let mut bytes = vec![0; len * 2];
    r.read_exact(&mut bytes).await?;
    let units = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .copied()
        .map(u16::from_be_bytes)
        .collect::<Vec<_>>();
    Ok(String::from_utf16(&units)?)
}

pub fn put_string(bytes: &mut Vec<u8>, value: &str) {
    let n = i16::try_from(value.encode_utf16().count()).expect("bounded outbound string");
    bytes.extend(n.to_be_bytes());
    for unit in value.encode_utf16() {
        bytes.extend(unit.to_be_bytes());
    }
}

pub fn message(id: u8, value: &str) -> Vec<u8> {
    let mut out = vec![id];
    put_string(&mut out, value);
    out
}

pub fn velocity(entity: i32, motion: [f64; 3]) -> Vec<u8> {
    let mut out = vec![0x1c];
    out.extend(entity.to_be_bytes());
    for speed in motion {
        out.extend(((speed.clamp(-3.9, 3.9) * 8000.) as i16).to_be_bytes());
    }
    out
}

pub fn abilities(creative: bool, flying: bool) -> [u8; 5] {
    let allowed = u8::from(creative);
    [
        0xca,
        allowed,
        u8::from(creative && flying),
        allowed,
        allowed,
    ]
}

// The original sends both ability resets immediately before the respawn header.
pub fn respawn_abilities(out: &mut Vec<u8>, creative: bool) {
    let reset = abilities(creative, false);
    out.extend(reset);
    out.extend(reset);
}

pub fn login(
    entity: i32,
    max: u8,
    creative: bool,
    level_type: &str,
    dimension: crate::world::Dimension,
    difficulty: u8,
) -> Vec<u8> {
    let mut out = vec![1];
    out.extend(entity.to_be_bytes());
    put_string(&mut out, "");
    put_string(&mut out, level_type);
    out.extend(i32::from(creative).to_be_bytes());
    out.extend((dimension as i32).to_be_bytes());
    out.extend([difficulty, 0, max]);
    out
}

pub async fn send(w: &mut (impl AsyncWrite + Unpin), packet: &[u8]) -> Result<()> {
    tokio::time::timeout(std::time::Duration::from_secs(5), w.write_all(packet)).await??;
    Ok(())
}

pub(crate) fn animation(entity: i32, action: u8) -> Vec<u8> {
    let mut out = vec![0x12];
    out.extend(entity.to_be_bytes());
    out.push(action);
    out
}

pub(crate) fn flags_packet(actor: i32, flags: u8) -> Vec<u8> {
    let mut packet = vec![0x28];
    packet.extend(actor.to_be_bytes());
    packet.extend([0, flags, 0x7f]);
    packet
}

pub(crate) fn world_effect(p: crate::world::BlockPos, kind: i32, data: i32) -> Vec<u8> {
    let mut packet = vec![0x3d];
    packet.extend(kind.to_be_bytes());
    packet.extend(p.x.to_be_bytes());
    packet.push(p.y);
    packet.extend(p.z.to_be_bytes());
    packet.extend(data.to_be_bytes());
    packet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn strings_count_utf16_units() {
        let packet = message(2, "A🌙");
        assert_eq!(packet, [2, 0, 3, 0, 65, 0xd8, 0x3c, 0xdf, 0x19]);
        assert_eq!(string(&mut &packet[1..], 3).await.unwrap(), "A🌙");
        for bytes in [&[255, 255][..], &[0, 1, 0xd8, 0], &[0, 2, 0]] {
            assert!(string(&mut &*bytes, 16).await.is_err());
        }
    }
}
