use image::{DynamicImage, GenericImageView, ImageBuffer, Luma, Rgba, RgbaImage};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct BlurResult {
    png_data: Vec<u8>,
    width: u32,
    height: u32,
}

#[wasm_bindgen]
impl BlurResult {
    #[wasm_bindgen(getter)]
    pub fn png_data(&self) -> Vec<u8> {
        self.png_data.clone()
    }
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u32 {
        self.width
    }
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u32 {
        self.height
    }
}

fn to_grayscale(img: &RgbaImage) -> Vec<f32> {
    img.pixels()
        .map(|p| 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32)
        .collect()
}

fn gaussian_blur_1d(src: &[f32], w: u32, h: u32, radius: u32) -> Vec<f32> {
    let r = radius as i32;
    let sigma = radius as f32 / 2.0;
    let mut kernel = Vec::with_capacity((2 * r + 1) as usize);
    let mut sum = 0.0f32;
    for i in -r..=r {
        let v = (-(i * i) as f32 / (2.0 * sigma * sigma)).exp();
        kernel.push(v);
        sum += v;
    }
    for v in kernel.iter_mut() {
        *v /= sum;
    }

    // Horizontal pass
    let mut tmp = vec![0.0f32; (w * h) as usize];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut acc = 0.0f32;
            for (ki, k) in kernel.iter().enumerate() {
                let sx = (x + ki as i32 - r).clamp(0, w as i32 - 1);
                acc += src[(y * w as i32 + sx) as usize] * k;
            }
            tmp[(y * w as i32 + x) as usize] = acc;
        }
    }

    // Vertical pass
    let mut dst = vec![0.0f32; (w * h) as usize];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut acc = 0.0f32;
            for (ki, k) in kernel.iter().enumerate() {
                let sy = (y + ki as i32 - r).clamp(0, h as i32 - 1);
                acc += tmp[(sy * w as i32 + x) as usize] * k;
            }
            dst[(y * w as i32 + x) as usize] = acc;
        }
    }
    dst
}

fn sobel_gradients(gray: &[f32], w: u32, h: u32) -> (Vec<f32>, Vec<f32>) {
    let mut gx = vec![0.0f32; (w * h) as usize];
    let mut gy = vec![0.0f32; (w * h) as usize];

    for y in 1..h as i32 - 1 {
        for x in 1..w as i32 - 1 {
            let idx = |dx: i32, dy: i32| ((y + dy) * w as i32 + (x + dx)) as usize;
            let sx = -gray[idx(-1, -1)] - 2.0 * gray[idx(-1, 0)] - gray[idx(-1, 1)]
                + gray[idx(1, -1)] + 2.0 * gray[idx(1, 0)] + gray[idx(1, 1)];
            let sy = -gray[idx(-1, -1)] - 2.0 * gray[idx(0, -1)] - gray[idx(1, -1)]
                + gray[idx(-1, 1)] + 2.0 * gray[idx(0, 1)] + gray[idx(1, 1)];
            let i = (y * w as i32 + x) as usize;
            gx[i] = sx;
            gy[i] = sy;
        }
    }
    (gx, gy)
}

