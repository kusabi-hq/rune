//! Headless timing of what a chart on a sheet needs from `Shape` and `Path`: a pie of 12 slices
//! drawn with arcs, a line of 100,000 points (raw, and decimated to one min/max pair per pixel
//! column), and 200 columns, each as the shapes of one element, against 200 elements. Each
//! scene is timed three ways, as the median of paired rounds with outliers kept: the frame
//! (`Runtime::frame`: view, layout, paint instances), the CPU painter, and the GPU's offscreen
//! draw.
//!
//! Run with `--profile perf` (never opens a window):
//! `cargo run --profile perf -p rune --example chart_spike`
//!
//! Headless timings leave out window creation and presentation.

use rune::render::cpu_boot::{CpuPainter, Scene, Target, attach_text};
use rune::render::{Gpu, Offscreen, Renderer};
use rune::{Color, Cx, El, Env, Path, Runtime, ScrollSpec, Shape, col, el, oklch, text};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 800;
const GPU_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;
const ROUNDS: usize = 21;
/// The chart's plot width in pixels, which the line is decimated to.
const PLOT_W: usize = 800;
const PLOT_H: f32 = 300.0;

fn hue(i: usize) -> Color {
    oklch(0.68, 0.14, (i as f32 * 30.0 + 20.0) % 360.0)
}

/// The 12 slices of a pie, from twelve o'clock, as the arcs of `Path::arc_to`.
fn pie_with_arcs() -> Shape {
    let (c, r) = ([150.0f32, 150.0], 140.0f32);
    let values: Vec<f32> = (1..=12).map(|i| 1.0 + (i * 7 % 5) as f32).collect();
    let total: f32 = values.iter().sum();
    let mut a = -std::f32::consts::FRAC_PI_2;
    let mut shape = Shape::new();
    for (i, v) in values.iter().enumerate() {
        let sweep = v / total * std::f32::consts::TAU;
        let (p0, p1) = ([c[0] + r * a.cos(), c[1] + r * a.sin()], [c[0] + r * (a + sweep).cos(), c[1] + r * (a + sweep).sin()]);
        let slice = Path::new().move_to(c).line_to(p0).arc_to([r, r], 0.0, sweep > std::f32::consts::PI, true, p1).close();
        shape = shape.fill_path(&slice, hue(i));
        a += sweep;
    }
    shape
}

/// The same pie as `rune-mermaid` draws it: each slice a polygon of points every 4 degrees.
fn pie_flattened() -> Shape {
    let (c, r) = ([150.0f32, 150.0], 140.0f32);
    let values: Vec<f32> = (1..=12).map(|i| 1.0 + (i * 7 % 5) as f32).collect();
    let total: f32 = values.iter().sum();
    let mut a = -90.0f32;
    let mut shape = Shape::new();
    for (i, v) in values.iter().enumerate() {
        let sweep = v / total * 360.0;
        let steps = ((sweep / 4.0).ceil() as usize).max(2);
        let mut pts: Vec<[f32; 2]> = (0..=steps)
            .map(|k| {
                let t = (a + sweep * k as f32 / steps as f32).to_radians();
                [c[0] + r * t.cos(), c[1] + r * t.sin()]
            })
            .collect();
        pts.push(c);
        shape = shape.fill(pts, hue(i));
        a += sweep;
    }
    shape
}

fn series(n: usize) -> Vec<f32> {
    let mut x = 0.5f32;
    (0..n)
        .map(|i| {
            x = (x + 0.37 * ((i as f32) * 0.013).sin() + 0.004 * ((i * 7919 % 101) as f32 - 50.0) / 50.0).clamp(0.0, 1.0);
            x
        })
        .collect()
}

fn to_point(i: usize, n: usize, v: f32) -> [f32; 2] {
    [i as f32 / (n - 1) as f32 * PLOT_W as f32, (1.0 - v) * PLOT_H]
}

/// 100,000 points as one polyline.
fn line_raw(values: &[f32]) -> Shape {
    let n = values.len();
    Shape::new().stroke((0..n).map(|i| to_point(i, n, values[i])).collect::<Vec<_>>(), 1.5, Color::WHITE)
}

/// The same line, a first, minimum, maximum and last point per pixel column: at most 4 per pixel.
fn line_decimated(values: &[f32]) -> Shape {
    let n = values.len();
    let mut pts: Vec<[f32; 2]> = Vec::with_capacity(PLOT_W * 4);
    for col in 0..PLOT_W {
        let (a, b) = (col * n / PLOT_W, ((col + 1) * n / PLOT_W).max(col * n / PLOT_W + 1).min(n));
        let slice = &values[a..b];
        let (mut lo, mut hi) = (a, a);
        for (k, v) in slice.iter().enumerate() {
            if *v < values[lo] { lo = a + k; }
            if *v > values[hi] { hi = a + k; }
        }
        let mut idx = [a, lo, hi, b - 1];
        idx.sort_unstable();
        let mut last = usize::MAX;
        for i in idx {
            if i != last { pts.push(to_point(i, n, values[i])); last = i; }
        }
    }
    Shape::new().stroke(pts, 1.5, Color::WHITE)
}

