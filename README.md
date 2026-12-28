# blur-bg

> *"This free tool makes your photos look like they were shot on a $3,000 camera"*

Smart portrait background blur — automatically detects subjects and applies professional bokeh blur, all in your browser with zero uploads.

**[Live Demo](https://noontech-ops.github.io/blur-bg)**

## How It Works

Upload any photo and blur-bg automatically separates the subject from the background using classical computer vision algorithms compiled to WebAssembly:

1. **Canny edge detection** — Gaussian smoothing, Sobel gradients, non-maximum suppression, double thresholding with hysteresis
2. **Saliency-based segmentation** — Combines edge density (integral image), center-bias Gaussian, and color contrast to build a foreground probability map
3. **Morphological cleanup** — Dilate then erode to fill gaps and remove noise from the binary mask
4. **Guided filter** — Edge-aware smoothing produces natural foreground-background transitions
5. **Variable-radius Gaussian blur** — Separable two-pass bokeh simulation on the background

Adjust blur strength (1-30) and subject sensitivity to fine-tune results. Before/after comparison slider lets you see the difference instantly.

## Tech Stack

- **Rust** core compiled to **WebAssembly** via wasm-pack
- Zero server dependencies — all processing runs in-browser
- Handles images up to 1200px (auto-downscales for processing, full-res output)
- ~300KB WASM binary

## Development

```bash
# Build WASM
wasm-pack build --target web --release

# Serve locally
python3 -m http.server 8080
```
