// A picture of the feedback network's current state, drawn on a canvas.
// Knows nothing about wasm: it is given plain arrays each frame.
//
//              level of each channel (bars along the top, one per column)
//            ┌──────────────────────────┐
//   state of │ ■  ▢  ·  ■               │  rows: the channel being fed (to)
//   each     │ ▢  ■  ■  ·               │  columns: the channel feeding it (from)
//   channel  │ ·  ■  ▢  ■               │
//   (left)   │ ...                      │  ■ positive weight  ▢ negative weight
//            └──────────────────────────┘  square size: strength of the weight
//
// - Grid: the cell at row i, column j is the weight from channel j into
//   channel i, after cross-channel feedback. Square area is proportional to
//   the weight's size relative to the largest weight in the matrix. Diagonal
//   cells (a channel feeding itself) have a grey background.
// - Top bars: each channel's RMS output level, 0 to 1.
// - Left bars: each channel's integrator value, drawn from a centre line,
//   scaled to the largest value currently in the network so small values
//   still show.
//
// Channels are numbered in stereo order: 1 is hard left, the last is hard
// right.

const INK = '#000';
const MUTED = '#bbb';
const DIAGONAL = '#eee';
const BACKGROUND = '#fff';
const FONT = '10px ui-monospace, "SF Mono", Menlo, monospace';

// Space for the meters and their labels.
const LEFT = 64;
const TOP = 64;
const BOTTOM = 24;
const PAD = 8;

// How quickly the meters follow new values each frame (0–1). Lower is
// steadier; buffers arrive in uneven bursts, so some smoothing helps.
const METER_SMOOTHING = 0.3;
// How quickly the integrator scale falls back after a peak (0–1, per frame).
const SCALE_RELEASE = 0.02;

// The canvas is sized by the page's CSS (it should be square); the view
// matches its drawing resolution to that size and redraws when it changes.
export function createNetworkView(canvas) {
    const ctx = canvas.getContext('2d');
    // Width (and height) in CSS pixels; all drawing is laid out in these.
    let size = 0;
    // The last state drawn, so a resize can redraw it straight away.
    let last_state = null;

    let levels = null;
    let integrators = null;
    let integrator_scale = 1e-9;

    const smooth = (previous, next) =>
        previous == null || previous.length !== next.length
            ? Float64Array.from(next)
            : previous.map((value, i) => value + (next[i] - value) * METER_SMOOTHING);

    // Meter titles, axis labels, and the first and last channel numbers.
    // Column numbers go under the grid so they never sit on the level bars.
    const draw_labels = (n, grid, cell) => {
        const below = TOP + grid + 14;
        ctx.font = FONT;
        ctx.textBaseline = 'middle';

        ctx.fillStyle = INK;
        ctx.textAlign = 'left';
        ctx.fillText('level', PAD, PAD + 6);
        ctx.fillText('state', PAD, TOP - 6);
        ctx.fillText('↓ to', PAD, below);
        ctx.textAlign = 'center';
        ctx.fillText('from →', LEFT + grid / 2, below);

        ctx.fillStyle = MUTED;
        ctx.textAlign = 'center';
        ctx.fillText('1', LEFT + cell / 2, below);
        ctx.fillText(String(n), LEFT + grid - cell / 2, below);
        ctx.textAlign = 'right';
        ctx.fillText('1', LEFT - 4, TOP + cell / 2);
        ctx.fillText(String(n), LEFT - 4, TOP + grid - cell / 2);
    };

    // `state` has num_channels, weights (row by row), integrators and levels,
    // as returned by the synth's `network_state()`.
    const draw = (state) => {
        last_state = state;
        const { num_channels: n, weights, integrators: raw_integrators, levels: raw_levels } = state;
        {
            if (n === 0 || size === 0) {
                return;
            }
            levels = smooth(levels, raw_levels);
            integrators = smooth(integrators, raw_integrators);

            const largest_state = Math.max(...integrators.map(Math.abs));
            integrator_scale =
                largest_state > integrator_scale
                    ? largest_state
                    : integrator_scale + (largest_state - integrator_scale) * SCALE_RELEASE;

            const largest_weight = Math.max(...weights.map(Math.abs)) || 1;

            const grid = Math.min(size - LEFT - PAD, size - TOP - BOTTOM);
            const cell = grid / n;

            ctx.fillStyle = BACKGROUND;
            ctx.fillRect(0, 0, size, size);
            ctx.lineWidth = 1;

            // Top: output level of each channel, as a bar rising from the grid.
            const meter_height = TOP - 16;
            for (let j = 0; j < n; j++) {
                const x = LEFT + j * cell + cell * 0.2;
                const width = cell * 0.6;
                const height = Math.min(1, levels[j]) * meter_height;
                ctx.fillStyle = INK;
                ctx.fillRect(x, TOP - 4 - height, width, height);
            }

            // Left: integrator value of each channel, from a centre line.
            const meter_width = LEFT - 24;
            const centre_x = 12 + meter_width / 2;
            ctx.strokeStyle = MUTED;
            ctx.beginPath();
            ctx.moveTo(centre_x + 0.5, TOP);
            ctx.lineTo(centre_x + 0.5, TOP + grid);
            ctx.stroke();
            for (let i = 0; i < n; i++) {
                const y = TOP + i * cell + cell * 0.2;
                const height = cell * 0.6;
                const value = integrators[i] / (integrator_scale || 1);
                const width = Math.max(-1, Math.min(1, value)) * (meter_width / 2);
                ctx.fillStyle = INK;
                ctx.fillRect(Math.min(centre_x, centre_x + width), y, Math.abs(width), height);
            }

            // Grid of weights.
            for (let i = 0; i < n; i++) {
                for (let j = 0; j < n; j++) {
                    const x = LEFT + j * cell;
                    const y = TOP + i * cell;
                    if (i === j) {
                        ctx.fillStyle = DIAGONAL;
                        ctx.fillRect(x, y, cell, cell);
                    }
                    const weight = weights[i * n + j];
                    // Area, not side, proportional to the weight's size.
                    const side = cell * 0.8 * Math.sqrt(Math.abs(weight) / largest_weight);
                    if (side < 0.5) {
                        continue;
                    }
                    const sx = x + (cell - side) / 2;
                    const sy = y + (cell - side) / 2;
                    if (weight > 0) {
                        ctx.fillStyle = INK;
                        ctx.fillRect(sx, sy, side, side);
                    } else {
                        ctx.strokeStyle = INK;
                        ctx.strokeRect(sx + 0.5, sy + 0.5, Math.max(0, side - 1), Math.max(0, side - 1));
                    }
                }
            }
            ctx.strokeStyle = MUTED;
            ctx.strokeRect(LEFT + 0.5, TOP + 0.5, grid - 1, grid - 1);

            draw_labels(n, grid, cell);
        }
    };

    // Draw at the screen's pixel density so lines stay crisp, at whatever
    // size the page gives the canvas.
    const resize = () => {
        const ratio = window.devicePixelRatio || 1;
        size = canvas.clientWidth;
        canvas.width = Math.round(size * ratio);
        canvas.height = Math.round(size * ratio);
        ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
        if (last_state != null) {
            draw(last_state);
        }
    };
    new ResizeObserver(resize).observe(canvas);
    resize();

    return { draw };
}
