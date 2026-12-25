//! Line-chart geometry for the app's SVG charts (sales, reports, USD rate log).

/// One drawn chart: smooth line path, closed area path, point positions and the value range.
#[derive(Debug, Clone, PartialEq)]
pub struct Plot {
    pub line: String,
    pub area: String,
    pub pts: Vec<(f32, f32)>,
    pub lo: f64,
    pub hi: f64,
}

/// Lay out `vals` in a `w`x`h` box. `from_zero` keeps 0 as the floor (money);
/// otherwise the range hugs min..max (rates), so small moves stay visible.
#[must_use]
pub fn plot(vals: &[f64], w: f32, h: f32, pad: f32, from_zero: bool) -> Plot {
    let empty = Plot { line: String::new(), area: String::new(), pts: Vec::new(), lo: 0.0, hi: 0.0 };
    if vals.is_empty() {
        return empty;
    }
    let max = vals.iter().copied().fold(f64::MIN, f64::max);
    let min = vals.iter().copied().fold(f64::MAX, f64::min);
    let (mut lo, mut hi) = if from_zero { (0.0_f64.min(min), max) } else { (min, max) };
    if hi - lo < 1e-9 {
        let d = if hi.abs() > 1e-9 { hi.abs() * 0.05 } else { 1.0 };
        hi += d;
        if !from_zero {
            lo -= d;
        }
    } else if from_zero {
        hi += (hi - lo) * 0.08; // headroom so the peak dot is not cut off
    } else {
        let d = (hi - lo) * 0.12;
        hi += d;
        lo -= d;
    }
    let n = vals.len();
    let x_of = |i: usize| {
        if n == 1 {
            w / 2.0
        } else {
            pad + (w - 2.0 * pad) * i as f32 / (n - 1) as f32
        }
    };
    let y_of = |v: f64| h - pad - (h - 2.0 * pad) * ((v - lo) / (hi - lo)) as f32;
    let pts: Vec<(f32, f32)> = vals.iter().enumerate().map(|(i, v)| (x_of(i), y_of(*v))).collect();
    // One point: a flat line across the box.
    let path_pts = if n == 1 { vec![(pad, pts[0].1), (w - pad, pts[0].1)] } else { pts.clone() };
    let mut line = format!("M{:.1} {:.1}", path_pts[0].0, path_pts[0].1);
    for i in 1..path_pts.len() {
        // Catmull-Rom to cubic Bezier; control y clamped so the curve never leaves the box.
        let p0 = path_pts[i.saturating_sub(2)];
        let (p1, p2) = (path_pts[i - 1], path_pts[i]);
        let p3 = *path_pts.get(i + 1).unwrap_or(&p2);
        let cy = |y: f32| y.clamp(pad, h - pad);
        let c1 = (p1.0 + (p2.0 - p0.0) / 6.0, cy(p1.1 + (p2.1 - p0.1) / 6.0));
        let c2 = (p2.0 - (p3.0 - p1.0) / 6.0, cy(p2.1 - (p3.1 - p1.1) / 6.0));
        line.push_str(&format!(" C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}", c1.0, c1.1, c2.0, c2.1, p2.0, p2.1));
    }
    let last = path_pts[path_pts.len() - 1];
    let area = format!("{line} L{:.1} {:.1} L{:.1} {:.1} Z", last.0, h - pad, path_pts[0].0, h - pad);
    Plot { line, area, pts, lo, hi }
}

/// Short axis label: 95400 -> "95.4K", 1250000 -> "1.25M", 12.5 -> "12.5".
#[must_use]
pub fn compact(v: f64) -> String {
    let a = v.abs();
    let (x, suf) = if a >= 1e9 {
        (v / 1e9, "B")
    } else if a >= 1e6 {
        (v / 1e6, "M")
    } else if a >= 1e4 {
        (v / 1e3, "K")
    } else {
        (v, "")
    };
    let s = format!("{x:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    format!("{s}{suf}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plot_scales_and_handles_edges() {
        let p = plot(&[0.0, 5.0, 10.0], 100.0, 40.0, 2.0, true);
        assert_eq!(p.pts.len(), 3);
        assert!((p.pts[0].1 - 38.0).abs() < 0.01 && p.pts[2].1 < p.pts[1].1 && p.pts[2].1 > 2.0);
        assert!(p.line.starts_with("M2.0 38.0") && p.area.ends_with('Z'));
        assert!(plot(&[], 10.0, 10.0, 1.0, true).line.is_empty());
        // One value and flat series still draw a line inside the box.
        let one = plot(&[7.0], 100.0, 40.0, 2.0, false);
        assert_eq!(one.pts.len(), 1);
        assert!(one.line.contains('C') && one.lo < 7.0 && one.hi > 7.0);
        let flat = plot(&[3.0, 3.0], 100.0, 40.0, 2.0, true);
        assert!(flat.pts.iter().all(|p| p.1 > 2.0 && p.1 < 38.0));
        // Rates hug their own range: 90k vs 95k are far apart vertically.
        let r = plot(&[90000.0, 95000.0], 100.0, 40.0, 2.0, false);
        assert!(r.pts[0].1 - r.pts[1].1 > 20.0);
        for c in r.line.split(|c: char| c == ' ' || c == 'M' || c == 'C').filter(|s| !s.is_empty()) {
            let v: f32 = c.parse().unwrap();
            assert!((0.0..=100.0).contains(&v));
        }
    }

    #[test]
    fn compact_labels() {
        assert_eq!(compact(95400.0), "95.4K");
        assert_eq!(compact(1_250_000.0), "1.25M");
        assert_eq!(compact(12.5), "12.5");
        assert_eq!(compact(9999.0), "9999");
        assert_eq!(compact(0.0), "0");
    }
}
