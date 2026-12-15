//! First-pass species decisions and movement through the loaded world.
use super::{
    BlockPos, Mob, MobPlayer, World,
    combat::{cell, column, distance},
};

pub(super) enum Action {
    Melee(i32, i16),
    Shoot([f64; 3], u8),
    Swell,
    StrikeMob(i32, i16),
    Besiege(BlockPos),
    Pass(super::Passage),
}
pub(super) struct Decision {
    pub pos: [f64; 3],
    pub yaw: f32,
    pub action: Option<Action>,
    pub gaze: Option<String>,
    pub watch: Option<(i32, [f64; 3])>,
}

impl World {
    pub(super) fn mob_in_flame(&self, mob: &Mob) -> bool {
        let [x, y, z] = mob.pos;
        let [w, h, d] = mob.half_size();
        for bx in (x - w + 0.001).floor() as i32..=(x + w - 0.001).floor() as i32 {
            for bz in (z - d + 0.001).floor() as i32..=(z + d - 0.001).floor() as i32 {
                for by in (y + 0.001).floor().max(0.) as i32
                    ..=(y + 2. * h - 0.001).floor().min(255.) as i32
                {
                    if self
                        .block(BlockPos {
                            x: bx,
                            y: by as u8,
                            z: bz,
                        })
                        .0
                        == 51
                    {
                        return true;
                    }
                }
            }
        }
        false
    }
    pub(super) fn can_stand(&self, mob: &Mob, x: f64, y: f64, z: f64) -> bool {
        self.clear_step(mob, [x, y, z], [x, y, z])
    }

    fn clear_step(&self, mob: &Mob, from: [f64; 3], [x, y, z]: [f64; 3]) -> bool {
        if !(1.0..254.).contains(&y) {
            return false;
        }
        let [w, h, _] = mob.half_size();
        // A villager can straddle the edge of a single step. Keep full
        // footprint support for standing checks, pets and other walkers.
        let straddling = mob.kind == 120 && (from[0] != x || from[2] != z);
        let mut supported = false;
        // A face exactly at the next cell boundary occupies no area in that cell.
        for cx in (x - w + 1e-9).floor() as i32..=(x + w - 1e-9).floor() as i32 {
            for cz in (z - w + 1e-9).floor() as i32..=(z + w - 1e-9).floor() as i32 {
                let feet = BlockPos {
                    x: cx,
                    y: y.floor() as u8,
                    z: cz,
                };
                if !self.contains(feet) {
                    return false;
                }
                let overlaps_footprint = |lo: [f64; 3], hi: [f64; 3]| {
                    x + w > lo[0] && x - w < hi[0] && z + w > lo[2] && z - w < hi[2]
                };
                let floor = feet.adjacent(0).unwrap();
                if self.any_collision_box(floor, |lo, hi| overlaps_footprint(lo, hi) && hi[1] == y)
                {
                    supported = true;
                } else if !straddling
                    || self
                        .any_collision_box(floor, |lo, hi| overlaps_footprint(lo, hi) && hi[1] > y)
                    || !floor.adjacent(0).is_some_and(|below| {
                        self.any_collision_box(below, |lo, hi| {
                            overlaps_footprint(lo, hi) && hi[1] == y - 1.
                        })
                    })
                {
                    return false;
                }
                for cy in feet.y..=(y + 2. * h).floor() as u8 {
                    let block = BlockPos { y: cy, ..feet };
                    if self.any_collision_box(block, |lo, hi| {
                        if !overlaps_footprint(lo, hi) || y >= hi[1] || y + 2. * h <= lo[1] {
                            return false;
                        }
                        // A plate can release while the closing door still
                        // overlaps the mob. A level step may only reduce that
                        // overlap. Entry and stationary spawn checks stay solid.
                        if from[1] == y && matches!(self.block(block).0, 64 | 71) {
                            let depth = |x: f64, z: f64| {
                                (x + w - lo[0])
                                    .min(hi[0] + w - x)
                                    .min(z + w - lo[2])
                                    .min(hi[2] + w - z)
                            };
                            return depth(x, z) >= depth(from[0], from[2]);
                        }
                        true
                    }) {
                        return false;
                    }
                }
            }
        }
        supported
    }

