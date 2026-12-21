//! Evaluate finite local keyframes without running Blockbench expressions.
use super::{
    BTreeSet, INVALID, MAX_KEYS, MAX_POSITION, MAX_ROTATION, MAX_SECONDS, NEUTRAL, bounded,
    valid_name,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

const UNSUPPORTED: &str = "Animation Blockbench non prise en charge. Utilise des valeurs numériques locales pour la position, la rotation et l’échelle.";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Clip {
    pub(super) name: String,
    pub(super) length: f32,
    pub(super) playback: Playback,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(super) reverse: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) window: Option<[f32; 2]>,
    pub(super) tracks: Vec<Track>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::stage::performance) enum Playback {
    Once,
    Hold,
    Loop,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Channel {
    #[default]
    Rotation,
    Position,
    Scale,
}
impl Channel {
    fn is_rotation(&self) -> bool {
        *self == Self::Rotation
    }
    fn valid(self, values: [f32; 3]) -> bool {
        match self {
            Self::Rotation => bounded(values, MAX_ROTATION),
            Self::Position => bounded(values, MAX_POSITION),
            // A blink can collapse a bone to zero. Sampling keeps the existing non-singular floor.
            Self::Scale => values.iter().all(|n| (0.0..=8.).contains(n)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Track {
    pub(super) bone: usize,
    #[serde(default, skip_serializing_if = "Channel::is_rotation")]
    pub(super) channel: Channel,
    pub(super) keys: Vec<Key>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Key {
    time: f32,
    #[serde(alias = "rotation")]
    value: [f32; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    post: Option<[f32; 3]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    handles: Option<Handles>,
    #[serde(default, skip_serializing_if = "Interpolation::is_linear")]
    interpolation: Interpolation,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Handles {
    time_left: [f32; 3],
    time_right: [f32; 3],
    value_left: [f32; 3],
    value_right: [f32; 3],
}
impl Handles {
    const ZERO: Self = Self {
        time_left: [0.; 3],
        time_right: [0.; 3],
        value_left: [0.; 3],
        value_right: [0.; 3],
    };
    fn parse(value: &Value, legacy: bool, channel: Channel) -> Result<Self, String> {
        fn axes(value: &Value, field: &str, fallback: [f32; 3]) -> Result<[f32; 3], String> {
            value.get(field).map_or(Ok(fallback), |data| {
                <[f32; 3]>::deserialize(data).map_err(|_| UNSUPPORTED.into())
            })
        }
        Ok(Self {
            time_left: axes(value, "bezier_left_time", [-0.1; 3])?,
            time_right: axes(value, "bezier_right_time", [0.1; 3])?,
            value_left: channel.convert(axes(value, "bezier_left_value", [0.; 3])?, legacy),
            value_right: channel.convert(axes(value, "bezier_right_value", [0.; 3])?, legacy),
        })
    }

    fn valid(self) -> bool {
        bounded(self.time_left, MAX_SECONDS)
            && bounded(self.time_right, MAX_SECONDS)
            && bounded(self.value_left, MAX_ROTATION)
            && bounded(self.value_right, MAX_ROTATION)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Interpolation {
    #[default]
    Linear,
    Step,
    Catmullrom,
    Bezier,
}

impl Interpolation {
    fn is_linear(&self) -> bool {
        *self == Self::Linear
    }
}

pub(super) fn validate(clips: &[Clip], bones: usize) -> bool {
    let mut names = BTreeSet::new();
    let mut remaining = MAX_KEYS;
    for clip in clips {
        if !valid_name(&clip.name)
            || clip.name == NEUTRAL
            || !names.insert(&clip.name)
            || !(0. ..=MAX_SECONDS).contains(&clip.length)
            || clip
                .window
                .is_some_and(|[a, b]| !(0. <= a && a < b && b <= clip.length))
            || clip.tracks.len() > bones * 3
        {
            return false;
        }
        let mut used = BTreeSet::new();
        for track in &clip.tracks {
            if track.bone >= bones
                || !used.insert((track.bone, track.channel))
                || !(1..=remaining).contains(&track.keys.len())
                || track
                    .keys
                    .windows(2)
                    .any(|pair| pair[0].time >= pair[1].time)
                || track.keys.iter().any(|key| {
                    !(0. ..=clip.length).contains(&key.time)
                        || !track.channel.valid(key.value)
                        || key.post.is_some_and(|post| !track.channel.valid(post))
                        || key.handles.is_some_and(|handles| !handles.valid())
                })
            {
                return false;
            }
            remaining -= track.keys.len();
        }
    }
    true
}

impl Clip {
    pub(super) fn playback_mut(&mut self) -> &mut Playback {
        &mut self.playback
    }

    pub(super) fn once_length(&self) -> Option<f32> {
        let [a, b] = self.window.unwrap_or([0., self.length]);
        (self.playback == Playback::Once).then_some(b - a)
    }

    pub(super) fn local_time(&self, time: f32) -> Option<f32> {
        let t = if time.is_finite() { time.max(0.) } else { 0. };
        let [a, b] = self.window.unwrap_or([0., self.length]);
        let span = b - a;
        let offset = match self.playback {
            Playback::Loop if span > 0. => t % span,
            Playback::Once if t > span => return None,
            _ => t.min(span),
        };
        Some(if self.reverse { b - offset } else { a + offset })
    }

    pub(super) fn parse(
        value: &Value,
        indices: &BTreeMap<&str, usize>,
        legacy: bool,
        remaining: &mut usize,
    ) -> Result<Clip, String> {
        let name = value["name"].as_str().ok_or(INVALID)?.to_owned();
        let playback = match value.get("loop").map(Value::as_str) {
            None | Some(Some("once")) => Playback::Once,
            Some(Some("hold")) => Playback::Hold,
            Some(Some("loop")) => Playback::Loop,
            _ => return Err(UNSUPPORTED.into()),
        };
        for field in [
            "anim_time_update",
            "blend_weight",
            "start_delay",
            "loop_delay",
        ] {
            if value.get(field).is_some_and(|setting| setting != "") {
                return Err(UNSUPPORTED.into());
            }
        }
        let mut tracks = Vec::new();
        let mut last_time = 0_f32;
        if let Some(animators) = value.get("animators") {
            let animators = animators.as_object().ok_or(UNSUPPORTED)?;
            if animators.len() > indices.len() {
                return Err(INVALID.into());
            }
            for (uuid, animator) in animators {
                let bone = *indices.get(uuid.as_str()).ok_or(UNSUPPORTED)?;
                if animator["type"].as_str().is_some_and(|kind| kind != "bone")
                    || animator["rotation_global"] == true
                    || animator["quaternion_interpolation"] == true
                {
                    return Err(UNSUPPORTED.into());
                }
                let values = animator["keyframes"].as_array().ok_or(UNSUPPORTED)?;
                if values.len() > *remaining {
                    return Err(format!(
                        "La sélection dépasse {MAX_KEYS} clés d’animation. Aucune clé importée."
                    ));
                }
                *remaining -= values.len();
                let mut channels: BTreeMap<Channel, Vec<Key>> = BTreeMap::new();
                for data in values {
                    let channel = Channel::deserialize(&data["channel"])
                        .map_err(|_| format!("Os {} · canal non pris en charge.", bone + 1))?;
                    let key = Key::parse(data, legacy, channel).map_err(|e| {
                        format!(
                            "Os {} · canal {:?} · clé à {:.3} s · {e}",
                            bone + 1,
                            channel,
                            data["time"].as_f64().unwrap_or_default()
                        )
                    })?;
                    last_time = last_time.max(key.time);
                    channels.entry(channel).or_default().push(key);
                }
                for (channel, mut keys) in channels {
                    keys.sort_by(|a, b| a.time.total_cmp(&b.time));
                    tracks.push(Track {
                        bone,
                        channel,
                        keys,
                    });
                }
            }
        }
        let length = value.get("length").map_or(Ok(0.), |length| {
            f32::deserialize(length).map_err(|_| INVALID)
        })?;
        Ok(Clip {
            name,
            length: if length == 0. { last_time } else { length },
            playback,
            reverse: false,
            window: None,
            tracks,
        })
    }
}

impl Key {
    fn parse(value: &Value, legacy: bool, channel: Channel) -> Result<Self, String> {
        let interpolation = value
            .get("interpolation")
            .map_or(Ok(Interpolation::Linear), |mode| {
                Interpolation::deserialize(mode).map_err(|_| UNSUPPORTED)
            })?;
        if value.get("easing").is_some_and(|kind| kind != "linear") {
            return Err(UNSUPPORTED.into());
        }
        let points = value["data_points"].as_array().ok_or(UNSUPPORTED)?;
        let (first, last) = match points.as_slice() {
            [point] => (point, None),
            [a, b] => (a, Some(b)),
            _ => return Err(UNSUPPORTED.into()),
        };
        let parse = |point: &Value| -> Result<[f32; 3], String> {
            let numeric = |axis| {
                let Some(coordinate) = point.get(axis) else {
                    return Ok(if channel == Channel::Scale { 1. } else { 0. });
                };
                coordinate
                    .as_f64()
                    .map(|number| number as f32)
                    .or_else(|| coordinate.as_str()?.trim().parse::<f32>().ok())
                    .filter(|number| number.is_finite())
                    .ok_or(UNSUPPORTED)
            };
            if !point.is_object() {
                return Err(UNSUPPORTED.into());
            }
            Ok(channel.convert([numeric("x")?, numeric("y")?, numeric("z")?], legacy))
        };
        let time = f32::deserialize(&value["time"]).map_err(|_| INVALID)?;
        let handles = if interpolation == Interpolation::Bezier {
            Some(Handles::parse(value, legacy, channel)?)
        } else {
            None
        };
        Ok(Self {
            time,
            value: parse(first)?,
            post: last.map(parse).transpose()?,
            interpolation,
            handles,
        })
    }

    fn outgoing(&self) -> [f32; 3] {
        self.post.unwrap_or(self.value)
    }
}
impl Channel {
    fn convert(self, mut axes: [f32; 3], legacy: bool) -> [f32; 3] {
        match self {
            Self::Position => {
                if legacy {
                    axes[0] = -axes[0];
                }
                axes.map(|value| value / 16.)
            }
            Self::Rotation if legacy => [-axes[0], -axes[1], axes[2]],
            _ => axes,
        }
    }
}

impl Track {
    pub(super) fn sample(&self, time: f32) -> [f32; 3] {
        let index = self.keys.partition_point(|key| key.time <= time);
        let before = index.checked_sub(1).and_then(|i| self.keys.get(i));
        let values = match (before, self.keys.get(index)) {
            (Some(a), Some(b)) => {
                let from = a.outgoing();
                let duration = b.time - a.time;
                let weight = (time - a.time) / duration;
                if a.interpolation == Interpolation::Step || weight <= 0. {
                    from
                } else if a.interpolation == Interpolation::Catmullrom
                    || b.interpolation == Interpolation::Catmullrom
                {
                    let before = index
                        .checked_sub(2)
                        .and_then(|i| self.keys.get(i))
                        .filter(|_| a.post.is_none())
                        .map_or(from, Key::outgoing);
                    let after = self
                        .keys
                        .get(index + 1)
                        .filter(|_| b.post.is_none())
                        .map_or(b.value, |k| k.value);
                    std::array::from_fn(|i| {
                        catmull_rom(before[i], from[i], b.value[i], after[i], weight)
                    })
                } else if a.interpolation == Interpolation::Bezier
                    || b.interpolation == Interpolation::Bezier
                {
                    let r = a.handles.unwrap_or(Handles::ZERO);
                    let l = b.handles.unwrap_or(Handles::ZERO);
                    std::array::from_fn(|i| {
                        bezier(
                            (r.time_right[i] / duration).clamp(0., 1.),
                            (1. + l.time_left[i] / duration).clamp(0., 1.),
                            [
                                from[i],
                                from[i] + r.value_right[i],
                                b.value[i] + l.value_left[i],
                                b.value[i],
                            ],
                            weight,
                        )
                    })
                } else {
                    std::array::from_fn(|i| from[i] + weight * (b.value[i] - from[i]))
                }
            }
            (Some(key), None) => key.outgoing(),
            (None, Some(key)) => key.value,
            (None, None) => self.default_value(),
        };
        match self.channel {
            Channel::Position => values.map(|v| v.clamp(-MAX_POSITION, MAX_POSITION)),
            Channel::Rotation => values.map(|v| v.clamp(-MAX_ROTATION, MAX_ROTATION)),
            Channel::Scale => values.map(|v| v.clamp(0.01, 8.)),
        }
    }

    fn default_value(&self) -> [f32; 3] {
        if self.channel == Channel::Scale {
            [1.; 3]
        } else {
            [0.; 3]
        }
    }
}

fn catmull_rom(p0: f32, p1: f32, p2: f32, p3: f32, t: f32) -> f32 {
    let v0 = (p2 - p0) * 0.5;
    let v1 = (p3 - p1) * 0.5;
    p1 + t * (v0 + t * (3. * (p2 - p1) - 2. * v0 - v1 + t * (2. * (p1 - p2) + v0 + v1)))
}

fn bezier(x1: f32, x2: f32, y: [f32; 4], time: f32) -> f32 {
    fn cubic([a, b, c, d]: [f32; 4], t: f32) -> f32 {
        let r = 1. - t;
        r * r * r * a + 3. * r * r * t * b + 3. * r * t * t * c + t * t * t * d
    }
    let mut lo = 0.;
    let mut hi = 1.;
    for _ in 0..18 {
        let t = (lo + hi) / 2.;
        if cubic([0., x1, x2, 1.], t) < time {
            lo = t;
        } else {
            hi = t;
        }
    }
    cubic(y, (lo + hi) / 2.)
}