fn canny_edges(gray: &[f32], w: u32, h: u32, low: f32, high: f32) -> Vec<u8> {
    let blurred = gaussian_blur_1d(gray, w, h, 2);
    let (gx, gy) = sobel_gradients(&blurred, w, h);

    let len = (w * h) as usize;
    let mut magnitude = vec![0.0f32; len];
    let mut direction = vec![0u8; len];

    for i in 0..len {
        magnitude[i] = (gx[i] * gx[i] + gy[i] * gy[i]).sqrt();
        let angle = gy[i].atan2(gx[i]).to_degrees();
        let a = if angle < 0.0 { angle + 180.0 } else { angle };
        direction[i] = if a < 22.5 || a >= 157.5 {
            0
        } else if a < 67.5 {
            1
        } else if a < 112.5 {
            2
        } else {
            3
        };
    }

    // Non-maximum suppression
    let mut nms = vec![0.0f32; len];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = (y * w + x) as usize;
            let m = magnitude[i];
            let (n1, n2) = match direction[i] {
                0 => (magnitude[i - 1], magnitude[i + 1]),
                1 => (
                    magnitude[((y - 1) * w + x + 1) as usize],
                    magnitude[((y + 1) * w + x - 1) as usize],
                ),
                2 => (
                    magnitude[((y - 1) * w + x) as usize],
                    magnitude[((y + 1) * w + x) as usize],
                ),
                _ => (
                    magnitude[((y - 1) * w + x - 1) as usize],
                    magnitude[((y + 1) * w + x + 1) as usize],
                ),
            };
            nms[i] = if m >= n1 && m >= n2 { m } else { 0.0 };
        }
    }

    // Double threshold + hysteresis
    let mut edges = vec![0u8; len];
    for i in 0..len {
        if nms[i] >= high {
            edges[i] = 255;
        } else if nms[i] >= low {
            edges[i] = 128;
        }
    }

    let mut changed = true;
    while changed {
        changed = false;
        for y in 1..h - 1 {
            for x in 1..w - 1 {
                let i = (y * w + x) as usize;
                if edges[i] == 128 {
                    let has_strong = [
                        edges[i - 1],
                        edges[i + 1],
                        edges[((y - 1) * w + x) as usize],
                        edges[((y + 1) * w + x) as usize],
                        edges[((y - 1) * w + x - 1) as usize],
                        edges[((y - 1) * w + x + 1) as usize],
                        edges[((y + 1) * w + x - 1) as usize],
                        edges[((y + 1) * w + x + 1) as usize],
                    ]
                    .iter()
                    .any(|&e| e == 255);
                    if has_strong {
                        edges[i] = 255;
                        changed = true;
                    }
                }
            }
        }
    }

    for e in edges.iter_mut() {
        if *e != 255 {
            *e = 0;
        }
    }
    edges
}

fn compute_saliency(img: &RgbaImage, edges: &[u8], w: u32, h: u32) -> Vec<f32> {
    let len = (w * h) as usize;
    let cx = w as f32 / 2.0;
    let cy = h as f32 / 2.0;
    let max_dist = ((cx * cx + cy * cy) as f32).sqrt();

    // Mean color
    let (mut mr, mut mg, mut mb) = (0.0f64, 0.0f64, 0.0f64);
    for p in img.pixels() {
        mr += p[0] as f64;
        mg += p[1] as f64;
        mb += p[2] as f64;
    }
    let n = len as f64;
    mr /= n;
    mg /= n;
    mb /= n;

    // Edge density via box filter (window = w/8)
    let win = (w.min(h) / 8).max(4) as i32;
    // Use integral image for edge density
    let mut integral = vec![0u32; (w + 1) as usize * (h + 1) as usize];
    let iw = (w + 1) as usize;
    for y in 0..h {
        for x in 0..w {
            let v = if edges[(y * w + x) as usize] > 0 { 1 } else { 0 };
            integral[(y + 1) as usize * iw + (x + 1) as usize] = v
                + integral[y as usize * iw + (x + 1) as usize]
                + integral[(y + 1) as usize * iw + x as usize]
                - integral[y as usize * iw + x as usize];
        }
    }

    let mut saliency = vec![0.0f32; len];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let i = (y * w as i32 + x) as usize;

            // Edge density from integral image
            let x0 = (x - win).max(0) as usize;
            let y0 = (y - win).max(0) as usize;
            let x1 = (x + win).min(w as i32 - 1) as usize + 1;
            let y1 = (y + win).min(h as i32 - 1) as usize + 1;
            let area = ((x1 - x0) * (y1 - y0)) as f32;
            let edge_sum = integral[y1 * iw + x1] + integral[y0 * iw + x0]
                - integral[y0 * iw + x1]
                - integral[y1 * iw + x0];
            let edge_density = edge_sum as f32 / area;

            // Center bias (Gaussian)
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            let dist = (dx * dx + dy * dy).sqrt() / max_dist;
            let center_bias = (-dist * dist * 4.0).exp();

            // Color contrast
            let p = img.get_pixel(x as u32, y as u32);
            let dr = p[0] as f64 - mr;
            let dg = p[1] as f64 - mg;
            let db = p[2] as f64 - mb;
            let color_dist = ((dr * dr + dg * dg + db * db).sqrt() / 441.67) as f32;

            saliency[i] = 0.4 * edge_density + 0.4 * center_bias + 0.2 * color_dist;
        }
    }
    saliency
}

