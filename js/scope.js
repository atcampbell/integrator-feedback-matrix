// Canvas plot of two of the oscillator's axes.
// Knows nothing about wasm: it is given matching arrays of horizontal and
// vertical values, and the caller picks which axes those are.
//
// The scope keeps a rolling window of the most recent points and redraws the
// whole window on each refresh. Every refresh therefore shows the same length
// of signal, overlapping heavily with the one before, so the picture stays
// steady instead of flashing. It also never clears without drawing: if no
// new points have arrived, the last picture stays on screen.
//
// Each segment is drawn the way an analogue scope's beam lights the screen:
// - Brightness by speed. The beam spends the same time on every segment, so
//   a short (slow) segment is drawn dark and a long (fast) jump faint, at an
//   opacity inversely proportional to its length.
// - Build-up. Segments are drawn one at a time at partial opacity, so where
//   the trace passes many times it builds up towards black, showing where the
//   signal spends its time.
// Each redraw still starts from a clean white canvas: there's no fade or
// persistence from one redraw to the next.
//
// Between samples, the trace follows the signal's true curve rather than a
// straight line. Before drawing, the points are upsampled 4× with a
// windowed-sinc filter: the same band-limited reconstruction an audio
// converter performs, so the picture shows the smooth signal the speakers
// actually receive, passing through every sample.

// Black lines on a white background.
const BACKGROUND = '#fff';
const LINE = '#000';

// How many of the most recent samples are drawn: about 43ms at 48kHz. More
// gives a fuller, steadier but slower-changing picture; fewer is livelier.
// Each sample is drawn as UPSAMPLE segments, so this sets the drawing cost.
const DEFAULT_HISTORY = 2048;
// Maximum redraws per second. Lower is calmer; higher follows the sound more
// closely.
const DEFAULT_REFRESH_HZ = 30;

// Beam intensity: a segment this many pixels long, or shorter, is drawn at
// MAX_OPACITY; longer segments are fainter in proportion. Higher is darker
// overall. Lengths are measured as if the scope were REFERENCE_SIZE pixels
// across, so the same intensity looks the same at any size.
const REFERENCE_SIZE = 500;
// Trace thickness in CSS pixels.
const LINE_WIDTH = 0.75;
const DEFAULT_INTENSITY = 16;
// Opacity of the slowest, darkest segments. Below 1 so that even they build
// up where the trace passes repeatedly.
const MAX_OPACITY = 0.6;
// Segments fainter than this are skipped: they'd be invisible, and skipping
// them saves drawing time.
const MIN_OPACITY = 0.004;

// Band-limited upsampling: how many points to draw per sample, and how many
// neighbouring samples on each side the filter looks at. More taps follow the
// true curve more closely and cost more.
const UPSAMPLE = 4;
const TAPS = 8;

// Windowed-sinc filter weights. KERNELS[f - 1][m + TAPS - 1] is the weight of
// the sample `m` places away when working out the point `f / UPSAMPLE` of the
// way to the next sample. Each set is normalised to sum to 1, so a steady
// signal stays exactly steady.
const KERNELS = (() => {
    const sinc = (t) => (t === 0 ? 1 : Math.sin(Math.PI * t) / (Math.PI * t));
    // Blackman window: tapers the sinc to zero at ±TAPS.
    const window = (t) =>
        Math.abs(t) >= TAPS
            ? 0
            : 0.42 + 0.5 * Math.cos((Math.PI * t) / TAPS) + 0.08 * Math.cos((2 * Math.PI * t) / TAPS);
    const kernels = [];
    for (let f = 1; f < UPSAMPLE; f++) {
        const frac = f / UPSAMPLE;
        const weights = new Float32Array(2 * TAPS);
        let sum = 0;
        for (let m = -TAPS + 1; m <= TAPS; m++) {
            const t = m - frac;
            const w = sinc(t) * window(t);
            weights[m + TAPS - 1] = w;
            sum += w;
        }
        kernels.push(weights.map((w) => w / sum));
    }
    return kernels;
})();

// Upsample `count` points of `input` into `output`: every sample, with
// UPSAMPLE - 1 band-limited points between each pair. Returns how many points
// were written. Near the ends, missing neighbours repeat the end sample.
const upsample = (input, count, output) => {
    if (count === 0) {
        return 0;
    }
    const last = count - 1;
    for (let k = 0; k < last; k++) {
        output[k * UPSAMPLE] = input[k];
        for (let f = 1; f < UPSAMPLE; f++) {
            const weights = KERNELS[f - 1];
            let value = 0;
            for (let m = -TAPS + 1; m <= TAPS; m++) {
                const index = Math.min(last, Math.max(0, k + m));
                value += input[index] * weights[m + TAPS - 1];
            }
            output[k * UPSAMPLE + f] = value;
        }
    }
    output[last * UPSAMPLE] = input[last];
    return last * UPSAMPLE + 1;
};

