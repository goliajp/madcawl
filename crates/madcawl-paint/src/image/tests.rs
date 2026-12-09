use super::*;

fn view(w: f32, h: f32) -> RectF {
    RectF {
        x: 0.0,
        y: 0.0,
        w,
        h,
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> RectF {
    RectF { x, y, w, h }
}

// an opaque image whose pixel (x, y) has blue x, green y
fn ramp(w: u32, h: u32) -> Image {
    let mut data = Vec::new();
    for y in 0..h {
        for x in 0..w {
            data.extend([x as u8, y as u8, 0, 255]);
        }
    }
    Image {
        width: w,
        height: h,
        data,
    }
}

// one picture drawn by a raster draw of its own
fn draw(
    canvas: &mut Canvas,
    view: RectF,
    scale: f32,
    rect: RectF,
    clip: Option<RectF>,
    img: &Image,
    alpha: u8,
) {
    Pictures::new(view, scale).draw(canvas, rect, clip, img, alpha);
}

fn canvas_of(data: &mut [u8], w: usize, h: usize) -> Canvas<'_> {
    Canvas {
        data,
        width: w,
        height: h,
        stride: w * 4,
    }
}

fn px(data: &[u8], w: usize, x: usize, y: usize) -> [u8; 4] {
    let i = (y * w + x) * 4;
    [data[i], data[i + 1], data[i + 2], data[i + 3]]
}

#[test]
fn one_to_one_copies_the_pixels() {
    let img = ramp(3, 2);
    let mut d = vec![0u8; 5 * 4 * 4];
    draw(
        &mut canvas_of(&mut d, 5, 4),
        view(5.0, 4.0),
        1.0,
        rect(1.0, 1.0, 3.0, 2.0),
        None,
        &img,
        255,
    );
    assert_eq!(px(&d, 5, 0, 0), [0, 0, 0, 0]);
    assert_eq!(px(&d, 5, 1, 1), [0, 0, 0, 255]);
    assert_eq!(px(&d, 5, 3, 2), [2, 1, 0, 255]);
    assert_eq!(px(&d, 5, 4, 2), [0, 0, 0, 0]);
}

#[test]
fn doubling_repeats_each_pixel() {
    let img = ramp(2, 2);
    let mut d = vec![0u8; 4 * 4 * 4];
    draw(
        &mut canvas_of(&mut d, 4, 4),
        view(2.0, 2.0),
        2.0,
        rect(0.0, 0.0, 2.0, 2.0),
        None,
        &img,
        255,
    );
    for (x, y) in [(0, 0), (1, 1), (2, 1), (3, 3)] {
        assert_eq!(px(&d, 4, x, y), [(x / 2) as u8, (y / 2) as u8, 0, 255]);
    }
}

#[test]
fn halving_averages_by_area() {
    // a 2x1 image of 0 and 255 blue into one pixel averages to 128 (127.5 rounded up)
    let img = Image {
        width: 2,
        height: 1,
        data: vec![0, 0, 0, 255, 255, 0, 0, 255],
    };
    let mut d = vec![0u8; 4];
    draw(
        &mut canvas_of(&mut d, 1, 1),
        view(1.0, 1.0),
        1.0,
        rect(0.0, 0.0, 1.0, 1.0),
        None,
        &img,
        255,
    );
    assert_eq!(px(&d, 1, 0, 0), [128, 0, 0, 255]);
    // three pixels into two: the middle one is split between them
    let img = Image {
        width: 3,
        height: 1,
        data: vec![0, 0, 0, 255, 90, 0, 0, 255, 180, 0, 0, 255],
    };
    let mut d = vec![0u8; 8];
    draw(
        &mut canvas_of(&mut d, 2, 1),
        view(2.0, 1.0),
        1.0,
        rect(0.0, 0.0, 2.0, 1.0),
        None,
        &img,
        255,
    );
    // (0 * 2 + 90 * 1) / 3 = 30 and (90 * 1 + 180 * 2) / 3 = 150
    assert_eq!(px(&d, 2, 0, 0), [30, 0, 0, 255]);
    assert_eq!(px(&d, 2, 1, 0), [150, 0, 0, 255]);
}

#[test]
fn clip_and_opacity() {
    let img = Image {
        width: 1,
        height: 1,
        data: vec![0, 0, 255, 255],
    };
    let mut d = vec![255u8; 4 * 4];
    let clip = rect(0.0, 0.0, 2.0, 1.0);
    draw(
        &mut canvas_of(&mut d, 4, 1),
        view(4.0, 1.0),
        1.0,
        rect(0.0, 0.0, 4.0, 1.0),
        Some(clip),
        &img,
        128,
    );
    // red at alpha 128 over white: 255 * 128 / 255 + 255 * 127 / 255
    assert_eq!(px(&d, 4, 0, 0), [127, 127, 255, 255]);
    assert_eq!(px(&d, 4, 1, 0), [127, 127, 255, 255]);
    assert_eq!(px(&d, 4, 2, 0), [255, 255, 255, 255]);
}

#[test]
fn far_and_empty_rectangles_draw_nothing() {
    let img = ramp(2, 2);
    let mut d = vec![7u8; 4 * 4 * 4];
    let mut c = canvas_of(&mut d, 4, 4);
    for r in [
        rect(10.0, 0.0, 4.0, 4.0),
        rect(0.0, 0.0, 0.0, 4.0),
        rect(0.0, 0.0, 0.2, 4.0),
        rect(f32::NAN, 0.0, 4.0, 4.0),
        rect(-1e30, -1e30, 1e30, 1e30),
    ] {
        draw(&mut c, view(4.0, 4.0), 1.0, r, None, &img, 255);
    }
    assert!(d.iter().all(|&v| v == 7));
}

#[test]
fn a_huge_rectangle_draws_only_what_shows() {
    let img = ramp(2, 1);
    let mut d = vec![0u8; 2 * 4];
    // the image's left pixel covers the first 1e6 device pixels
    draw(
        &mut canvas_of(&mut d, 2, 1),
        view(2.0, 1.0),
        1.0,
        rect(0.0, 0.0, 2e6, 1.0),
        None,
        &img,
        255,
    );
    assert_eq!(px(&d, 2, 1, 0), [0, 0, 0, 255]);
}

#[test]
fn place_snaps_to_whole_pixels() {
    let p = place(
        view(10.0, 10.0),
        2.0,
        rect(0.3, 0.3, 2.0, 2.0),
        None,
        (20, 20),
    )
    .unwrap();
    assert_eq!(p.whole, [1, 1, 5, 5]);
    let p = place(
        view(10.0, 10.0),
        1.0,
        rect(0.0, 0.0, 5.0, 5.0),
        Some(rect(1.0, 2.0, 2.0, 9.0)),
        (10, 10),
    )
    .unwrap();
    assert_eq!(p.shown, [1, 2, 3, 5]);
}

#[test]
fn past_the_averaging_budget_the_pixel_under_the_center_is_taken() {
    // four pixels of blue 0, 60, 120, 180 into one: averaged 90, under the center the third, 120
    let img = Image {
        width: 4,
        height: 1,
        data: [0u8, 60, 120, 180]
            .iter()
            .flat_map(|&b| [b, 0, 0, 255])
            .collect(),
    };
    let mut pictures = Pictures::new(view(2.0, 1.0), 1.0);
    pictures.left = 4;
    let mut d = vec![0u8; 8];
    let mut c = canvas_of(&mut d, 2, 1);
    pictures.draw(&mut c, rect(0.0, 0.0, 1.0, 1.0), None, &img, 255);
    assert_eq!(pictures.left, 0, "the four image pixels averaged");
    pictures.draw(&mut c, rect(1.0, 0.0, 1.0, 1.0), None, &img, 255);
    assert_eq!(px(&d, 2, 0, 0), [90, 0, 0, 255]);
    assert_eq!(px(&d, 2, 1, 0), [120, 0, 0, 255]);
    // a budget that cannot cover a picture is spent, so later ones do not average either
    let mut pictures = Pictures::new(view(1.0, 1.0), 1.0);
    pictures.left = 3;
    let mut d = vec![0u8; 4];
    pictures.draw(
        &mut canvas_of(&mut d, 1, 1),
        rect(0.0, 0.0, 1.0, 1.0),
        None,
        &img,
        255,
    );
    assert_eq!((px(&d, 1, 0, 0), pictures.left), ([120, 0, 0, 255], 0));
}

#[test]
fn input_that_is_not_premultiplied_saturates() {
    let img = Image {
        width: 1,
        height: 1,
        data: vec![255, 255, 255, 10],
    };
    let mut d = vec![255u8; 4];
    draw(
        &mut canvas_of(&mut d, 1, 1),
        view(1.0, 1.0),
        1.0,
        rect(0.0, 0.0, 1.0, 1.0),
        None,
        &img,
        255,
    );
    assert_eq!(px(&d, 1, 0, 0), [255, 255, 255, 255]);
}
