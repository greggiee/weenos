use crate::paint::*;
use std::time::Instant;
pub struct Game {
    pub pos: f64,
    pub left: bool,
    pub right: bool,
    pub score: usize,
    pub dead: bool,
    pub playing: bool,
    rows: Vec<(f64, usize)>,
    seed: u32,
    previous: Instant,
}
impl Game {
    pub fn new() -> Self {
        Self {
            pos: 0.,
            left: false,
            right: false,
            score: 0,
            dead: false,
            playing: false,
            rows: vec![(0., 1)],
            seed: 97,
            previous: Instant::now(),
        }
    }
    pub fn start(&mut self) {
        *self = Self::new();
        self.playing = true;
    }
    pub fn tick(&mut self) {
        let dt = self.previous.elapsed().as_secs_f64().min(0.1);
        self.previous = Instant::now();
        if !self.playing {
            return;
        }
        self.pos = (self.pos + dt * (self.right as i32 - self.left as i32) as f64 * 2.9).clamp(-1., 1.);
        for (depth, gap) in &mut self.rows {
            let before = *depth;
            *depth += dt * (0.39 + (self.score as f64 * 0.012).min(0.49));
            if before < 0.86 && *depth >= 0.86 {
                if (self.pos - (*gap as f64 - 1.) * 0.72).abs() > 0.39 {
                    self.dead = true;
                    self.playing = false;
                    return;
                }
                self.score += 1;
            }
        }
        self.rows.retain(|(d, _)| *d < 1.12);
        if self.rows.last().is_none_or(|(d, _)| *d > 0.64) {
            self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
            self.rows.push((0., (self.seed >> 16) as usize % 3));
        }
    }
    pub fn draw(&self, c: &Canvas, record: usize, hu: bool) {
        c.grad(0., 0., 1280., 768., 0., 0x080e33, 1., 0x982981, 1., false);
        for n in 0..94 {
            c.dot(
                ((n * 719) % 1280) as f64,
                ((n * 83) % 291) as f64,
                if n % 4 == 0 { 1.4 } else { 0.8 },
                0xffeef3,
                0.7,
            )
        }
        c.grad(555., 98., 170., 170., 85., 0xffefa0, 1., 0xff5e79, 1., false);
        for i in 0..17 {
            let x = (i * 86) as f64;
            c.path(
                &[(x - 120., 270.), (x, 140. + (i * 53 % 94) as f64), (x + 120., 270.)],
                0x291949,
                1.,
                0.,
            )
        }
        c.grad(0., 266., 1280., 502., 0., 0x50215e, 1., 0x070b24, 1., false);
        for i in -5..=5 {
            c.line(
                640. + i as f64 * 24.,
                266.,
                640. + i as f64 * 205.,
                768.,
                0x8c79fe,
                0.58,
                2.,
            )
        }
        for i in 0..19 {
            let y = 266. + (i * i) as f64 * 1.52;
            c.line(0., y, 1280., y, 0xb47cfa, 0.43, 1.3)
        }
        for &(d, gap) in self.rows.iter().rev() {
            let y = 266. + d * d * 477.;
            let f = 0.1 + 0.9 * d * d;
            for i in 0..3 {
                let x = 640. + (i as f64 - 1.) * 373. * f;
                if i != gap {
                    c.grad(
                        x - 173. * f,
                        y - 121. * f,
                        346. * f,
                        127. * f,
                        12. * f,
                        0xff796d,
                        1.,
                        0xc91564,
                        0.78,
                        false,
                    );
                    c.edge(
                        x - 173. * f,
                        y - 121. * f,
                        346. * f,
                        127. * f,
                        12. * f,
                        0xffbf94,
                        1.,
                        4. * f,
                    );
                    for off in [-1., 1.] {
                        c.line(
                            x - 25. * f,
                            y - 85. * f + 25. * off * f,
                            x + 25. * f,
                            y - 85. * f - 25. * off * f,
                            WHITE,
                            0.9,
                            6. * f,
                        )
                    }
                } else {
                    c.path(
                        &[(x - 49. * f, y - 38. * f), (x, y - 87. * f), (x + 49. * f, y - 38. * f)],
                        0x62ffde,
                        1.,
                        10. * f,
                    );
                }
            }
        }
        let x = 640. + self.pos * 395.;
        for side in [-1., 1.] {
            c.grad(
                x + side * 22. - 6.,
                627.,
                12.,
                125.,
                5.,
                0x45f4ff,
                1.,
                0x74c9ff,
                0.,
                false,
            )
        }
        c.path(
            &[(x, 552.), (x + 76., 655.), (x, 630.), (x - 76., 655.)],
            0xf4f8ff,
            1.,
            0.,
        );
        c.path(
            &[(x, 573.), (x + 23., 626.), (x, 615.), (x - 23., 626.)],
            0x6681ee,
            1.,
            0.,
        );
        c.txt(56., 95., "ORBIT  /  RUSH", 18., 1, WHITE);
        c.center(640., 108., &format!("{:03}", self.score), 47., 1, WHITE);
        c.txt(1078., 95., &format!("BEST   {:03}", record), 18., 1, WHITE);
        if !self.playing {
            c.rect(343., 290., 594., 205., 35., 0x0b102b, 0.94);
            c.edge(343., 290., 594., 205., 35., WHITE, 0.34, 1.);
            c.center(
                640.,
                350.,
                if self.dead {
                    if hu {
                        "Vége a futamnak"
                    } else {
                        "Run complete"
                    }
                } else {
                    "Orbit Rush"
                },
                34.,
                1,
                WHITE,
            );
            c.center(
                640.,
                392.,
                if hu {
                    "A / D  vagy  ←  →     Repülj át a szabad sávon!"
                } else {
                    "A / D  or  ←  →     Fly through the open lane!"
                },
                18.,
                0,
                PALE,
            );
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn score_then_crash() {
        let mut g = Game::new();
        g.start();
        g.rows[0].0 = 0.859;
        g.previous -= std::time::Duration::from_millis(40);
        g.tick();
        assert_eq!(g.score, 1);
        g.rows = vec![(0.85, 0)];
        g.previous -= std::time::Duration::from_millis(60);
        g.tick();
        assert!(g.dead);
    }
}
