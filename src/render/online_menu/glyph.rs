//! Pixel-snapped 24-unit symbols. Draw into the existing scaled canvas with no icon textures.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Glyph {
    Play,
    Search,
    Group,
    Grid,
    Sliders,
    Chat,
    Signal,
    User,
    Lock,
    Key,
    Car,
    Ban,
    Road,
    Book,
    Globe,
    Pencil,
    Eye,
    EyeOff,
    Pin,
    Flag,
    Copy,
    Star,
    Split,
    Power,
    Shield,
    Map,
    Arrow,
    Display,
    Tag,
    Info,
}

impl Glyph {
    // The sidebar has its own 32-unit grid, so circles, gaps and strokes stay
    // aligned at native resolution without scaling or caching a bitmap.
    pub(super) fn tab(self, c: &mut Canvas, cx: i32, cy: i32, ink: Rgba, bg: Rgba) {
        let (x, y) = (cx - 16, cy - 16);
        let (u, v) = (x as f32, y as f32);
        use Glyph::*;
        match self {
            Play => {
                c.fill_rounded_rect(x + 4, y + 6, 24, 17, 7., ink);
                for (a, b) in [(8., 5.), (24., 27.)] {
                    c.draw_line(u + a, v + 12., u + b, v + 21., 10., ink);
                }
                c.fill_rounded_rect(x + 5, y + 13, 9, 3, 1.5, bg);
                c.fill_rounded_rect(x + 8, y + 10, 3, 9, 1.5, bg);
                for (a, b) in [(20., 16.), (24., 12.)] {
                    c.fill_circle(u + a, v + b, 1.85, bg)
                }
            }
            Search => {
                c.stroke_circle(u + 13.5, v + 13.5, 10.5, 3., ink);
                c.draw_line(u + 21., v + 21., u + 29., v + 29., 3.3, ink);
            }
            Group => {
                c.fill_circle(u + 23., v + 11., 4.8, ink);
                c.fill_rounded_rect_corners(x + 16, y + 18, 15, 10, 7., 7., 2., 2., ink);
                c.fill_circle(u + 11., v + 9., 7.6, bg);
                c.fill_circle(u + 11., v + 9., 5.8, ink);
                c.fill_rounded_rect_corners(x, y + 15, 24, 14, 9., 9., 2., 2., bg);
                c.fill_rounded_rect_corners(x + 1, y + 17, 21, 11, 8., 8., 2., 2., ink);
            }
            Grid => {
                for a in [2, 18] {
                    for b in [2, 18] {
                        c.fill_rounded_rect(x + a, y + b, 12, 12, 3., ink)
                    }
                }
            }
            Sliders => {
                for (i, dx) in [11., 22., 9.].into_iter().enumerate() {
                    let dy = v + 6. + 10. * i as f32;
                    c.draw_line(u + 3., dy, u + 29., dy, 2.7, ink);
                    c.fill_circle(u + dx, dy, 4., ink);
                }
            }
            Chat => {
                c.fill_rounded_rect(x + 2, y + 4, 28, 21, 6., ink);
                c.fill_triangle(
                    (u + 6., v + 23.),
                    (u + 6., v + 30.),
                    (u + 15., v + 23.),
                    ink,
                );
                for a in [9., 16., 23.] {
                    c.fill_circle(u + a, v + 14.5, 1.9, bg)
                }
            }
            Signal => {
                for (i, h) in [8, 14, 20, 26].into_iter().enumerate() {
                    c.fill_rounded_rect(x + 3 + i as i32 * 7, y + 29 - h, 5, h, 1.5, ink);
                }
            }
            _ => self.draw(c, cx, cy, ink, bg),
        }
    }

