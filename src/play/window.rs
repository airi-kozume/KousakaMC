use super::{Game, Pose};
use crate::{
    inventory::{Click, PlayerState, window_items},
    protocol::put_string,
    world::{BlockPos, Container},
};
use anyhow::Result;

pub(super) struct ContainerWindow {
    pub id: u8,
    pub container: Container,
}
impl ContainerWindow {
    pub fn near(&self, p: BlockPos) -> bool {
        self.container
            .positions()
            .iter()
            .any(|q| (p.x - q.x).abs() <= 2 && (p.z - q.z).abs() <= 2 && p.y.abs_diff(q.y) <= 2)
    }
    pub fn usable(&self, pose: &Pose) -> bool {
        self.container.positions().iter().any(|&q| pose.reaches(q))
    }
    pub fn header(&self) -> Vec<u8> {
        let (kind, title) = match &self.container {
            Container::Dispenser(_) => (3, "container.dispenser"),
            Container::Furnace(_) => (2, "container.furnace"),
            Container::Brewing(_) => (5, "container.brewing"),
            Container::Workbench(_) => (1, "Crafting"),
            Container::Enchant(_) => (4, "Enchanting"),
            Container::Chest(halves) if halves.len() == 2 => (0, "Large chest"),
            Container::Chest(_) => (0, "Chest"),
        };
        let mut p = vec![0x64, self.id, kind];
        put_string(&mut p, title);
        p.push(if kind == 4 {
            9
        } else {
            (self.container.slots_per_block() * self.container.positions().len()) as u8
        });
        p
    }
    pub async fn snapshot(&self, game: &Game, inventory: &PlayerState) -> Result<Option<Vec<u8>>> {
        let world = game.world.clone();
        let container = self.container.clone();
        let id = self.id;
        let state = tokio::task::spawn_blocking(move || {
            let mut w = world.lock().unwrap();
            let slots = w.container_items(&container)?;
            let properties = match container {
                Container::Furnace(p) => w.furnace_progress(p).map(Vec::from),
                Container::Brewing(p) => Some(vec![w.brew_time(p)]),
                _ => None,
            };
            Ok::<_, anyhow::Error>((slots, properties))
        })
        .await??;
        Ok(state.0.map(|mut slots| {
            if matches!(self.container, Container::Workbench(_)) {
                slots = inventory.bench_contents();
            } else {
                if matches!(self.container, Container::Enchant(_)) {
                    slots.push(inventory.enchant_item.clone());
                }
                slots.extend_from_slice(&inventory.slots[9..]);
            }
            let mut packet = window_items(id, &slots);
            let properties = if matches!(self.container, Container::Enchant(_)) {
                Some(inventory.enchant_costs.to_vec())
            } else {
                state.1
            };
            if let Some(properties) = properties {
                append_properties(&mut packet, id, &properties);
            }
            packet
        }))
    }
    pub async fn click(
        &self,
        game: &Game,
        name: &str,
        pose: Pose,
        inventory: &mut PlayerState,
        click: Click,
        actor: i32,
    ) -> Result<Option<(bool, Vec<u8>)>> {
        let world = game.world.clone();
        let container = self.container.clone();
        let key = name.to_ascii_lowercase();
        let mut state = inventory.clone();
        let notify = game.containers.clone();
        let events = game.events.clone();
        let (state, result) = tokio::task::spawn_blocking(move || {
            let mut world = world.lock().unwrap();
            let old = if let Container::Brewing(p) = container {
                Some((p, world.block(p)))
            } else {
                None
            };
            let result = world.container_click(&container, &mut state, &click, &key, &pose)?;
            if let Some((p, before)) = old {
                let after = world.block(p);
                if after.0 == 117 && after != before {
                    world.revision += 1;
                    let _ = events.send(super::Event {
                        exclude: None,
                        only: None,
                        column: Some((p.column(), world.revision)),
                        data: p.packet(117, after.1).into(),
                    });
                }
            }
            if !matches!(container, Container::Workbench(_) | Container::Enchant(_))
                && result.as_ref().is_some_and(|r| r.0)
            {
                let _ = notify.send((container.positions()[0], Some(actor)));
            }
            Ok::<_, anyhow::Error>((state, result))
        })
        .await??;
        *inventory = state;
        Ok(result.map(|(accepted, slots)| {
            let mut packet = window_items(self.id, &slots);
            if matches!(self.container, Container::Enchant(_)) {
                append_properties(&mut packet, self.id, &inventory.enchant_costs);
            }
            (accepted, packet)
        }))
    }
}

fn append_properties(out: &mut Vec<u8>, window: u8, properties: &[i16]) {
    for (key, value) in properties.iter().enumerate() {
        out.extend([0x69, window]);
        out.extend((key as i16).to_be_bytes());
        out.extend(value.to_be_bytes());
    }
}
