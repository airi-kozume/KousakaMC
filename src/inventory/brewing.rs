//! Recipes measured in the four-slot, fuel-free protocol-29 stand.
pub(crate) fn ingredient(id: i16) -> bool {
    matches!(id, 289 | 331 | 348 | 353 | 370 | 372 | 375..=378 | 382)
}

/// Return an altered potion's native Damage value. A bottle which does not
/// react can stay in the stand alongside the bottles which consume the reagent.
pub(crate) fn mix(damage: i16, reagent: i16) -> Option<i16> {
    let simple = match reagent {
        370 => 1,
        353 => 2,
        378 => 3,
        375 => 4,
        382 => 5,
        377 => 9,
        _ => 0,
    };
    let result = match damage {
        0 => match reagent {
            372 => 16,
            331 => 64,
            348 => 32,
            376 => 8200,
            _ if simple != 0 => 8192,
            _ => return None,
        },
        16 if simple != 0 => 8192 + simple,
        16 | 32 | 64 | 8192 if reagent == 376 => 8200 | (damage & 96),
        d if matches!(d & 0x6000, 0x2000 | 0x4000 | 0x6000) => {
            let kind = d & 15;
            match reagent {
                // Corrupted splash potions can carry both high flags. They
                // stay unchanged even in a batch with a drinkable potion.
                289 if d & 0x6000 == 0x2000 => (d & !0x2000) | 0x4000,
                331 if matches!(kind,1..=4|8..=10) || d & 32 != 0 && matches!(kind, 5 | 12) => {
                    (d & !32) | 64
                }
                348 if matches!(kind, 1 | 2 | 4 | 5 | 9 | 12)
                    || d & 64 != 0 && matches!(kind, 3 | 8 | 10) =>
                {
                    (d & !64) | 32
                }
                376 => {
                    let new_kind = match kind {
                        0 if matches!(d, 16384 | 16416 | 16448) => 8,
                        1 | 9 => 8,
                        2 | 3 => 10,
                        4 | 5 => 12,
                        _ => return None,
                    };
                    (d & (0x6000 | 96)) | 0x2000 | new_kind
                }
                _ => return None,
            }
        }
        _ => return None,
    };
    (damage != result).then_some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_bottle_batches_match_the_original_observations() {
        for row in include_str!("../../tests/brewing-observations.tsv")
            .lines()
            .filter(|row| !row.starts_with('#'))
        {
            let values: Vec<i16> = row.split_whitespace().map(|v| v.parse().unwrap()).collect();
            for i in 1..=3 {
                assert_eq!(
                    mix(values[i], values[0]).unwrap_or(values[i]),
                    values[i + 3],
                    "reagent {}, input {}",
                    values[0],
                    values[i]
                );
            }
        }
    }
}
