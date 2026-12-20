use std::f32::consts::TAU;

pub(super) fn phase(time: f32, seconds: f32) -> f32 {
    time.rem_euclid(seconds) / seconds * TAU
}

pub(super) fn smoothstep(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    value * value * (3.0 - 2.0 * value)
}

pub(super) fn wave_envelope(time: f32) -> f32 {
    smoothstep(time / 0.35) * smoothstep((2.0 - time) / 0.45)
}

pub(super) struct Jump {
    pub gather: f32,
    pub air: f32,
    pub bend: f32,
    pub lift: f32,
}

impl Jump {
    pub(super) fn at(time: f32, height: f32) -> Self {
        let progress = ((time - 0.16) / 0.64).clamp(0.0, 1.0);
        let air = 4.0 * progress * (1.0 - progress);
        let gather = smoothstep(time / 0.10) * smoothstep((0.16 - time) / 0.06);
        let land = smoothstep((time - 0.80) / 0.08) * smoothstep((1.0 - time) / 0.12);
        Self {
            gather,
            air,
            bend: gather + land,
            lift: air * height,
        }
    }
}