/// 200 columns as the fills of one shape.
fn columns_in_one_shape() -> Shape {
    let values = series(200);
    let w = PLOT_W as f32 / 200.0;
    let mut shape = Shape::new();
    for (i, v) in values.iter().enumerate() {
        let (x0, x1, y0, y1) = (i as f32 * w + 0.5, (i + 1) as f32 * w - 0.5, PLOT_H, (1.0 - v) * PLOT_H);
        shape = shape.fill(vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]], hue(i % 3));
    }
    shape
}

/// 20 charts of 3 series of 200 points, each series one stroke, each chart one element.
fn small_charts() -> Vec<Shape> {
    (0..20)
        .map(|c| {
            let mut shape = Shape::new();
            for s in 0..3 {
                let v = series(200 + c * 3 + s);
                let n = v.len();
                let pts: Vec<[f32; 2]> = (0..n).map(|i| [i as f32 / (n - 1) as f32 * 240.0, (1.0 - v[i]) * 140.0]).collect();
                shape = shape.stroke(pts, 1.5, hue(s));
            }
            shape
        })
        .collect()
}

struct App {
    /// Changes every round so the view runs again, as a cell in a chart's range does.
    tick: usize,
    scene: Vec<Shape>,
    /// What the scene is: one shape per element, or 200 boxes.
    boxes: Option<Vec<f32>>,
    grid: bool,
}

fn view(s: &App, _: &mut Cx<App>) -> El {
    let mut root = col().key("area").w(WIDTH as f32).h(HEIGHT as f32 - 20.0).scroll(ScrollSpec { stick_bottom: false });
    if let Some(values) = &s.boxes {
        let w = PLOT_W as f32 / 200.0;
        let mut plot = el().size(PLOT_W as f32, PLOT_H);
        for (i, v) in values.iter().enumerate() {
            plot = plot.child(
                el().absolute(i as f32 * w + 0.5, (1.0 - v) * PLOT_H).size(w - 1.0, v * PLOT_H).fill(hue(i % 3)),
            );
        }
        return page(root.child(plot), s);
    }
    if s.grid {
        for lines in s.scene.chunks(5) {
            let mut line = rune::row();
            for shape in lines {
                line = line.child(el().size(240.0, 140.0).shape(shape.clone()));
            }
            root = root.child(line);
        }
        return page(root, s);
    }
    for shape in &s.scene {
        root = root.child(el().size(PLOT_W as f32, PLOT_H).shape(shape.clone()));
    }
    page(root, s)
}

/// The scrolling area under a line of text that changes with `tick`; the area is taller than the window.
fn page(area: El, s: &App) -> El {
    col().size(WIDTH as f32, HEIGHT as f32).child(text(format!("tick {}", s.tick))).child(area.child(el().size(10.0, 4000.0)))
}

fn median(mut v: Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(f64::total_cmp);
    (v[v.len() / 2], v[0], v[v.len() - 1])
}

fn ms(a: std::time::Instant, b: std::time::Instant) -> f64 {
    (b - a).as_secs_f64() * 1e3
}

