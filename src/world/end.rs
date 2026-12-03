//! End arrival geometry observed on the original server.
use super::{
    BlockPos, Updates, World,
    interaction::{Change, Effects},
};
use crate::{inventory::PlayerState, play::Pose};
use anyhow::Result;
pub(super) const ARRIVAL: [i32; 3] = [100, 50, 0];
impl World {
    pub(crate) fn prepare_end_arrival(
        &mut self,
        name: &str,
        inv: &PlayerState,
    ) -> Result<(Pose, Updates)> {
        let [x, y, z] = ARRIVAL;
        let pose = Pose {
            pos: ARRIVAL.map(f64::from),
            look: [90., 0.],
        };
        let mut changes = vec![];
        for dx in -2..=2 {
            for dz in -2..=2 {
                for dy in -2..=1 {
                    let p = BlockPos {
                        x: x + dx,
                        y: (y + dy) as u8,
                        z: z + dz,
                    };
                    self.load(p.column())?;
                    let id = if dy == -2 { 49 } else { 0 };
                    if self.block(p) != (u16::from(id), 0) {
                        changes.push(Change::new(p, id, 0));
                    }
                }
            }
        }
        let updates = if changes.is_empty() {
            self.save_player(name, &pose, inv)?;
            Updates::default()
        } else {
            let mut effects = Effects::default();
            effects.player = Some((name, Self::player_bytes(&pose, inv)?));
            self.commit_blocks(&changes, effects)?
        };
        Ok((pose, updates))
    }
    pub(crate) fn touches_end_portal(&self, pos: [f64; 3]) -> bool {
        let [x, y, z] = pos;
        if !(0.0..256.).contains(&y) {
            return false;
        }
        // Any overlap between the player's feet and the surface can trigger entry.
        for dx in [-0.29, 0.29] {
            for dz in [-0.29, 0.29] {
                let p = BlockPos {
                    x: (x + dx).floor() as i32,
                    y: y.floor() as u8,
                    z: (z + dz).floor() as i32,
                };
                if self.block(p).0 == 119 {
                    return true;
                }
            }
        }
        false
    }
}
