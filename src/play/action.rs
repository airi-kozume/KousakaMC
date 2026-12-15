use crate::{
    inventory::{Click, Item, read_item},
    protocol::string,
    world::BlockPos,
};
use anyhow::{Result, ensure};
use tokio::io::{AsyncRead, AsyncReadExt};
pub(super) enum Action {
    Echo(i32),
    Attack(i32),
    UseEntity(i32),
    Chat(String),
    Move(Option<[f64; 3]>, Option<[f32; 2]>, bool),
    Steer([f64; 2], Option<[f32; 2]>),
    Dig(u8, BlockPos, u8),
    Place(BlockPos, u8),
    Select(i16),
    Creative(i16, Option<Item>),
    InventoryClick(Click),
    Enchant(u8, u8),
    Acknowledge(u8, i16, bool),
    Sign(BlockPos, [String; 4]),
    Respawn,
    LeaveBed,
    MovementFlag(u8, bool),
    Flight(bool),
    Swing,
    Close(u8),
    Exit,
    Ignore,
}
async fn block_pos(r: &mut (impl AsyncRead + Unpin)) -> Result<BlockPos> {
    Ok(BlockPos {
        x: r.read_i32().await?,
        y: r.read_u8().await?,
        z: r.read_i32().await?,
    })
}
pub(super) async fn action(r: &mut (impl AsyncRead + Unpin)) -> Result<Action> {
    let id = r.read_u8().await?;
    Ok(match id {
        0 => Action::Echo(r.read_i32().await?),
        7 => {
            let _sender = r.read_i32().await?;
            let target = r.read_i32().await?;
            match r.read_u8().await? {
                1 => Action::Attack(target),
                0 => Action::UseEntity(target),
                _ => Action::Ignore,
            }
        }
        3 => Action::Chat(string(r, 100).await?),
        9 => {
            r.read_exact(&mut [0; 8]).await?;
            string(r, 16).await?;
            Action::Respawn
        }
        0x82 => {
            let x = r.read_i32().await?;
            let y = u8::try_from(r.read_i16().await?)?;
            let z = r.read_i32().await?;
            let lines = [
                string(r, 15).await?,
                string(r, 15).await?,
                string(r, 15).await?,
                string(r, 15).await?,
            ];
            Action::Sign(BlockPos { x, y, z }, lines)
        }
        0x0a..=0x0d => {
            let mut steering = None;
            let pos = if matches!(id, 0x0b | 0x0d) {
                let x = r.read_f64().await?;
                let y = r.read_f64().await?;
                let stance = r.read_f64().await?;
                let z = r.read_f64().await?;
                ensure!(stance.is_finite(), "Invalid stance");
                if y == -999. && stance == -999. {
                    steering = Some([x, z]);
                }
                Some([x, y, z])
            } else {
                None
            };
            let look = if matches!(id, 0x0c | 0x0d) {
                Some([r.read_f32().await?, r.read_f32().await?])
            } else {
                None
            };
            let grounded = r.read_u8().await? != 0;
            if let Some(input) = steering {
                Action::Steer(input, look)
            } else {
                Action::Move(pos, look, grounded)
            }
        }
        0x0e => {
            let status = r.read_u8().await?;
            let pos = block_pos(r).await?;
            let face = r.read_u8().await?;
            Action::Dig(status, pos, face)
        }
        0x0f => {
            let pos = block_pos(r).await?;
            let face = r.read_u8().await?;
            read_item(r).await?;
            Action::Place(pos, face)
        }
        0x13 => {
            let _entity = r.read_i32().await?;
            match r.read_u8().await? {
                1 => Action::MovementFlag(2, true),
                2 => Action::MovementFlag(2, false),
                3 => Action::LeaveBed,
                4 => Action::MovementFlag(8, true),
                5 => Action::MovementFlag(8, false),
                _ => Action::Ignore,
            }
        }
        0x10 => Action::Select(r.read_i16().await?),
        0x6b => {
            let slot = r.read_i16().await?;
            Action::Creative(slot, read_item(r).await?)
        }
        0x6c => Action::Enchant(r.read_u8().await?, r.read_u8().await?),
        0x65 => Action::Close(r.read_u8().await?),
        0x66 => {
            let window = r.read_u8().await?;
            let slot = r.read_i16().await?;
            let right = r.read_u8().await?;
            let seq = r.read_i16().await?;
            let shift = r.read_u8().await? != 0;
            let predicted = read_item(r).await?;
            Action::InventoryClick(Click {
                window,
                slot,
                right,
                seq,
                shift,
                predicted,
            })
        }
        0x6a => Action::Acknowledge(
            r.read_u8().await?,
            r.read_i16().await?,
            r.read_u8().await? != 0,
        ),
        0xfa => {
            string(r, 20).await?;
            let len = r.read_i16().await?;
            ensure!(len >= 0, "Invalid payload length");
            r.read_exact(&mut vec![0; len as usize]).await?;
            Action::Ignore
        }
        0xff => {
            string(r, 256).await?;
            Action::Exit
        }
        0x12 => {
            let _sender = r.read_i32().await?;
            match r.read_u8().await? {
                1 => Action::Swing,
                _ => Action::Ignore,
            }
        }
        0xca => {
            let mut flags = [0; 4];
            r.read_exact(&mut flags).await?;
            // Invulnerability, permission to fly and Creative are server-owned.
            Action::Flight(flags[1] != 0)
        }
        _ => anyhow::bail!("Unsupported play packet {id:#04x}"),
    })
}
