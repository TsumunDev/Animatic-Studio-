//! Optional local map shortcuts from the selected save's bounded level.dat.
//! Never scan player directories or include these positions in CLI output.
use super::{bad, level_bytes, level_field, name, Nbt, R};
use std::path::Path;

#[derive(Clone, Debug, Default)]
pub struct LevelMap {
    pub data_version: Option<i32>,
    pub spawn: Option<MapPoint>,
    pub player: Option<MapPoint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapPoint {
    pub dimension: String,
    pub xz: [i32; 2],
}

pub fn probe_level_map(path: &Path) -> Option<LevelMap> {
    parse(&level_bytes(path)?).ok().flatten()
}

fn parse(bytes: &[u8]) -> R<Option<LevelMap>> {
    let mut p = Nbt {
        rest: bytes,
        budget: 50_000,
    };
    if p.u8()? != 10 {
        return Err(bad("missing level root compound"));
    }
    p.string()?;
    let level = level_field(&mut p, b"Data", 10, data)?;
    if !p.rest.is_empty() {
        return Err(bad("trailing bytes after level root"));
    }
    Ok(level)
}

fn set<T>(slot: &mut Option<T>, value: T) -> R<()> {
    if slot.replace(value).is_some() {
        return Err(bad("duplicate map field"));
    }
    Ok(())
}

fn data(p: &mut Nbt<'_>) -> R<LevelMap> {
    let (mut version, mut x, mut z, mut spawn, mut player) = (None, None, None, None, None);
    while let Some((kind, key)) = p.next_field()? {
        match (kind, key) {
            (3, b"DataVersion") => set(&mut version, p.i32()?)?,
            (3, b"SpawnX") => set(&mut x, p.i32()?)?,
            (3, b"SpawnZ") => set(&mut z, p.i32()?)?,
            (10, b"spawn") => set(&mut spawn, point(p, false)?)?,
            (10, b"Player") => set(&mut player, point(p, true)?)?,
            _ => p.skip(kind, 0)?,
        }
    }
    let spawn = spawn.unwrap_or_else(|| checked("minecraft:overworld".into(), [x?, z?]));
    Ok(LevelMap {
        data_version: version.filter(|v| *v >= 0),
        spawn,
        player: player.flatten(),
    })
}

fn checked(dimension: String, xz: [i32; 2]) -> Option<MapPoint> {
    xz.iter()
        .all(|v| (-30_000_000..30_000_000).contains(v))
        .then_some(MapPoint { dimension, xz })
}

fn point(p: &mut Nbt<'_>, player: bool) -> R<Option<MapPoint>> {
    let (mut dimension, mut coords) = (None, None);
    while let Some((kind, key)) = p.next_field()? {
        match (player, kind, key) {
            (false, 8, b"dimension") | (true, 8, b"Dimension") => {
                let id = p.string()?;
                set(
                    &mut dimension,
                    if id.len() <= 256 { name(id).ok() } else { None },
                )?;
            }
            (true, 3, b"Dimension") => {
                let id = match p.i32()? {
                    -1 => Some("minecraft:the_nether".into()),
                    0 => Some("minecraft:overworld".into()),
                    1 => Some("minecraft:the_end".into()),
                    _ => None,
                };
                set(&mut dimension, id)?;
            }
            (false, 11, b"pos") => {
                if p.length()? != 3 {
                    return Err(bad("invalid spawn position"));
                }
                let x = p.i32()?;
                p.i32()?;
                set(&mut coords, Some([x, p.i32()?]))?;
            }
            (true, 9, b"Pos") => {
                if p.list()? != (6, 3) {
                    return Err(bad("invalid player position"));
                }
                let mut xyz = [0.0; 3];
                for v in &mut xyz {
                    *v = f64::from_be_bytes(p.take(8)?.try_into().unwrap());
                }
                let xz = xyz
                    .iter()
                    .all(|v| v.is_finite())
                    .then(|| [xyz[0].floor() as i32, xyz[2].floor() as i32]);
                set(&mut coords, xz)?;
            }
            _ => p.skip(kind, 0)?,
        }
    }
    Ok(dimension
        .flatten()
        .and_then(|id| checked(id, coords.flatten()?)))
}
