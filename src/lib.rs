#[cfg(target_arch = "wasm32")]
mod app;
#[cfg(target_arch = "wasm32")]
mod scene;

pub const PARTS: [&str; 5] = ["유리 중앙", "유리 가장자리", "창틀", "벽", "모서리"];
pub const GLASS: [f64; 5] = [5.7, 2.3, 2.8, 1.1, 0.7];
pub const FRAME: [f64; 2] = [4.5, 1.4];
pub const WALL: [f64; 3] = [1.8, 0.55, 0.23];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup {
    pub inside: f64,
    pub rh: f64,
    pub outside: f64,
    pub glass: usize,
    pub frame: usize,
    pub wall: usize,
    pub corner: bool,
}
impl Default for Setup {
    fn default() -> Self {
        Self {
            inside: 20.,
            rh: 50.,
            outside: -12.,
            glass: 2,
            frame: 1,
            wall: 1,
            corner: true,
        }
    }
}
#[derive(Clone, Copy)]
pub struct Reading {
    pub temp: f64,
    pub rh: f64,
    pub margin: Option<f64>,
    pub wet: bool,
    pub mold: bool,
}
fn exp_arg(t: f64) -> f64 {
    17.62 * t / (243.12 + t)
}
pub fn dew(t: f64, rh: f64) -> Option<f64> {
    if !t.is_finite() || !rh.is_finite() || !(-60. ..=70.).contains(&t) || !(0. < rh && rh <= 100.)
    {
        return None;
    }
    if rh == 100. {
        return Some(t);
    }
    let a = exp_arg(t) + (rh / 100.).ln();
    if a.is_finite() {
        Some(243.12 * a / (17.62 - a))
    } else {
        None
    }
}
fn bound(v: f64, d: f64, min: f64, max: f64) -> f64 {
    if v.is_finite() { v.clamp(min, max) } else { d }
}
impl Setup {
    pub fn clean(self) -> Self {
        let d = Self::default();
        Self {
            inside: bound(self.inside, d.inside, 0., 50.),
            rh: bound(self.rh, d.rh, 0., 100.),
            outside: bound(self.outside, d.outside, -50., 50.),
            glass: self.glass.min(4),
            frame: self.frame.min(1),
            wall: self.wall.min(2),
            corner: self.corner,
        }
    }
    fn drops(self) -> [f64; 5] {
        let (g, f, w) = (GLASS[self.glass], FRAME[self.frame], WALL[self.wall]);
        [
            0.13 * g,
            0.13 * (g + 0.35 + 0.2 * f).min(6.8),
            0.13 * f,
            0.13 * w,
            if self.corner {
                0.25 * (1.1 * w + 0.16)
            } else {
                0.13 * w
            },
        ]
    }
    pub fn readings(self) -> [Reading; 5] {
        let s = self.clean();
        let d = dew(s.inside, s.rh);
        s.drops().map(|k| {
            let temp = s.inside - k * (s.inside - s.outside);
            let rh = s.rh * (exp_arg(s.inside) - exp_arg(temp)).exp();
            let margin = d.map(|v| temp - v);
            Reading {
                temp,
                rh,
                margin,
                wet: margin.is_some_and(|m| m <= 1e-10),
                mold: rh >= 80. - 1e-10,
            }
        })
    }
    pub fn coldest(self) -> usize {
        self.readings()
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.temp.total_cmp(&b.1.temp))
            .map_or(0, |(i, _)| i)
    }
    pub fn limit(self, surface_ratio: f64) -> f64 {
        let s = self.clean();
        let t = s.readings()[s.coldest()].temp;
        (100. * surface_ratio * (exp_arg(t) - exp_arg(s.inside)).exp()).clamp(0., 100.)
    }
    pub fn onset(self) -> Option<f64> {
        let s = self.clean();
        let d = dew(s.inside, s.rh)?;
        let k = s.drops().into_iter().fold(0., f64::max);
        Some(s.inside - (s.inside - d) / k)
    }
    pub fn encode(self) -> String {
        let s = self.clean();
        format!(
            "v1,{},{},{},{},{},{},{}",
            s.inside,
            s.rh,
            s.outside,
            s.glass,
            s.frame,
            s.wall,
            u8::from(s.corner)
        )
    }
    pub fn decode(text: &str) -> Option<Self> {
        if text.len() > 160 {
            return None;
        }
        let mut p = text.split(',');
        if p.next()? != "v1" {
            return None;
        }
        let s = Self {
            inside: p.next()?.parse().ok()?,
            rh: p.next()?.parse().ok()?,
            outside: p.next()?.parse().ok()?,
            glass: p.next()?.parse().ok()?,
            frame: p.next()?.parse().ok()?,
            wall: p.next()?.parse().ok()?,
            corner: match p.next()? {
                "0" => false,
                "1" => true,
                _ => return None,
            },
        };
        (p.next().is_none() && s == s.clean()).then_some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Setup {
        Setup {
            outside: -10.,
            ..Setup::default()
        }
    }
    #[test]
    fn magnus_reference() {
        assert!((dew(20., 50.).unwrap() - 9.26).abs() < 0.05);
    }
    #[test]
    fn dry_limit() {
        assert_eq!(dew(20., 0.), None);
        assert_eq!(Setup { rh: 0., ..sample() }.readings()[0].rh, 0.);
    }
    #[test]
    fn saturated_limit() {
        assert_eq!(dew(20., 100.), Some(20.));
    }
    #[test]
    fn single_condenses() {
        assert!(
            Setup {
                glass: 0,
                ..sample()
            }
            .readings()[0]
                .wet
        );
    }
    #[test]
    fn triple_ok() {
        assert!(
            Setup {
                glass: 4,
                ..sample()
            }
            .readings()
            .iter()
            .all(|r| !r.wet && !r.mold)
        );
    }
    #[test]
    fn decreasing_humidity_cannot_worsen() {
        let s = sample();
        for rh in 1..=100 {
            for (lo, hi) in (Setup {
                rh: (rh - 1) as f64,
                ..s
            })
            .readings()
            .iter()
            .zip((Setup { rh: rh as f64, ..s }).readings())
            {
                assert!(lo.rh <= hi.rh && (!lo.wet || hi.wet));
            }
        }
    }
    #[test]
    fn warm_outdoors_does_not_condense() {
        assert!(
            (Setup {
                outside: 25.,
                rh: 100.,
                ..sample()
            })
            .readings()
            .iter()
            .all(|r| !r.wet)
        );
    }
    #[test]
    fn inverse_matches_threshold() {
        let s = sample();
        let max = s.limit(1.);
        let cold = s.readings()[s.coldest()].temp;
        assert!((cold - dew(s.inside, max).unwrap()).abs() < 1e-10);
    }
    #[test]
    fn malformed_inputs_are_safe() {
        assert!(Setup::decode("v1,NaN,-7,5,99,0,1,1").is_none());
        assert!(
            (Setup {
                inside: f64::NAN,
                glass: usize::MAX,
                ..sample()
            })
            .readings()[0]
                .temp
                .is_finite()
        );
    }
    #[test]
    fn share_round_trip() {
        let s = sample();
        assert_eq!(Setup::decode(&s.encode()), Some(s));
    }
    #[test]
    fn bridge_is_colder_in_winter() {
        let s = sample();
        assert!(s.readings()[4].temp < (Setup { corner: false, ..s }).readings()[4].temp);
    }
    #[test]
    fn mold_limit_matches_surface_rh() {
        let s = sample();
        let lim = s.limit(0.8);
        assert!(((Setup { rh: lim, ..s }).readings()[s.coldest()].rh - 80.).abs() < 1e-9);
    }
}
