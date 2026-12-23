/// Детерминированные случайные числа для размещения угощения и случайных реакций.
#[derive(Clone, Copy)]
pub(super) struct Random(u64);

impl Random {
    /// Использует начальное значение, переданное адаптером или тестом.
    pub(super) const fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Возвращает следующее число генератора SplitMix64.
    pub(super) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let bits = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        let bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d049bb133111eb);
        bits ^ (bits >> 31)
    }
}