fn morphological_op(mask: &mut Vec<f32>, w: u32, h: u32, radius: i32, dilate: bool) {
    let src = mask.clone();
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut best = if dilate { 0.0f32 } else { 1.0f32 };
            for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if dx * dx + dy * dy > radius * radius {
                        continue;
                    }
                    let nx = (x + dx).clamp(0, w as i32 - 1);
                    let ny = (y + dy).clamp(0, h as i32 - 1);
                    let v = src[(ny * w as i32 + nx) as usize];
                    if dilate {
                        best = best.max(v);
                    } else {
                        best = best.min(v);
                    }
                }
            }
            mask[(y * w as i32 + x) as usize] = best;
        }
    }
}

fn guided_filter(mask: &[f32], guide_gray: &[f32], w: u32, h: u32, radius: u32) -> Vec<f32> {
    let r = radius;
    let eps = 0.01f32;
    let mean_i = gaussian_blur_1d(guide_gray, w, h, r);
    let mean_p = gaussian_blur_1d(mask, w, h, r);

    let len = (w * h) as usize;
    let mut ip = vec![0.0f32; len];
    let mut ii = vec![0.0f32; len];
    for k in 0..len {
        let g = guide_gray[k] / 255.0;
        let p = mask[k];
        ip[k] = g * p;
        ii[k] = g * g;
    }
    let mean_ip = gaussian_blur_1d(&ip, w, h, r);
    let mean_ii = gaussian_blur_1d(&ii, w, h, r);

    let mut a = vec![0.0f32; len];
    let mut b = vec![0.0f32; len];
    for k in 0..len {
        let mi = mean_i[k] / 255.0;
        let cov_ip = mean_ip[k] - mi * mean_p[k];
        let var_i = mean_ii[k] - mi * mi;
        a[k] = cov_ip / (var_i + eps);
        b[k] = mean_p[k] - a[k] * mi;
    }

    let mean_a = gaussian_blur_1d(&a, w, h, r);
    let mean_b = gaussian_blur_1d(&b, w, h, r);

    let mut result = vec![0.0f32; len];
    for k in 0..len {
        let g = guide_gray[k] / 255.0;
        result[k] = (mean_a[k] * g + mean_b[k]).clamp(0.0, 1.0);
    }
    result
}

fn blur_rgba(img: &RgbaImage, w: u32, h: u32, radius: u32) -> RgbaImage {
    let r = radius as i32;
    let sigma = radius as f32 / 2.0;
    let sigma = if sigma < 0.5 { 0.5 } else { sigma };
    let mut kernel = Vec::new();
    let mut sum = 0.0f32;
    for i in -r..=r {
        let v = (-(i * i) as f32 / (2.0 * sigma * sigma)).exp();
        kernel.push(v);
        sum += v;
    }
    for v in kernel.iter_mut() {
        *v /= sum;
    }

    // Horizontal
    let mut tmp: Vec<[f32; 4]> = vec![[0.0; 4]; (w * h) as usize];
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut acc = [0.0f32; 4];
            for (ki, k) in kernel.iter().enumerate() {
                let sx = (x + ki as i32 - r).clamp(0, w as i32 - 1) as u32;
                let p = img.get_pixel(sx, y as u32);
                for c in 0..4 {
                    acc[c] += p[c] as f32 * k;
                }
            }
            tmp[(y * w as i32 + x) as usize] = acc;
        }
    }

    // Vertical
    let mut out = RgbaImage::new(w, h);
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let mut acc = [0.0f32; 4];
            for (ki, k) in kernel.iter().enumerate() {
                let sy = (y + ki as i32 - r).clamp(0, h as i32 - 1);
                let v = tmp[(sy * w as i32 + x) as usize];
                for c in 0..4 {
                    acc[c] += v[c] * k;
                }
            }
            out.put_pixel(
                x as u32,
                y as u32,
                Rgba([
                    acc[0].clamp(0.0, 255.0) as u8,
                    acc[1].clamp(0.0, 255.0) as u8,
                    acc[2].clamp(0.0, 255.0) as u8,
                    acc[3].clamp(0.0, 255.0) as u8,
                ]),
            );
        }
    }
    out
}