// h_range / v_range: [min, max] of the values drawn on each axis.
// Options: `history` (points kept on screen), `refresh_hz` (max redraws per
// second), `intensity` (beam brightness: higher draws darker) and
// `mid_side`.
//
// `mid_side: true` gives the standard audio vectorscope (goniometer) layout:
// the points given to `draw` are treated as (left, right) and turned 45°, so
// mono (left = right) is a vertical line, left-only points up-left, right-only
// up-right, and out-of-phase (left = -right) is horizontal. Each point is
// drawn at x = side = (right - left) / 2, y = mid = (left + right) / 2, which
// fits the whole ±1 left/right range inside ±1, as a diamond.
export function createScope(
    canvas,
    h_range,
    v_range,
    {
        history = DEFAULT_HISTORY,
        refresh_hz = DEFAULT_REFRESH_HZ,
        intensity = DEFAULT_INTENSITY,
        mid_side = false,
    } = {},
) {
    const ctx = canvas.getContext('2d');

    // Ring buffer of the most recent points. `next` is where the next point
    // goes; `count` is how many are stored (up to `history`).
    const hs = new Float32Array(history);
    const vs = new Float32Array(history);
    // Scratch space for drawing: the stored points in time order, and the
    // upsampled points. Allocated once.
    const ordered_h = new Float32Array(history);
    const ordered_v = new Float32Array(history);
    const up_h = new Float32Array(history * UPSAMPLE);
    const up_v = new Float32Array(history * UPSAMPLE);
    let next = 0;
    let count = 0;
    let last_render = -Infinity;
    // Set when points arrive, cleared when they're drawn, so an unchanged
    // picture isn't redrawn.
    let dirty = false;

    const scale = (value, [min, max]) => (value - min) / (max - min);
    const to_x = (h) => scale(h, h_range) * canvas.width;
    // Canvas y increases downwards, so flip it.
    const to_y = (v) => (1 - scale(v, v_range)) * canvas.height;

    // Match the drawing resolution to the size the page gives the canvas (it
    // should be square), at the screen's pixel density so the trace stays
    // crisp. Redraws straight away so a resize never leaves it blank.
    const resize = () => {
        const ratio = window.devicePixelRatio || 1;
        canvas.width = Math.max(1, Math.round(canvas.clientWidth * ratio));
        canvas.height = Math.max(1, Math.round(canvas.clientHeight * ratio));
        render();
    };

    const render = () => {
        ctx.fillStyle = BACKGROUND;
        ctx.fillRect(0, 0, canvas.width, canvas.height);
        if (count === 0) {
            return;
        }

        // Put the stored points in time order, oldest first, then upsample.
        const oldest = (next - count + history) % history;
        for (let i = 0; i < count; i++) {
            const index = (oldest + i) % history;
            ordered_h[i] = hs[index];
            ordered_v[i] = vs[index];
        }
        const points = upsample(ordered_h, count, up_h);
        upsample(ordered_v, count, up_v);

        // Each segment is its own stroke, so overlapping segments build up; a
        // single path would be drawn at one opacity however often it crossed
        // itself. Each upsampled segment covers 1/UPSAMPLE of a sample's time,
        // so it gets that share of the beam's intensity.
        const segment_intensity = intensity / UPSAMPLE;
        // Canvas pixels per reference pixel, and per CSS pixel.
        const to_reference = REFERENCE_SIZE / canvas.width;
        const pixel_ratio = canvas.width / (canvas.clientWidth || canvas.width);
        ctx.strokeStyle = LINE;
        ctx.lineWidth = LINE_WIDTH * pixel_ratio;
        // Round caps draw a dot for a segment that doesn't move, like a beam
        // resting in one place.
        ctx.lineCap = 'round';
        let x0 = to_x(up_h[0]);
        let y0 = to_y(up_v[0]);
        for (let i = 1; i < points; i++) {
            const x1 = to_x(up_h[i]);
            const y1 = to_y(up_v[i]);
            const length = Math.hypot(x1 - x0, y1 - y0) * to_reference;
            const opacity = Math.min(MAX_OPACITY, segment_intensity / Math.max(length, 1e-6));
            if (opacity >= MIN_OPACITY) {
                ctx.globalAlpha = opacity;
                ctx.beginPath();
                ctx.moveTo(x0, y0);
                ctx.lineTo(x1, y1);
                ctx.stroke();
            }
            x0 = x1;
            y0 = y1;
        }
        ctx.globalAlpha = 1;
    };

    new ResizeObserver(resize).observe(canvas);

    return {
        // Add new points (hs_in[i], vs_in[i]) and redraw, at most `refresh_hz`
        // times a second. Call once per animation frame; points that arrive
        // between redraws are kept and shown on the next one.
        draw(hs_in, vs_in) {
            const n = Math.min(hs_in.length, vs_in.length);
            for (let i = 0; i < n; i++) {
                if (mid_side) {
                    // hs_in is left, vs_in is right: store side and mid.
                    hs[next] = (vs_in[i] - hs_in[i]) / 2;
                    vs[next] = (hs_in[i] + vs_in[i]) / 2;
                } else {
                    hs[next] = hs_in[i];
                    vs[next] = vs_in[i];
                }
                next = (next + 1) % history;
            }
            count = Math.min(count + n, history);
            dirty = dirty || n > 0;

            const now = performance.now();
            if (!dirty || now - last_render < 1000 / refresh_hz) {
                return;
            }
            last_render = now;
            dirty = false;
            render();
        },

        // Forget every stored point and clear the picture.
        reset() {
            next = 0;
            count = 0;
            dirty = false;
            render();
        },
    };
}
