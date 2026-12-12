//! Replay independently observed crafting outcomes from the original workbench.
use super::*;

#[tokio::test]
async fn builders_check_workbench_yields_and_show_each_other_the_finished_items() -> Result<()> {
    timeout(Duration::from_secs(55), async {
        let dir = tempfile::tempdir()?;
        let game = Running::start(dir.path()).await?;
        let mut a = Peer::join(game.addr, "Builder").await?;
        let mut b = Peer::join(game.addr, "Surveyor").await?;
        a.travel([15.5, 4., 7.5], false).await?;
        b.travel([16.5, 4., 7.5], false).await?;
        redstone::place(&mut a, 58, [15, 3, 6], 1).await?;
        b.expect_change([15, 4, 6], 58, 0).await?;
        for row in include_str!("../../tests/bench.txt")
            .lines()
            .filter(|line| !line.starts_with('#') && !line.is_empty())
        {
            let (pattern, meta) = row.split_once('|').unwrap_or((row, "0"));
            let meta = meta.trim().parse::<i16>()?;
            let data = pattern
                .split_whitespace()
                .map(str::parse::<i16>)
                .collect::<Result<Vec<_>, _>>()?;
            let (id, count, damage) = (data[0], i8::try_from(data[1])?, data[2]);
            let cells: Vec<_> = data[3..]
                .iter()
                .copied()
                .enumerate()
                .filter(|&(_, item)| item != 0)
                .collect();
            for (i, &(_, item)) in cells.iter().enumerate() {
                a.set_stack(36 + i as i16, item, 1, meta).await?;
            }
            let (w, _) = a.open_container([15, 4, 6], 1, 9).await?;
            for (i, &(cell, item)) in cells.iter().enumerate() {
                let n = i as i16;
                assert!(
                    a.click(w, 37 + n, n * 2 + 1, Some((item, 1, meta)), false)
                        .await?
                        .0,
                    "{row}"
                );
                assert!(
                    a.click(w, 1 + cell as i16, n * 2 + 2, None, false).await?.0,
                    "{row}"
                );
            }
            assert!(
                a.click(w, 0, 20, Some((id, count, damage)), false).await?.0,
                "{row}"
            );
            assert!(a.click(w, 37, 21, None, false).await?.0);
            a.socket.write_all(&[101, w]).await?;
            a.hotbar = id;
            a.hotbar_damage = damage;
            b.equipped(a.entity, 0, (id, damage)).await?;
            // Pace repeated workbench sessions below the normal session packet limit.
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        game.stop().await
    })
    .await?
}
