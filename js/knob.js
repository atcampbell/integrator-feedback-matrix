// A rotary knob drawn in SVG, controlling a hidden 0–1 range input.
//
// The input stays the source of truth: the knob writes to it and fires its
// `input` event, and redraws whenever that event fires, so code that sets the
// input directly (e.g. randomising) moves the knob too.
//
// Two variants:
// - unipolar: the filled arc runs from the start of the sweep (bottom left)
//   to the value.
// - bipolar: for parameters that run from -1 to 1. A marker sits at the top
//   centre (0.5, which Rust maps to 0) and the filled arc runs from there to
//   the value, in either direction.
//
// A knob can also show a random spread: given a second 0–1 input (the random
// amount), a light band on its track covers the range each channel's value
// can land in, value ± random × RANDOM_SCALE, wrapping round at the ends like
// the values do.
//
// Interaction: drag up/down (hold shift for fine control), scroll, or use the
// arrow keys when focused. Double-click resets to the default value.

// The arc runs from 150° anticlockwise of the top to 150° clockwise of it,
// leaving a gap at the bottom.
const SWEEP = 150;
// Pixels of vertical drag for the full 0–1 range.
const DRAG_RANGE = 200;
const FINE_FACTOR = 0.1;
const KEY_STEP = 0.01;
const WHEEL_STEP = 0.01;

// How far full random moves a channel, as a fraction of the range, either
// way. Must match RANDOM_SCALE in src/modules/random_param.rs.
const RANDOM_SCALE = 0.5;

const SVG_NS = 'http://www.w3.org/2000/svg';

const clamp01 = (value) => Math.min(1, Math.max(0, value));

// Angle in degrees, clockwise from the top, for a 0–1 value.
const angle_for = (value) => -SWEEP + value * 2 * SWEEP;

const svg_element = (name, attributes) => {
    const element = document.createElementNS(SVG_NS, name);
    for (const [key, value] of Object.entries(attributes)) {
        element.setAttribute(key, value);
    }
    return element;
};

// The parts of 0–1 covered by value ± spread, wrapping round at 0 and 1, as
// [from, to] pairs. A spread of 0.5 or more covers everything.
const spread_ranges = (value, spread) => {
    if (spread <= 0) {
        return [];
    }
    if (spread >= 0.5) {
        return [[0, 1]];
    }
    const low = value - spread;
    const high = value + spread;
    if (low < 0) {
        return [
            [0, high],
            [low + 1, 1],
        ];
    }
    if (high > 1) {
        return [
            [low, 1],
            [0, high - 1],
        ];
    }
    return [[low, high]];
};