    pub(super) fn draw(self, canvas: &mut Canvas, cx: i32, cy: i32, color: Rgba, ground: Rgba) {
        let x = cx - 12;
        let y = cy - 12;
        let (u, v) = (x as f32, y as f32);
        let path = |a: &mut Canvas, p: &[(i32, i32)]| {
            for pair in p.windows(2) {
                let [(x0, y0), (x1, y1)] = [pair[0], pair[1]];
                a.draw_line(
                    (x + x0) as f32,
                    (y + y0) as f32,
                    (x + x1) as f32,
                    (y + y1) as f32,
                    2.,
                    color,
                );
            }
        };
        let stroke = |a: &mut Canvas, dx, dy, w, h, r| {
            a.stroke_rounded_rect(x + dx, y + dy, w, h, r, r, r, r, 2., color)
        };
        let dot = |a: &mut Canvas, dx: f32, dy: f32, r| a.fill_circle(u + dx, v + dy, r, color);
        let ring =
            |a: &mut Canvas, dx: f32, dy: f32, r| a.stroke_circle(u + dx, v + dy, r, 2., color);
        use Glyph::*;
        match self {
            Play => {
                canvas.fill_rounded_rect(x + 3, y + 5, 18, 12, 5., color);
                canvas.draw_line(u + 6., v + 10., u + 4., v + 16., 7., color);
                canvas.draw_line(u + 18., v + 10., u + 20., v + 16., 7., color);
                canvas.fill_rect(x + 5, y + 10, 6, 2, ground);
                canvas.fill_rect(x + 7, y + 8, 2, 6, ground);
                for (a, b) in [(15., 12.), (18., 9.)] {
                    canvas.fill_circle(u + a, v + b, 1.35, ground);
                }
            }
            Search => {
                ring(canvas, 10., 10., 7.);
                path(canvas, &[(15, 15), (21, 21)])
            }
            Group => {
                dot(canvas, 9., 8., 4.);
                dot(canvas, 17., 9., 3.);
                canvas.fill_rounded_rect_corners(x + 1, y + 14, 16, 7, 6., 6., 1., 1., color);
                canvas.fill_rounded_rect_corners(x + 14, y + 14, 9, 7, 1., 5., 1., 1., color);
                canvas.draw_line(u + 15.5, v + 14., u + 18., v + 20.5, 1.8, ground);
            }
            User => {
                dot(canvas, 12., 7., 4.5);
                canvas.fill_rounded_rect_corners(x + 3, y + 13, 18, 9, 8., 8., 2., 2., color);
            }
            Grid => {
                for dx in [2, 13] {
                    for dy in [2, 13] {
                        canvas.fill_rounded_rect(x + dx, y + dy, 9, 9, 2.5, color);
                    }
                }
            }
            Sliders => {
                for (i, dx) in [9, 16, 7].into_iter().enumerate() {
                    let dy = 5 + 7 * i as i32;
                    path(canvas, &[(3, dy), (21, dy)]);
                    dot(canvas, dx as f32, dy as f32, 3.);
                }
            }
            Chat => {
                canvas.fill_rounded_rect(x + 2, y + 3, 20, 15, 4., color);
                canvas.fill_triangle(
                    (u + 5., v + 17.),
                    (u + 5., v + 22.),
                    (u + 12., v + 17.),
                    color,
                );
                for dx in [7., 12., 17.] {
                    canvas.fill_circle(u + dx, v + 10.5, 1.35, ground);
                }
            }
            Signal => {
                for (i, ht) in [6, 10, 14, 18].into_iter().enumerate() {
                    canvas.fill_rounded_rect(x + 2 + 5 * i as i32, y + 21 - ht, 4, ht, 1.3, color);
                }
            }
            Lock => {
                ring(canvas, 12., 8., 5.);
                canvas.fill_rounded_rect(x + 3, y + 10, 18, 12, 3., color);
                canvas.fill_rounded_rect(x + 11, y + 14, 2, 5, 1., ground);
            }
            Key => {
                ring(canvas, 8., 15., 5.5);
                path(canvas, &[(12, 11), (20, 3), (22, 5)]);
                path(canvas, &[(17, 6), (20, 9)])
            }
            Car => {
                path(canvas, &[(3, 12), (6, 5), (18, 5), (21, 12)]);
                canvas.fill_rounded_rect(x + 1, y + 10, 22, 9, 3., color);
                for dx in [4, 17] {
                    canvas.fill_rounded_rect(x + dx - 1, y + 17, 4, 5, 1.5, color);
                    canvas.fill_circle(u + dx as f32 + 1., v + 14., 1.65, ground);
                }
            }
            Ban => {
                ring(canvas, 12., 12., 9.);
                path(canvas, &[(6, 6), (18, 18)]);
            }
            Road => {
                path(canvas, &[(2, 20), (8, 4), (16, 4), (22, 20), (2, 20)]);
                for dy in [7, 14] {
                    canvas.fill_rect(x + 11, y + dy, 2, 4, color)
                }
            }
            Book => {
                stroke(canvas, 2, 4, 20, 16, 3.);
                path(canvas, &[(12, 5), (12, 19)]);
                for dx in [6, 15] {
                    path(canvas, &[(dx, 9), (dx + 3, 9)]);
                    path(canvas, &[(dx, 13), (dx + 3, 13)])
                }
            }
            Globe => {
                ring(canvas, 12., 12., 9.5);
                stroke(canvas, 7, 2, 10, 20, 5.);
                path(canvas, &[(3, 12), (21, 12)])
            }
            Pencil => path(
                canvas,
                &[
                    (4, 15),
                    (16, 3),
                    (21, 8),
                    (9, 20),
                    (3, 21),
                    (4, 15),
                    (9, 20),
                ],
            ),
            Eye | EyeOff => {
                // Both arcs share the same centre as the pupil and the hit target.
                for side in [-1., 1.] {
                    let mut prev = (u + 1., v + 12.);
                    for i in 1..=16 {
                        let t = i as f32 / 8. - 1.;
                        let pt = (u + 12. + t * 11., v + 12. + side * 7. * (1. - t * t));
                        canvas.draw_line(prev.0, prev.1, pt.0, pt.1, 1.9, color);
                        prev = pt;
                    }
                }
                ring(canvas, 12., 12., 3.2);
                if matches!(self, EyeOff) {
                    for (width, ink) in [(5., ground), (2., color)] {
                        canvas.draw_line(u + 3., v + 3., u + 21., v + 21., width, ink);
                    }
                }
            }
            Pin => {
                dot(canvas, 12., 9., 8.);
                canvas.fill_triangle(
                    (u + 5., v + 13.),
                    (u + 19., v + 13.),
                    (u + 12., v + 22.),
                    color,
                );
                canvas.fill_circle(u + 12., v + 9., 3., ground);
            }
            Flag => path(
                canvas,
                &[(5, 22), (5, 3), (20, 3), (17, 8), (20, 13), (5, 13)],
            ),
            Copy => {
                stroke(canvas, 8, 8, 14, 14, 3.);
                path(canvas, &[(5, 16), (2, 16), (2, 2), (16, 2), (16, 5)])
            }
            Star => path(
                canvas,
                &[
                    (12, 2),
                    (15, 9),
                    (22, 9),
                    (17, 14),
                    (18, 21),
                    (12, 17),
                    (6, 21),
                    (7, 14),
                    (2, 9),
                    (9, 9),
                    (12, 2),
                ],
            ),
            Split => {
                path(canvas, &[(3, 6), (6, 6), (17, 18), (21, 18), (18, 15)]);
                path(canvas, &[(3, 18), (6, 18), (17, 6), (21, 6), (18, 3)])
            }
            Power => {
                ring(canvas, 12., 13., 8.5);
                canvas.fill_rect(x + 8, y + 2, 8, 5, ground);
                path(canvas, &[(12, 2), (12, 12)])
            }
            Shield => path(
                canvas,
                &[
                    (12, 2),
                    (20, 5),
                    (20, 12),
                    (18, 17),
                    (12, 22),
                    (6, 17),
                    (4, 12),
                    (4, 5),
                    (12, 2),
                ],
            ),
            Map => path(
                canvas,
                &[
                    (3, 6),
                    (9, 3),
                    (15, 6),
                    (21, 3),
                    (21, 18),
                    (15, 21),
                    (9, 18),
                    (3, 21),
                    (3, 6),
                ],
            ),
            Arrow => path(canvas, &[(3, 12), (21, 12), (14, 5), (21, 12), (14, 19)]),
            Display => {
                stroke(canvas, 2, 3, 20, 15, 3.);
                path(canvas, &[(8, 21), (16, 21)])
            }
            Tag => {
                stroke(canvas, 2, 5, 20, 14, 6.);
                dot(canvas, 8., 12., 2.);
                path(canvas, &[(13, 12), (17, 12)])
            }
            Info => {
                ring(canvas, 12., 12., 9.);
                dot(canvas, 12., 8., 1.4);
                path(canvas, &[(12, 12), (12, 16)])
            }
        }
    }
}