#[wasm_bindgen]
pub fn blur_background(
    image_data: &[u8],
    blur_radius: u32,
    sensitivity: f32,
) -> Result<BlurResult, JsValue> {
    let dyn_img = image::load_from_memory(image_data)
        .map_err(|e| JsValue::from_str(&format!("Image load error: {e}")))?;

    // Downscale for processing if large
    let (ow, oh) = dyn_img.dimensions();
    let max_dim = 1200u32;
    let scale = if ow.max(oh) > max_dim {
        max_dim as f32 / ow.max(oh) as f32
    } else {
        1.0
    };
    let proc_img = if scale < 1.0 {
        dyn_img.resize(
            (ow as f32 * scale) as u32,
            (oh as f32 * scale) as u32,
            image::imageops::FilterType::Lanczos3,
        )
    } else {
        dyn_img.clone()
    };

    let rgba = proc_img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let gray = to_grayscale(&rgba);

    // Canny edge detection
    let high_threshold = 50.0 + (1.0 - sensitivity) * 100.0;
    let low_threshold = high_threshold * 0.4;
    let edges = canny_edges(&gray, w, h, low_threshold, high_threshold);

    // Saliency map
    let saliency = compute_saliency(&rgba, &edges, w, h);

    // Threshold to binary mask
    let threshold = 0.25 + (1.0 - sensitivity) * 0.2;
    let mut mask: Vec<f32> = saliency.iter().map(|&s| if s > threshold { 1.0 } else { 0.0 }).collect();

    // Morphological cleanup: dilate then erode
    let morph_r = (w.min(h) / 60).max(2) as i32;
    morphological_op(&mut mask, w, h, morph_r, true);
    morphological_op(&mut mask, w, h, morph_r - 1, false);

    // Guided filter for smooth edges
    let guide_r = (w.min(h) / 30).max(4);
    let mask = guided_filter(&mask, &gray, w, h, guide_r);

    // Apply blur to full-resolution image
    let full_rgba = dyn_img.to_rgba8();
    let (fw, fh) = full_rgba.dimensions();
    let blurred = blur_rgba(&full_rgba, fw, fh, blur_radius.max(1));

    // Upscale mask to full resolution if needed
    let full_mask = if scale < 1.0 {
        let mask_img: ImageBuffer<Luma<u8>, Vec<u8>> = ImageBuffer::from_fn(w, h, |x, y| {
            Luma([(mask[(y * w + x) as usize] * 255.0) as u8])
        });
        let resized = image::imageops::resize(
            &mask_img,
            fw,
            fh,
            image::imageops::FilterType::Lanczos3,
        );
        resized.pixels().map(|p| p[0] as f32 / 255.0).collect::<Vec<_>>()
    } else {
        mask
    };

    // Composite
    let mut result = RgbaImage::new(fw, fh);
    for y in 0..fh {
        for x in 0..fw {
            let i = (y * fw + x) as usize;
            let alpha = full_mask[i].clamp(0.0, 1.0);
            let orig = full_rgba.get_pixel(x, y);
            let blur_px = blurred.get_pixel(x, y);
            result.put_pixel(
                x,
                y,
                Rgba([
                    (orig[0] as f32 * alpha + blur_px[0] as f32 * (1.0 - alpha)) as u8,
                    (orig[1] as f32 * alpha + blur_px[1] as f32 * (1.0 - alpha)) as u8,
                    (orig[2] as f32 * alpha + blur_px[2] as f32 * (1.0 - alpha)) as u8,
                    255,
                ]),
            );
        }
    }

    let mut png_buf: Vec<u8> = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut png_buf);
    image::ImageEncoder::write_image(
        encoder,
        result.as_raw(),
        fw,
        fh,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| JsValue::from_str(&format!("PNG encode error: {e}")))?;

    Ok(BlurResult {
        png_data: png_buf,
        width: fw,
        height: fh,
    })
}