    pub(super) fn in_sun(&self, m: &Mob, day: i64) -> bool {
        let time = day.rem_euclid(24000);
        if self.dimension != crate::world::Dimension::Overworld || (12000..=23500).contains(&time) {
            return false;
        }
        let [x, y, z] = m.pos;
        let i = (x.floor() as i32).rem_euclid(16) + 16 * (z.floor() as i32).rem_euclid(16);
        self.columns
            .get(&column(m.pos))
            .is_some_and(|c| y + 0.5 >= f64::from(c.level.height_map[i as usize]))
    }
    pub(super) fn sees(&self, from: &Mob, to: [f64; 3]) -> bool {
        let mut eye = from.pos;
        eye[1] += from.half_size()[1] * 1.7;
        self.clear_ray(eye, [to[0], to[1] + 1.3, to[2]])
    }
    pub(super) fn teleport_destination(&self, m: &Mob) -> Option<[f64; 3]> {
        let bits = getrandom::u32().ok()?;
        let angle = f64::from(bits) * std::f64::consts::TAU / f64::from(u32::MAX);
        for i in 0..16 {
            let heading = angle + f64::from(i) * 2.4;
            let radius = 4. + f64::from(i % 8);
            let x = (m.pos[0] + radius * heading.cos()).floor() + 0.5;
            let z = (m.pos[2] + radius * heading.sin()).floor() + 0.5;
            for offset in [0., -1., 1., -2., 2.] {
                let y = m.pos[1].floor() + offset;
                let feet = BlockPos {
                    x: x.floor() as i32,
                    y: y as u8,
                    z: z.floor() as i32,
                };
                if self.block(feet).0 == 0 && self.can_stand(m, x, y, z) {
                    return Some([x, y, z]);
                }
            }
        }
        None
    }
    /// A path may not cut diagonally between separate wooden posts, even
    /// for small mobs whose bodies fit the physical gap. The original
    /// does let chickens escape through isolated Nether brick posts.
    fn fence_in_route(&self, from: [f64; 3], to: [f64; 3]) -> bool {
        let (Some(a), Some(b)) = (cell(from), cell(to)) else {
            return false;
        };
        if a.x == b.x && a.z == b.z {
            return false;
        }
        let blocked = |p| matches!(self.block(p), (85, _) | (107, 0..=3));
        blocked(b)
            || (a.x != b.x
                && a.z != b.z
                && blocked(BlockPos { x: a.x, ..b })
                && blocked(BlockPos { z: a.z, ..b }))
    }

    /// Use the full walking speed to line up with an open gate. Sliding
    /// along a rail at the tiny lateral component of a distant target's
    /// heading can otherwise trap a wide animal against the gatepost.
    fn gate_heading(&self, pos: [f64; 3], dx: f64, dz: f64) -> Option<(f64, f64)> {
        let p = cell(pos)?;
        let (axis, side) = if dx.abs() > dz.abs() {
            (0, if dx < 0. { 4 } else { 5 })
        } else {
            (2, if dz < 0. { 2 } else { 3 })
        };
        let open =
            |q| matches!(self.block(q), (107, m) if m & 4 != 0 && (m & 1 == 0) == (axis == 2));
        let speed = dx.hypot(dz);
        let mut step = [0.; 3];
        if !open(p) {
            if !open(p.adjacent(side)?) {
                return None;
            }
            let lateral = 2 - axis;
            let center = pos[lateral].floor() + 0.5;
            step[lateral] = (center - pos[lateral]).clamp(-speed, speed);
        }
        if step[2 - axis] == 0. {
            step[axis] = speed.copysign(if axis == 0 { dx } else { dz });
        }
        Some((step[0], step[2]))
    }