// Replace `input` (a 0–1 range input) with a knob, `size` pixels across.
// `label` is read out by screen readers. `spread_input`, if given, is the
// random amount to show as a band around the value. Returns the knob's SVG
// element, already inserted after the input.
export function createKnob(input, { bipolar = false, label = '', size = 48, spread_input = null } = {}) {
    const default_value = parseFloat(input.value);
    input.hidden = true;

    const centre = size / 2;
    const radius = size * 0.375;

    // A point on a circle of `r` at `angle` degrees clockwise from the top.
    const point = (angle, r) => {
        const radians = (angle * Math.PI) / 180;
        return [centre + r * Math.sin(radians), centre - r * Math.cos(radians)];
    };

    // SVG path for an arc between two angles, drawn clockwise from the smaller.
    const arc_path = (from, to) => {
        const start = Math.min(from, to);
        const end = Math.max(from, to);
        const [x1, y1] = point(start, radius);
        const [x2, y2] = point(end, radius);
        const large_arc = end - start > 180 ? 1 : 0;
        return `M ${x1} ${y1} A ${radius} ${radius} 0 ${large_arc} 1 ${x2} ${y2}`;
    };

    const svg = svg_element('svg', {
        class: 'knob',
        width: size,
        height: size,
        viewBox: `0 0 ${size} ${size}`,
        tabindex: 0,
        role: 'slider',
        'aria-label': label,
        'aria-valuemin': 0,
        'aria-valuemax': 1,
    });

    const spread = svg_element('path', { class: 'knob-spread' });
    const track = svg_element('path', { class: 'knob-track', d: arc_path(-SWEEP, SWEEP) });
    const fill = svg_element('path', { class: 'knob-fill' });
    const needle = svg_element('line', { class: 'knob-needle', x1: centre, y1: centre });
    svg.append(spread, track, fill);

    if (bipolar) {
        // A short tick just outside the arc at the top: the zero point.
        const [x1, y1] = point(0, radius + 2);
        const [x2, y2] = point(0, radius + 5);
        svg.append(svg_element('line', { class: 'knob-centre', x1, y1, x2, y2 }));
    }
    svg.append(needle);

    const draw = () => {
        const value = clamp01(parseFloat(input.value));
        const angle = angle_for(value);
        const fill_from = bipolar ? 0 : -SWEEP;
        fill.setAttribute('d', angle === fill_from ? '' : arc_path(fill_from, angle));
        const [x, y] = point(angle, radius);
        needle.setAttribute('x2', x);
        needle.setAttribute('y2', y);
        svg.setAttribute('aria-valuenow', value);

        if (spread_input != null) {
            const amount = clamp01(parseFloat(spread_input.value)) * RANDOM_SCALE;
            const ranges = spread_ranges(value, amount);
            spread.setAttribute(
                'd',
                ranges.map(([from, to]) => arc_path(angle_for(from), angle_for(to))).join(' '),
            );
        }
    };

    // Set a new value and let the rest of the page know, exactly as if the
    // range input itself had been moved.
    const set_value = (value) => {
        input.value = clamp01(value);
        input.dispatchEvent(new Event('input'));
    };

    input.addEventListener('input', draw);
    spread_input?.addEventListener('input', draw);

    // Dragging. The move and end listeners go on the window for the length of
    // the drag only, so the drag follows the pointer anywhere and a release
    // anywhere ends it. If a release is still missed (e.g. it happened outside
    // the browser window), the next move arrives with no buttons held and ends
    // the drag then, rather than letting hovering keep turning the knob.
    let drag = null;

    const on_drag_move = (event) => {
        if (drag == null || event.pointerId !== drag.pointer_id) {
            return;
        }
        if (event.buttons === 0) {
            end_drag();
            return;
        }
        const scale = event.shiftKey ? FINE_FACTOR : 1;
        set_value(drag.value + ((drag.y - event.clientY) / DRAG_RANGE) * scale);
    };

    const end_drag = () => {
        drag = null;
        window.removeEventListener('pointermove', on_drag_move);
        window.removeEventListener('pointerup', end_drag);
        window.removeEventListener('pointercancel', end_drag);
        window.removeEventListener('blur', end_drag);
    };

    svg.addEventListener('pointerdown', (event) => {
        // Only the main button (left mouse, a touch or a pen) turns the knob.
        if (event.button !== 0) {
            return;
        }
        // Stop the drag selecting text on the page.
        event.preventDefault();
        end_drag();
        drag = { pointer_id: event.pointerId, y: event.clientY, value: parseFloat(input.value) };
        svg.setPointerCapture(event.pointerId);
        window.addEventListener('pointermove', on_drag_move);
        window.addEventListener('pointerup', end_drag);
        window.addEventListener('pointercancel', end_drag);
        // Switching away from the window mid-drag ends it.
        window.addEventListener('blur', end_drag);
        svg.focus();
    });

    svg.addEventListener('dblclick', () => set_value(default_value));

    // `passive: false` so the page doesn't scroll while turning the knob.
    svg.addEventListener(
        'wheel',
        (event) => {
            event.preventDefault();
            const scale = event.shiftKey ? FINE_FACTOR : 1;
            set_value(parseFloat(input.value) - Math.sign(event.deltaY) * WHEEL_STEP * scale);
        },
        { passive: false },
    );

    svg.addEventListener('keydown', (event) => {
        const direction = { ArrowUp: 1, ArrowRight: 1, ArrowDown: -1, ArrowLeft: -1 }[event.key];
        if (direction == null) {
            return;
        }
        event.preventDefault();
        const scale = event.shiftKey ? FINE_FACTOR : 1;
        set_value(parseFloat(input.value) + direction * KEY_STEP * scale);
    });

    input.after(svg);
    draw();
    return svg;
}
