use super::{Game, Pose};
use crate::{
    inventory::{Click, Inventory, window_items},
    protocol::put_string,
    world::BlockPos,
};
use anyhow::Result;

pub(super) struct ChestWindow {
    pub id: u8,
    pub halves: Vec<BlockPos>,
}
impl ChestWindow {
    pub fn near(&self, p: BlockPos) -> bool {
        self.halves
            .iter()
            .any(|q| (p.x - q.x).abs() <= 2 && (p.z - q.z).abs() <= 2 && p.y.abs_diff(q.y) <= 2)
    }
    pub fn usable(&self, pose: &Pose) -> bool {
        self.halves.iter().any(|&q| pose.reaches(q))
    }
    pub fn header(&self) -> Vec<u8> {
        let mut p = vec![0x64, self.id, 0];
        put_string(
            &mut p,
            if self.halves.len() == 1 {
                "Chest"
            } else {
                "Large chest"
            },
        );
        p.push((self.halves.len() * 27) as u8);
        p
    }
    pub async fn snapshot(&self, game: &Game, inventory: &Inventory) -> Result<Option<Vec<u8>>> {
        let world = game.world.clone();
        let chest = self.halves.clone();
        let slots = tokio::task::spawn_blocking(move || world.lock().unwrap().chest_items(&chest))
            .await??;
        Ok(slots.map(|mut s| {
            s.extend_from_slice(&inventory.slots[9..]);
            window_items(self.id, &s)
        }))
    }
    pub async fn click(
        &self,
        game: &Game,
        name: &str,
        pose: Pose,
        inventory: &mut Inventory,
        click: Click,
        actor: i32,
    ) -> Result<Option<(bool, Vec<u8>)>> {
        let world = game.world.clone();
        let chest = self.halves.clone();
        let key = name.to_ascii_lowercase();
        let mut state = inventory.clone();
        let notify = game.chests.clone();
        let (state, result) = tokio::task::spawn_blocking(move || {
            let result = world
                .lock()
                .unwrap()
                .chest_click(&chest, &mut state, &click, &key, &pose)?;
            if result.as_ref().is_some_and(|r| r.0) {
                let _ = notify.send((chest[0], Some(actor)));
            }
            Ok::<_, anyhow::Error>((state, result))
        })
        .await??;
        *inventory = state;
        Ok(result.map(|(accepted, slots)| (accepted, window_items(self.id, &slots))))
    }
}