    fn ground_step(&self, m: &Mob, pos: [f64; 3], dx: f64, dz: f64) -> [f64; 3] {
        // A pumpkin build spawns 0.05 above the base. Allow its first
        // supported step down to the ground after the launch packet.
        let mut pos = pos;
        if matches!(m.kind, 97 | 99)
            && (pos[1].fract() - 0.05).abs() < 1e-9
            && self.can_stand(m, pos[0], pos[1].floor(), pos[2])
        {
            pos[1] = pos[1].floor();
        }
        let (dx, dz) = self.gate_heading(pos, dx, dz).unwrap_or((dx, dz));
        // Try straight ahead and then either side around a corner. Step up one block or descend one.
        for (x, z) in [(dx, dz), (dx, 0.), (0., dz)] {
            if x == 0. && z == 0. {
                continue;
            }
            for rise in [0., 1., -1.] {
                let p = [pos[0] + x, pos[1] + rise, pos[2] + z];
                if self.clear_step(m, pos, p) && !self.fence_in_route(pos, p) {
                    return p;
                }
            }
        }
        pos
    }

    pub(super) fn decide(
        &mut self,
        m: &Mob,
        players: &[MobPlayer],
        mobs: &[Mob],
        day: i64,
        clock: i64,
        ticks: u32,
    ) -> Decision {
        if m.kind == 63 && self.dimension == crate::world::Dimension::End {
            return self.dragon_flight(m, players, clock, ticks);
        }
        let mut result = Decision {
            pos: m.pos,
            yaw: m.yaw,
            action: None,
            gaze: None,
            watch: None,
        };
        let mut target = None;
        let mut away = false;
        let mut follow_owner = false;
        let mut stop = 1.;
        let mut speed = 0.14;
        let mut reach = 1.5;
        let mut damage = 0;
        let mut ranged = None;
        let mut enemy = None;
        let mut quarry = None;
        let nearest = |radius: f64, accept: &dyn Fn(&MobPlayer) -> bool| {
            players
                .iter()
                .filter(|p| accept(p))
                .map(|p| (p, distance(m.pos, p.pos)))
                .filter(|(p, d)| *d < radius && self.sees(m, p.pos))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(p, _)| p)
        };
        let nearby_mob = |radius: f64, accept: &dyn Fn(u8) -> bool| {
            mobs.iter()
                .filter(|n| n.id != m.id && n.health > 0 && accept(n.kind))
                .map(|n| (n, distance(m.pos, n.pos)))
                .filter(|(n, d)| *d < radius && self.sees(m, n.pos))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(n, _)| n)
        };
        let opponent =
            |p: &MobPlayer| m.opponent.is_empty() || m.opponent.eq_ignore_ascii_case(&p.name);
        match m.kind {
            50 => {
                enemy = nearest(16., &|_| true);
                stop = if m.swelling { 7. } else { 2.5 };
            }
            51 | 56 | 61 => {
                let (kind, radius, range) = match m.kind {
                    51 => (60, 16., 10.),
                    56 => (63, 40., 24.),
                    _ => (64, 20., 14.),
                };
                enemy = nearest(radius, &|_| true);
                ranged = Some(kind);
                stop = range;
            }
            52 | 59 => {
                let p = BlockPos {
                    x: m.pos[0].floor() as i32,
                    y: m.pos[1].floor() as u8,
                    z: m.pos[2].floor() as i32,
                };
                let light = self
                    .columns
                    .get(&p.column())
                    .map_or(15, |c| c.level.brightness(p, day));
                if light < 12 || m.aggro {
                    enemy = nearest(16., &|_| true);
                }
                damage = 2;
                reach = 2.;
                speed = 0.17;
            }
            54 => {
                enemy = nearest(16., &|_| true);
                // Villagers lose four health even on Easy. The player damage
                // path applies its own difficulty scaling.
                damage = 4;
                if self.creative || enemy.is_none() {
                    quarry = nearby_mob(16., &|k| k == 120);
                }
            }
            55 | 62 => {
                enemy = nearest(16., &|_| true);
                damage = if m.kind == 62 {
                    i16::from(m.variant) + 2
                } else if m.variant > 1 {
                    i16::from(m.variant)
                } else {
                    0
                };
                speed = 0.11;
                reach = 0.8 + f64::from(m.variant) * 0.55;
            }
            57 => {
                if m.aggro {
                    enemy = nearest(16., &opponent);
                }
                damage = 5;
            }
            58 => {
                enemy = nearest(24., &|p| {
                    if m.aggro {
                        opponent(p)
                    } else {
                        looking_at(p, m)
                    }
                });
                if !self.creative
                    && !m.aggro
                    && let Some(p) = enemy
                {
                    result.gaze = Some(p.name.clone());
                }
                damage = 4;
                speed = 0.22;
            }
            60 => {
                enemy = nearest(16., &|_| true);
                damage = 1;
                speed = 0.11;
            }
            63 => {
                enemy = nearest(40., &|_| true);
                damage = 6;
                speed = 0.6;
                reach = 4.;
            }
            90..=93 | 96 => {
                target = m.mate(mobs).map(|mate| (mate.id, mate.pos)).or_else(|| {
                    nearest(10., &|_| true)
                        .filter(|p| p.held == 296)
                        .map(|p| (p.id, p.pos))
                });
                stop = 1.75;
                speed = 0.06;
                if target.is_some() {
                    self.young_paths.remove(&m.id);
                } else if let Some(adult) = self.follow_adult(m, mobs, clock) {
                    target = Some(adult);
                    stop = 1.;
                    speed = if matches!(m.kind, 90 | 93) {
                        0.17
                    } else {
                        0.135
                    };
                }
            }
            94 => {
                speed = 0.07;
            }
            95 => {
                if m.flags & 1 != 0 {
                    return result;
                }
                if let Some(order) = self.wolf_orders.get(&m.id) {
                    if order.target >= 1 << 30 {
                        quarry = mobs
                            .iter()
                            .find(|n| n.id == order.target && n.health > 0 && self.sees(m, n.pos));
                    } else {
                        enemy = nearest(16., &|p| p.id == order.target);
                    }
                    damage = 4;
                } else if m.aggro {
                    enemy = nearest(16., &opponent);
                    damage = if m.owner.is_empty() { 2 } else { 4 };
                } else if !m.owner.is_empty() {
                    follow_owner = true;
                } else {
                    quarry = nearby_mob(12., &|k| k == 91);
                    damage = 2;
                }
            }
            97 | 99 => {
                quarry = nearby_mob(16., &|k| matches!(k, 51 | 52 | 54 | 57..=61));
                if m.kind == 99 {
                    if m.variant == 0
                        && let Some(name) = self.iron_opponents.get(&m.id)
                    {
                        enemy = nearest(16., &|p| name.eq_ignore_ascii_case(&p.name));
                        if enemy.is_some() {
                            quarry = None;
                        }
                    }
                    damage = 7;
                    reach = 2.;
                }
                if m.kind == 97 {
                    // In an open field the golem advances for about a second
                    // before standing still and continuing to throw.
                    let settled = self.snowman_approach.get(&m.id).is_some_and(|(id, start)| {
                        quarry.is_some_and(|n| n.id == *id) && clock - start >= 20
                    });
                    stop = if settled { 10. } else { 1. };
                    speed = 0.1;
                    ranged = Some(61);
                }
            }
            98 => {
                if m.flags & 1 != 0 {
                    return result;
                }
                if m.owner.is_empty() {
                    let player = nearest(10., &|_| true);
                    if player.is_none() {
                        quarry = nearby_mob(12., &|k| k == 93);
                        damage = 3;
                    }
                    let gap = player.map_or(10., |p| distance(m.pos, p.pos));
                    let follows = self
                        .ocelot_lures
                        .entry(m.id)
                        .or_default()
                        .follows(player, gap, clock);
                    if let Some(p) = player {
                        target = Some((p.id, p.pos));
                        if follows {
                            stop = 2.;
                            speed = 0.06;
                        } else {
                            away = true;
                            speed = 0.22;
                        }
                    }
                } else {
                    follow_owner = true;
                }
            }
            120 => {
                if let Some(z) = nearby_mob(12., &|k| k == 54) {
                    target = Some((z.id, z.pos));
                    away = true;
                    speed = 0.2;
                } else if let Some((id, _)) = self.villager_pairs.get(&m.id)
                    && let Some(other) = mobs.iter().find(|n| n.id == *id)
                {
                    target = Some((other.id, other.pos));
                    speed = 0.08;
                } else if let Some((id, pos, pace)) = self.rose_target(m, mobs, clock) {
                    target = Some((id, pos));
                    speed = pace;
                    stop = 2.;
                }
            }
            _ => return result,
        }
        if follow_owner {
            if let Some(mate) = m.mate(mobs) {
                target = Some((mate.id, mate.pos));
                stop = 2.;
            } else if let Some(owner) = players
                .iter()
                .find(|p| p.name.eq_ignore_ascii_case(&m.owner))
            {
                if ticks > 0
                    && let Some(pos) = self.pet_fallback(m, owner.pos)
                {
                    result.pos = pos;
                    result.watch = Some((owner.id, owner.pos));
                    return result;
                }
                if ticks > 0
                    && let Some(waypoint) = self.pet_waypoint(m, owner.pos, clock)
                {
                    target = Some((owner.id, waypoint));
                    stop = 0.;
                } else {
                    target = Some((owner.id, owner.pos));
                    stop = 3.;
                }
            } else {
                return result;
            }
        }
        if self.creative && m.kind != 99 {
            enemy = None;
        }
        if let Some(id) = self.golem_targets.get(&m.id)
            && let Some(defender) = mobs.iter().find(|n| {
                n.id == *id && matches!(n.kind, 97 | 99) && n.health > 0 && self.sees(m, n.pos)
            })
        {
            // A successful golem hit diverts even a skeleton already shooting a player.
            enemy = None;
            quarry = Some(defender);
            if m.kind == 57 {
                speed = 0.2;
            } else if m.kind == 60 {
                speed = 0.13;
            }
        }
        if let Some(p) = enemy {
            target = Some((p.id, p.pos));
        }
        if let Some(n) = quarry {
            target = Some((n.id, n.pos));
        }
        if m.kind == 54
            && target.is_none()
            && let Some((id, pos, door)) = self.interrupted_chase(m, players, mobs)
        {
            // Follow a previously sighted target. No melee through the door.
            target = Some((id, pos));
            result.action = Some(Action::Besiege(door));
        }
        let has_target = target.is_some();
        let t = if m.kind == 120
            && let Some(door) = self.village_passages.get(&m.id)
        {
            // Finish crossing even if a wander phase ends mid-step.
            away = false;
            speed = 0.16;
            stop = 0.;
            door.waypoint(m.pos)
        } else if m.kind == 120
            && target.is_none()
            && ticks > 0
            && let Some(pos) = self.make_room_inside(m, mobs, day, ticks)
        {
            if cell(pos) != cell(m.pos) {
                self.village_shelter.remove(&m.id);
            }
            result.pos = pos;
            return result;
        } else if m.kind == 120
            && target.is_none()
            && let Some(inside) = self.shelter_goal(m, day, clock, ticks)
        {
            speed = 0.15;
            stop = 0.;
            inside
        } else if m.kind == 99
            && target.is_none()
            && let Some(home) = self.patrol_goal(m, mobs, clock, ticks)
        {
            speed = 0.045;
            home
        } else if let Some((id, pos)) = target {
            if !away {
                result.watch = Some((id, pos));
            }
            pos
        } else {
            let phase = clock.div_euclid(100) + i64::from(m.id);
            if phase.rem_euclid(4) != 0 && !matches!(m.kind, 55 | 56 | 62 | 63 | 94) {
                return result;
            }
            let angle = (phase as f64 * 2.4).rem_euclid(std::f64::consts::TAU);
            speed = 0.06;
            [
                m.pos[0] + 8. * angle.cos(),
                m.pos[1],
                m.pos[2] + 8. * angle.sin(),
            ]
        };
        speed *= (1. + 0.2 * f64::from(m.potency(1)) - 0.15 * f64::from(m.potency(2))).max(0.);
        let dx = t[0] - m.pos[0];
        let dz = t[2] - m.pos[2];
        let d = dx.hypot(dz);
        let sign = if away { -1. } else { 1. };
        if d > 0.001 {
            result.yaw = (-(sign * dx).atan2(sign * dz)).to_degrees() as f32;
            if m.kind == 120
                && ticks > 0
                && !self.village_passages.contains_key(&m.id)
                && let Some(door) = self.passage_ahead(m, [sign * dx, sign * dz], clock)
            {
                if has_target || !self.leaving_shelter(door, day) {
                    result.action = Some(Action::Pass(door));
                }
                return result;
            }
            for _ in 0..ticks.min(10) {
                let mut step = speed;
                if !away {
                    step = (distance([t[0], 0., t[2]], [result.pos[0], 0., result.pos[2]]) - stop)
                        .clamp(0., speed);
                }
                if step == 0. {
                    break;
                }
                let (sx, sz) = (sign * dx / d * step, sign * dz / d * step);
                if matches!(m.kind, 56 | 63 | 94) || m.kind == 61 && has_target {
                    let y = if m.kind == 94 {
                        t[1] + (clock as f64 * 0.018).sin()
                    } else {
                        t[1] + if m.kind == 63 { 2. } else { 1.5 }
                    };
                    let mut next = [
                        result.pos[0] + sx,
                        result.pos[1] + (y - result.pos[1]).clamp(-step, step),
                        result.pos[2] + sz,
                    ];
                    if m.kind == 94 {
                        let p = BlockPos {
                            x: next[0].floor() as i32,
                            y: next[1].floor() as u8,
                            z: next[2].floor() as i32,
                        };
                        if !matches!(self.block(p).0, 8 | 9) {
                            break;
                        }
                    } else {
                        if self.projectile_blocked([next[0], next[1] + 0.1, next[2]]) {
                            next = result.pos;
                        }
                        if !self.columns.contains_key(&column(next)) {
                            break;
                        }
                    }
                    result.pos = next;
                } else {
                    result.pos = self.ground_step(m, result.pos, sx, sz);
                }
            }
        }
        if !has_target {
            return result;
        }
        let d = distance(result.pos, t);
        if m.kind == 61 && d < 2. {
            ranged = None;
            reach = 2.;
            damage = 6;
        }
        if damage > 0 {
            damage = (damage + 3 * m.potency(5) - 2 * m.potency(18)).max(0);
        }
        if m.kind == 50 && enemy.is_some() && d < if m.swelling { 7. } else { 3. } {
            result.action = Some(Action::Swell);
        } else if let Some(kind) = ranged
            && d <= if kind == 61 { 10. } else { stop + 1. }
        {
            let mut aim = t;
            if kind == 61
                && let Some(n) = quarry
            {
                aim[1] += 1.7 * (n.half_size()[1] - 0.9);
            }
            result.action = Some(Action::Shoot(aim, kind));
        } else if damage > 0 && d < reach {
            if let Some(p) = enemy {
                result.action = Some(Action::Melee(p.id, damage));
            } else if let Some(n) = quarry {
                result.action = Some(Action::StrikeMob(n.id, damage));
            }
        }
        result
    }
}
fn looking_at(p: &MobPlayer, m: &Mob) -> bool {
    let [yaw, pitch] = p.look.map(|a| f64::from(a).to_radians());
    let dir = [
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    let delta = [
        m.pos[0] - p.pos[0],
        m.pos[1] + 2.55 - p.pos[1] - 1.62,
        m.pos[2] - p.pos[2],
    ];
    let d = distance(delta, [0.; 3]).max(0.01);
    dir.into_iter()
        .zip(delta)
        .map(|(v, w)| v * w / d)
        .sum::<f64>()
        > 1. - 0.025 / d
}
