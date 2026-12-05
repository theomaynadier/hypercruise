//! Distances approchées (`CheapRuler.java`, d'après mapbox/cheap-ruler).
//!
//! Coordonnées entières BRouter : `ilon = (lon + 180) * 1e6`, `ilat = (lat + 90) * 1e6`.

use std::sync::OnceLock;

pub const ILATLNG_TO_LATLNG: f64 = 1e-6;
pub const KILOMETERS_TO_METERS: f64 = 1000.0;
pub const DEG_TO_RAD: f64 = std::f64::consts::PI / 180.0;
const SCALE_CACHE_LENGTH: usize = 1800;
const SCALE_CACHE_INCREMENT: i32 = 100_000;

fn calc_kx_ky_from_ilat(ilat: i32) -> [f64; 2] {
    let lat = DEG_TO_RAD * (ilat as f64 * ILATLNG_TO_LATLNG - 90.0);
    let cos = lat.cos();
    let cos2 = 2.0 * cos * cos - 1.0;
    let cos3 = 2.0 * cos * cos2 - cos;
    let cos4 = 2.0 * cos * cos3 - cos2;
    let cos5 = 2.0 * cos * cos4 - cos3;
    [
        (111.41513 * cos - 0.09455 * cos3 + 0.00012 * cos5) * ILATLNG_TO_LATLNG * KILOMETERS_TO_METERS,
        (111.13209 - 0.56605 * cos2 + 0.0012 * cos4) * ILATLNG_TO_LATLNG * KILOMETERS_TO_METERS,
    ]
}

fn cache() -> &'static [[f64; 2]] {
    static C: OnceLock<Vec<[f64; 2]>> = OnceLock::new();
    C.get_or_init(|| {
        (0..SCALE_CACHE_LENGTH as i32).map(|i| calc_kx_ky_from_ilat(i * SCALE_CACHE_INCREMENT + SCALE_CACHE_INCREMENT / 2)).collect()
    })
}

/// Échelles [lon→m, lat→m] pour une latitude entière.
#[inline]
pub fn lon_lat_to_meter_scales(ilat: i32) -> [f64; 2] {
    // Bornée : une latitude hors du globe (donnée corrompue) donne l'échelle du bord, pas une panique.
    let c = cache();
    c[((ilat / SCALE_CACHE_INCREMENT).max(0) as usize).min(c.len() - 1)]
}

pub fn distance(ilon1: i32, ilat1: i32, ilon2: i32, ilat2: i32) -> f64 {
    let k = lon_lat_to_meter_scales((ilat1 + ilat2) >> 1);
    let dlon = (ilon1 - ilon2) as f64 * k[0];
    let dlat = (ilat1 - ilat2) as f64 * k[1];
    (dlat * dlat + dlon * dlon).sqrt()
}

pub fn destination(lon1: i32, lat1: i32, distance: f64, angle: f64) -> [i32; 2] {
    let k = lon_lat_to_meter_scales(lat1);
    let angle = 90.0 - angle;
    let st = (angle * std::f64::consts::PI / 180.0).sin();
    let ct = (angle * std::f64::consts::PI / 180.0).cos();
    [(0.5 + lon1 as f64 + ct * distance / k[0]) as i32, (0.5 + lat1 as f64 + st * distance / k[1]) as i32]
}

#[cfg(test)]
mod tests {
    #[test]
    fn pau_biarritz_a_vol_d_oiseau() {
        let p = |lon: f64, lat: f64| (((lon + 180.0) * 1e6) as i32, ((lat + 90.0) * 1e6) as i32);
        let (a, b) = (p(-0.356401, 43.318236), p(-1.558755, 43.483364));
        let d = super::distance(a.0, a.1, b.0, b.1);
        assert!((d - 98_500.0).abs() < 1500.0, "{d}");
    }
}