fn run(gpu: &Gpu, label: &str, scene: Vec<Shape>, boxes: Option<Vec<f32>>, grid: bool) {
    let new = |for_cpu: bool| {
        let mut rt = Runtime::new(App { tick: 0, scene: scene.clone(), boxes: boxes.clone(), grid }, view, (WIDTH as f32, HEIGHT as f32), Env::new(true, 1.0));
        rt.set_srgb_blend(true);
        if for_cpu { attach_text(&mut rt.text.atlas); }
        rt
    };
    let mut cpu_rt = new(true);
    let mut gpu_rt = new(false);
    let mut painter = CpuPainter::new(4);
    let mut pixels = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    let mut renderer = Renderer::new(&gpu.device, GPU_FORMAT);
    renderer.set_srgb_blend(true);
    let target = Offscreen::with_format(&gpu.device, WIDTH, HEIGHT, GPU_FORMAT);

    let first = std::time::Instant::now();
    cpu_rt.frame(0.0);
    let first_frame = ms(first, std::time::Instant::now());
    let instances = cpu_rt.instances.len();
    // A fresh runtime's first frame and first GPU draw, as a chart's first appearance costs.
    let t = std::time::Instant::now();
    gpu_rt.frame(0.0);
    {
        let size = (target.width, target.height);
        renderer.prepare_surfaces(&gpu.device, &gpu.queue, &gpu_rt.surfaces, size);
        renderer.set_fade_stops(gpu_rt.fade_stops());
        renderer.prepare(&gpu.device, &gpu.queue, &mut gpu_rt.text.atlas, &gpu_rt.instances, size);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(&mut encoder, &target.view, gpu_rt.clear_color());
        renderer.submit(&gpu.queue, encoder);
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("device poll");
    }
    let first_shown = ms(t, std::time::Instant::now());

    let (mut frame, mut cpu, mut gpu_t) = (Vec::new(), Vec::new(), Vec::new());
    for round in 0..ROUNDS + 3 {
        cpu_rt.update(|s, _| s.tick += 1);
        let t0 = std::time::Instant::now();
        cpu_rt.frame(1.0 / 60.0);
        let t1 = std::time::Instant::now();
        let _ = painter.fill_masks(&mut cpu_rt.text.atlas);
        let sc = Scene::new(&cpu_rt.instances, &cpu_rt.text.atlas, &cpu_rt.images, (WIDTH, HEIGHT), cpu_rt.clear_color())
            .srgb_blend(true).fade_stops(cpu_rt.fade_stops());
        painter.paint(&sc, &mut Target::new(&mut pixels, WIDTH, HEIGHT)).expect("painter refused the scene");
        let t2 = std::time::Instant::now();

        gpu_rt.update(|s, _| s.tick += 1);
        gpu_rt.frame(1.0 / 60.0);
        let size = (target.width, target.height);
        let t3 = std::time::Instant::now();
        renderer.upload_images(&gpu.device, &gpu.queue, &mut gpu_rt.images);
        renderer.prepare_surfaces(&gpu.device, &gpu.queue, &gpu_rt.surfaces, size);
        renderer.set_fade_stops(gpu_rt.fade_stops());
        renderer.prepare(&gpu.device, &gpu.queue, &mut gpu_rt.text.atlas, &gpu_rt.instances, size);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(&mut encoder, &target.view, gpu_rt.clear_color());
        renderer.submit(&gpu.queue, encoder);
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("device poll");
        let t4 = std::time::Instant::now();
        if round >= 3 {
            frame.push(ms(t0, t1));
            cpu.push(ms(t1, t2));
            gpu_t.push(ms(t3, t4));
        }
    }
    // Scrolling the area back and forth: no view run, the same instances moved.
    let mut scroll = Vec::new();
    for round in 0..ROUNDS + 3 {
        let t0 = std::time::Instant::now();
        gpu_rt.wheel(100.0, 100.0, if round % 2 == 0 { -40.0 } else { 40.0 });
        gpu_rt.frame(1.0 / 60.0);
        let size = (target.width, target.height);
        renderer.prepare(&gpu.device, &gpu.queue, &mut gpu_rt.text.atlas, &gpu_rt.instances, size);
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        renderer.draw(&mut encoder, &target.view, gpu_rt.clear_color());
        renderer.submit(&gpu.queue, encoder);
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).expect("device poll");
        if round >= 3 { scroll.push(ms(t0, std::time::Instant::now())); }
    }
    let sc = median(scroll);
    let (f, c, g) = (median(frame), median(cpu), median(gpu_t));
    println!(
        "{label:<34} instances {instances:>7}  first frame {first_frame:>6.2} | first frame+draw {first_shown:>6.2} ms | frame {:>7.2} ({:.2}..{:.2}) | cpu paint {:>7.2} ({:.2}..{:.2}) | gpu draw {:>7.2} ({:.2}..{:.2}) | scroll frame+draw {:>6.2} ({:.2}..{:.2})",
        f.0, f.1, f.2, c.0, c.1, c.2, g.0, g.1, g.2, sc.0, sc.1, sc.2
    );
}

fn main() {
    if cfg!(debug_assertions) {
        eprintln!("chart_spike: debug build; run with --profile perf");
        return;
    }
    let gpu = Gpu::headless();
    let values = series(100_000);
    println!("pie: {} (arcs) vs polygons", pie_with_arcs().ops.len());
    // The first scene pays for the process's warm-up, so it runs once unreported.
    run(&gpu, "warm-up (the tick text only)", Vec::new(), None, false);
    run(&gpu, "pie, 12 slices, Path::arc_to", vec![pie_with_arcs()], None, false);
    run(&gpu, "pie, 12 slices, polygons (mermaid)", vec![pie_flattened()], None, false);
    run(&gpu, "line, 100,000 points, raw", vec![line_raw(&values)], None, false);
    run(&gpu, "line, 100,000 points, decimated", vec![line_decimated(&values)], None, false);
    run(&gpu, "200 columns, one shape", vec![columns_in_one_shape()], None, false);
    run(&gpu, "200 columns, 200 elements", Vec::new(), Some(series(200)), false);
    run(&gpu, "20 charts of 3 series x 200 points", small_charts(), None, true);
}
