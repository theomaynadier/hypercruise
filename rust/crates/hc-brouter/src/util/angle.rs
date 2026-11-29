//! Angle entre trois points et son cosinus (`CheapAngleMeter.java`).

use super::cheap_ruler::lon_lat_to_meter_scales;

#[derive(Clone, Copy, Debug, Default)]
pub struct CheapAngleMeter {
    pub cos_angle: f64,
}

impl CheapAngleMeter {
    pub fn calc_angle(&mut self, lon0: i32, lat0: i32, lon1: i32, lat1: i32, lon2: i32, lat2: i32) -> f64 {
        let [lon2m, lat2m] = lon_lat_to_meter_scales(lat1);
        let dx10 = (lon1 - lon0) as f64 * lon2m;
        let dy10 = (lat1 - lat0) as f64 * lat2m;
        let dx21 = (lon2 - lon1) as f64 * lon2m;
        let dy21 = (lat2 - lat1) as f64 * lat2m;
        let dd = ((dx10 * dx10 + dy10 * dy10) * (dx21 * dx21 + dy21 * dy21)).sqrt();
        if dd == 0.0 {
            self.cos_angle = 1.0;
            return 0.0;
        }
        let mut sinp = (dy10 * dx21 - dx10 * dy21) / dd;
        let cosp = (dy10 * dy21 + dx10 * dx21) / dd;
        self.cos_angle = cosp;
        let mut offset = 0.0;
        let mut s2 = sinp * sinp;
        if s2 > 0.5 {
            if sinp > 0.0 {
                offset = 90.0;
                sinp = -cosp;
            } else {
                offset = -90.0;
                sinp = cosp;
            }
            s2 = cosp * cosp;
        } else if cosp < 0.0 {
            sinp = -sinp;
            offset = if sinp > 0.0 { -180.0 } else { 180.0 };
        }
        offset + sinp * (57.4539 + s2 * (9.57565 + s2 * (4.30904 + s2 * 2.56491)))
    }
}

pub fn get_angle(lon1: i32, lat1: i32, lon2: i32, lat2: i32) -> f64 {
    let xdiff = (lat2 - lat1) as f64;
    let ydiff = (lon2 - lon1) as f64;
    ydiff.atan2(xdiff).to_degrees()
}

pub fn get_direction(lon1: i32, lat1: i32, lon2: i32, lat2: i32) -> f64 {
    normalize(get_angle(lon1, lat1, lon2, lat2))
}

pub fn normalize(a: f64) -> f64 {
    if a >= 360.0 {
        a - 360.0 * ((a / 360.0) as i32) as f64
    } else if a < 0.0 {
        a - 360.0 * (((a / 360.0) as i32) - 1) as f64
    } else {
        a
    }
}

pub fn difference_from_direction(b1: f64, b2: f64) -> f64 {
    let mut r = (b2 - b1) % 360.0;
    if r < -180.0 {
        r += 360.0;
    }
    if r >= 180.0 {
        r -= 360.0;
    }
    r.abs()
}
