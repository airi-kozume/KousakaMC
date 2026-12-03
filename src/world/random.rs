pub(super) fn mix(mut n: u64) -> u64 {
    n ^= n >> 30;
    n = n.wrapping_mul(0xbf58476d1ce4e5b9);
    n ^= n >> 27;
    n = n.wrapping_mul(0x94d049bb133111eb);
    n ^ (n >> 31)
}
pub(crate) struct Draw(pub u64);
impl Draw {
    pub(crate) fn item_toss(&mut self) -> [f64; 3] {
        let mut horizontal = || 0.2 * f64::from(self.next(65536)) / 65536. - 0.1;
        [horizontal(), 0.2, horizontal()]
    }

    pub(crate) fn next(&mut self, limit: i32) -> i32 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        (mix(self.0) % limit as u64) as i32
    }
}

pub(crate) fn seed() -> anyhow::Result<u64> {
    getrandom::u64().map_err(|_| anyhow::anyhow!("world tick randomness unavailable"))
}
