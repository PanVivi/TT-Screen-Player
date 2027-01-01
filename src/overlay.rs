use super::Look;
use ab_glyph::{Font, FontArc, ScaleFont, point};
#[derive(Default)]
struct Layer {
    ink: Vec<(usize, u8)>,
    edge: Vec<(usize, u8)>,
    dark: bool,
}
impl Layer {
    fn dot(&mut self, x: i32, y: i32, a: u8) {
        if x > 1 && x < 1108 && y > 1 && y < 538 && a > 0 {
            let n = ((y * 1110 + x) * 3) as usize;
            self.ink.push((n, a));
            for d in [-3, 3, -3330, 3330, 6663] {
                self.edge.push(((n as i32 + d) as usize, a / 2))
            }
        }
    }
    fn text(&mut self, font: &FontArc, x: f32, y: f32, h: f32, s: &str) -> f32 {
        let f = font.as_scaled(h);
        let mut pos = x;
        for ch in s.chars() {
            let id = f.glyph_id(ch);
            if let Some(g) = font.outline_glyph(id.with_scale_and_position(h, point(pos, y))) {
                let p = g.px_bounds().min;
                g.draw(|dx, dy, a| {
                    self.dot(
                        p.x as i32 + dx as i32,
                        p.y as i32 + dy as i32,
                        (255. * a) as u8,
                    )
                })
            }
            pos += f.h_advance(id)
        }
        pos
    }
    fn icon(&mut self, i: usize, x: f32, y: f32, k: f32) {
        let w = [32., 44., 48.][i];
        let h = [32., 27., 18.][i];
        for dy in 0..(h * k) as i32 {
            for dx in 0..(w * k) as i32 {
                let a = dx as f32 / k;
                let b = dy as f32 / k;
                let r = a.min(w - a).min(b.min(h - b));
                let yes = match i {
                    0 => {
                        (4.0..6.5).contains(&r)
                            || (10.0..12.0).contains(&r)
                            || (r < 5.
                                && ((a % 6. < 2. && b.min(h - b) < 5.)
                                    || (b % 6. < 2. && a.min(w - a) < 5.)))
                    }
                    1 => {
                        r < 2.4
                            || [12., 32.].iter().any(|cx| {
                                let d = (a - cx).hypot(b - 13.5);
                                (6.0..8.5).contains(&d) || d < 2.5
                            })
                    }
                    _ => r < 2.5 || (b > 12. && a % 5. < 2.),
                };
                if yes {
                    self.dot(x as i32 + dx, y as i32 + dy, 255)
                }
            }
        }
    }
    fn paint(&mut self, b: &mut [u8], look: Look) {
        if look.auto {
            let mut sum = 0u64;
            let mut n = 0;
            for &(p, _) in self.ink.iter().step_by(13) {
                sum += b[p] as u64 * 3 + b[p + 1] as u64 * 6 + b[p + 2] as u64;
                n += 10
            }
            if sum > n * 155 {
                self.dark = true
            } else if sum < n * 112 {
                self.dark = false
            }
        }
        let c = if look.auto {
            [if self.dark { 10 } else { 255 }; 3]
        } else {
            look.color
        };
        let edge = if c.iter().map(|v| *v as u32).sum::<u32>() > 360 {
            [0; 3]
        } else {
            [255; 3]
        };
        for (pixels, color) in [(&self.edge, edge), (&self.ink, c)] {
            for &(p, a) in pixels {
                for j in 0..3 {
                    b[p + j] = ((b[p + j] as u32 * (255 - a as u32) + color[j] as u32 * a as u32)
                        / 255) as u8
                }
            }
        }
    }
}
pub struct Overlay {
    font: FontArc,
    zh: FontArc,
    look: Look,
    layers: [Layer; 3],
}
impl Overlay {
    pub fn new() -> super::R<Self> {
        Ok(Self {
            font: super::runtime::font(&[
                "arialbd.ttf",
                "segoeuib.ttf",
                "arial.ttf",
                "segoeui.ttf",
            ])?,
            zh: super::runtime::font(&[
                "msyhbd.ttc",
                "msyh.ttc",
                "simhei.ttf",
                "simsun.ttc",
                "Deng.ttf",
                "arial.ttf",
                "segoeui.ttf",
            ])?,
            look: Default::default(),
            layers: Default::default(),
        })
    }
    pub fn build(&mut self, v: &[String; 3], look: Look) {
        self.look = look;
        for (i, l) in self.layers.iter_mut().enumerate() {
            l.ink.clear();
            l.edge.clear();
            if look.pos == 4 {
                continue;
            }
            let a: Vec<_> = v[i].split_whitespace().collect();
            let vertical = look.pos == 2 || look.pos == 3;
            let k = look.scale[i] as f32 / 100. * if vertical { 0.75 } else { 1. };
            let ky = if vertical { k.min(0.84) } else { k };
            let x = match look.pos {
                2 => 20.,
                3 => 1090. - k * 238.,
                _ => [20., 348., 684.][i],
            };
            let y = match look.pos {
                1 => 522. - ky * 190.,
                2 | 3 => i as f32 * 178. + (180. - ky * 190.) / 2.,
                _ => 18.,
            };
            let end = l.text(&self.font, x, y + ky * 37., k.min(ky * 1.12) * 41., a[0]);
            l.icon(i, end + 10. * k, y + ky * 26. - k * [16., 13., 9.][i], k);
            let (num, unit) = if i == 2 {
                (a[1].trim_end_matches('%'), "%")
            } else {
                (a[2].trim_end_matches("°C"), "°C")
            };
            let h = if num.len() > 2 { 92. } else { 128. };
            let h = h * f32::min(1., ky * 1.13 / k);
            let end = l.text(&self.font, x - 3. * k, y + ky * 144., k * h, num);
            l.text(&self.font, end + 5. * k, y + ky * 144., k * 48., unit);
            if i < 2 {
                l.text(&self.zh, x, y + ky * 190., k * 24., "负载");
                l.text(&self.font, x + 102. * k, y + ky * 190., k * 25., a[1]);
            } else {
                l.text(&self.zh, x, y + ky * 190., k * 21., "已用");
                l.text(
                    &self.font,
                    x + 46. * k,
                    y + ky * 190.,
                    k * 22.,
                    &format!("{} GB", a[2]),
                );
            }
        }
    }
    pub fn paint(&mut self, b: &mut [u8]) {
        for l in &mut self.layers {
            l.paint(b, self.look)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn positions() {
        let mut o = Overlay::new().unwrap();
        let values = [
            "CPU 100% 100°C".into(),
            "GPU 100% 100°C".into(),
            "RAM 100% 128.0/128 GB".into(),
        ];
        for pos in 0..5 {
            for scale in [50, 100, 145] {
                o.build(
                    &values,
                    Look {
                        pos,
                        scale: [scale; 3],
                        auto: true,
                        ..Default::default()
                    },
                );
                if pos == 4 {
                    assert!(o.layers.iter().all(|l| l.ink.is_empty()));
                    continue;
                }
                let axis = |n: usize| if pos < 2 { n / 3 % 1110 } else { n / 3330 };
                for w in o.layers.windows(2) {
                    assert!(
                        w[0].ink.iter().map(|p| axis(p.0)).max()
                            < w[1].ink.iter().map(|p| axis(p.0)).min(),
                        "{pos} {scale}"
                    )
                }
                let mut frame = vec![255; 1110 * 540 * 3];
                o.paint(&mut frame);
                assert!(o.layers.iter().all(|l| l.dark));
                frame.fill(0);
                o.paint(&mut frame);
                assert!(o.layers.iter().all(|l| !l.dark));
            }
        }
    }
}
